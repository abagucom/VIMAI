fn post_chat_completion(
    endpoint: &CoderEndpoint,
    model: &str,
    messages: &[CoderChatMessage],
    tools: &[CoderChatToolDefinition],
    options: &serde_json::Map<String, Value>,
) -> io::Result<CoderChatResponse> {
    let mut request_json = serde_json::json!({
        "model": model,
        "messages": messages,
        "tools": tools,
        "stream": false,
    });
    if let Some(obj) = request_json.as_object_mut() {
        if let Some(thinking) = options.get("thinking") {
            obj.insert("think".to_string(), thinking.clone());
        }
        obj.insert("options".to_string(), Value::Object(options.clone()));
    }
    let payload = request_json.to_string();
    let url = endpoint.chat_url();
    aicoder_log(&format!(
        "[post_chat_completion] POST url: {}, payload:\n{}",
        url,
        payload
    ));

    let response = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(300))
        .send_string(&payload)
        .map_err(map_ureq_error)?;
    let json_str = response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))?;
    serde_json::from_str(&json_str).map_err(|error| io::Error::other(error.to_string()))
}

fn post_chat_with_tools(
    endpoint: &CoderEndpoint,
    model: &str,
    messages: Vec<CoderChatMessage>,
    options: serde_json::Map<String, Value>,
    cwd: &Path,
    tx: std::sync::mpsc::Sender<String>,
) {
    let tools = build_chat_tool_definitions();
    let mut conversation = messages;
    let mut rendered_response = String::new();
    let mut tool_round = 0;

    while tool_round < CODER_MAX_TOOL_CALL_ROUNDS {
        let response = match post_chat_completion(endpoint, model, &conversation, &tools, &options) {
            Ok(response) => response,
            Err(error) => {
                let _ = tx.send(format!("error <- {}", error));
                return;
            }
        };

        if let Some(error) = response.error.as_deref().filter(|value| !value.is_empty()) {
            let _ = tx.send(format!("error <- {}", error));
            return;
        }

        update_token_totals_from_chat_response(&response);

        let assistant_message = response.message;
        let formatted_content = format_chat_message_content(&assistant_message);
        if !formatted_content.is_empty() {
            if !rendered_response.is_empty() {
                rendered_response.push_str("\n\n");
            }
            rendered_response.push_str(&formatted_content);
        }

        let tool_calls = assistant_message.tool_calls.clone().unwrap_or_default();
        conversation.push(assistant_message);

        if tool_calls.is_empty() {
            if !rendered_response.is_empty() {
                let _ = tx.send(rendered_response);
            }
            return;
        }

        for tool_call in tool_calls {
            let executed = execute_tool_call(cwd, &tool_call);
            conversation.push(CoderChatMessage::tool(executed.tool_name, executed.content));
        }

        tool_round += 1;
    }

    if !rendered_response.is_empty() {
        rendered_response.push_str("\n\n");
    }
    rendered_response.push_str(&format!("{CODER_ERROR_PREFIX}tool call limit reached"));
    let _ = tx.send(rendered_response);
}

fn normalize_endpoint_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        CODER_ENDPOINT_PATH.to_string()
    } else {
        let without_trailing = trimmed.trim_end_matches('/');
        if without_trailing.is_empty() {
            CODER_ROOT_DIR_PREFIX.to_string()
        } else if without_trailing.starts_with('/') {
            without_trailing.to_string()
        } else {
            format!("/{without_trailing}")
        }
    }
}

fn post_to_ai_stream(endpoint: &CoderEndpoint, model: &str, body: &str, options: serde_json::Map<String, Value>, tx: std::sync::mpsc::Sender<String>) {
    let url = endpoint.generate_url();
    let payload = if !model.is_empty() {
        let mut request_json = serde_json::json!({
            "model": model,
            "prompt": body,
            "stream": true
        });
        if let Some(obj) = request_json.as_object_mut() {
            if let Some(thinking) = options.get("thinking") {
                obj.insert("think".to_string(), thinking.clone());
            }
            obj.insert("options".to_string(), Value::Object(options.clone()));
        }
        request_json.to_string()
    } else {
        body.to_string()
    };
    
    let content_type = if !model.is_empty() { "application/json" } else { CODER_CONTENT_TYPE };
    aicoder_log(&format!("[post_to_ai_stream] POST url: {}, content-type: {}, payload:\n{}", url, content_type, payload));
    let request = ureq::post(&url)
        .set("Content-Type", content_type)
        .timeout(Duration::from_secs(300));
        
    match request.send_string(&payload) {
        Ok(response) => {
            aicoder_log(&format!("[post_to_ai_stream] response status: {}", response.status()));
            let reader = std::io::BufReader::new(response.into_reader());
            use std::io::BufRead;
            let mut in_thought_block = false;
            let _show_thinking = options.get("thinking").and_then(|v| v.as_bool()).unwrap_or(true);
            
            for line_result in reader.lines() {
                let Ok(line) = line_result else { break; };
                aicoder_log(&format!("[post_to_ai_stream] received raw line: {:?}", line));
                if line.is_empty() { continue; }
                if !model.is_empty() {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&line) {
                        let mut output = String::new();
                        
                        let thinking_text = json.get("thinking").and_then(|v| v.as_str())
                            .or_else(|| json.get("message").and_then(|m| m.get("thinking")).and_then(|t| t.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("reasoning_content")).and_then(|r| r.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("reasoning")).and_then(|r| r.as_str()))
                            .or_else(|| json.get("reasoning_content").and_then(|v| v.as_str()))
                            .or_else(|| json.get("reasoning").and_then(|v| v.as_str())); 
                            
                        let content_text = json.get("response").and_then(|v| v.as_str())
                            .or_else(|| json.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("content")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("content").and_then(|v| v.as_str()))
                            .or_else(|| json.get("message").and_then(|m| m.get("response")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("text").and_then(|v| v.as_str()))
                            .or_else(|| json.get("message").and_then(|m| m.get("text")).and_then(|c| c.as_str()));

                        if let Some(in_tokens) = json.get("prompt_eval_count").and_then(|v| v.as_u64()) {
                            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                        }
                        if let Some(out_tokens) = json.get("eval_count").and_then(|v| v.as_u64()) {
                            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                        }
                        if let Some(usage) = json.get("usage") {
                            if let Some(in_tokens) = usage.get("prompt_tokens").and_then(|v| v.as_u64()) {
                                INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                            }
                            if let Some(out_tokens) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
                                OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                            }
                        }
                        if let Some(usage) = json.get("usageMetadata") {
                            if let Some(in_tokens) = usage.get("promptTokenCount").and_then(|v| v.as_u64()) {
                                INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                            }
                            if let Some(out_tokens) = usage.get("candidatesTokenCount").and_then(|v| v.as_u64()) {
                                OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                            }
                        }

                        let is_done = json.get("done").and_then(|v| v.as_bool()).unwrap_or(false);

                        if let Some(t) = thinking_text {
                            if !t.is_empty() {
                                OUTPUT_TOKENS_TOTAL.fetch_add(crate::extensions::history_memory::estimate_tokens(t), Ordering::Relaxed);
                            }
                            if !t.is_empty() && !in_thought_block {
                                in_thought_block = true;
                                output.push_str("> **AI Thinking:**\n> ");
                            }
                            output.push_str(t);
                        }
                        
                        if let Some(c) = content_text {
                            if !c.is_empty() {
                                OUTPUT_TOKENS_TOTAL.fetch_add(crate::extensions::history_memory::estimate_tokens(c), Ordering::Relaxed);
                            }
                            if !c.is_empty() && in_thought_block {
                                in_thought_block = false;
                                output.push_str("\n\n");
                            }
                            output.push_str(c);
                        }

                        if let Some(error) = json.get("error").and_then(|v| v.as_str()) {
                            let _ = tx.send(format!("Error: {}", error));
                            break;
                        }

                        let mut keys: Vec<String> = json.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                        keys.sort();
                        aicoder_log(&format!("[post_to_ai_stream] JSON keys: {:?}", keys));

                        if !output.is_empty() {
                            aicoder_log(&format!("[post_to_ai_stream] extracted output from JSON (len={}): {:?}", output.len(), output));
                            aicoder_log(&format!("[post_to_ai_stream] sending chunk to channel: {:?}", output));
                            if let Err(e) = tx.send(output) {
                                aicoder_log(&format!("[post_to_ai_stream] FAILED to send to channel: {}", e));
                                break;
                            }
                        }

                        if is_done {
                            aicoder_log("[post_to_ai_stream] received done: true, breaking loop");
                            break;
                        }
                    } else {
                        
                        if tx.send(format!("{}\n", line)).is_err() { break; }
                    }
                } else {
                    if tx.send(format!("{}\n", line)).is_err() { break; }
                }
            }
            if in_thought_block {
                let _ = tx.send("\n\n".to_string());
            }
        }
        Err(e) => {
            let _ = tx.send(format!("error <- {}", e));
        }
    }
}

fn post_to_ai_sync(endpoint: &CoderEndpoint, model: &str, prompt: &str, options: serde_json::Map<String, Value>) -> io::Result<String> {
    let url = endpoint.generate_url();
    let mut request_json = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false
    });
    if let Some(obj) = request_json.as_object_mut() {
        if let Some(thinking) = options.get("thinking") {
            obj.insert("think".to_string(), thinking.clone());
        }
        obj.insert("options".to_string(), Value::Object(options));
    }
    let payload = request_json.to_string();
    
    let response = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(60))
        .send_string(&payload)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        
    let json_str = response.into_string()?;
    let json: Value = serde_json::from_str(&json_str)?;

    if let Some(in_tokens) = json.get("prompt_eval_count").and_then(|v| v.as_u64()) {
        INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
    }
    if let Some(out_tokens) = json.get("eval_count").and_then(|v| v.as_u64()) {
        OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
    }
    if let Some(usage) = json.get("usage") {
        if let Some(in_tokens) = usage.get("prompt_tokens").and_then(|v| v.as_u64()) {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    if let Some(usage) = json.get("usageMetadata") {
        if let Some(in_tokens) = usage.get("promptTokenCount").and_then(|v| v.as_u64()) {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.get("candidatesTokenCount").and_then(|v| v.as_u64()) {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    
    let content = json.get("response").and_then(|v| v.as_str())
        .or_else(|| json.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()))
        .or_else(|| json.get("content").and_then(|v| v.as_str()))
        .or_else(|| json.get("thinking").and_then(|v| v.as_str()))
        .or_else(|| json.get("reasoning_content").and_then(|v| v.as_str()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::Other, format!("No response content in sync reply. Available keys: {:?}", json.as_object().map(|o| o.keys().collect::<Vec<_>>()))))?;
        
    Ok(content.to_string())
}

fn fetch_url(url: &str) -> io::Result<String> {
    let response = ureq::get(url)
        .timeout(Duration::from_millis(CODER_REQUEST_TIMEOUT_MS))
        .call()
        .map_err(map_ureq_error)?;
    response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))
}

fn map_ureq_error(error: ureq::Error) -> io::Error {
    match error {
        ureq::Error::Status(code, response) => io::Error::other(
            format!("aicoder: fetch failed with HTTP {code} for {}", response.get_url()),
        ),
        ureq::Error::Transport(transport) => io::Error::other(transport.to_string()),
    }
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    crate::input::is_plain_text_input(modifiers)
}
