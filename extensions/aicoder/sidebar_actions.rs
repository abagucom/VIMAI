macro_rules! aicoder_sidebar_actions {
    () => {
    fn new(cwd: &Path, persisted: Option<&Value>, endpoint: CoderEndpoint, model: String, use_thinking_model: bool, token_count: String, no_of_parallel_requests: usize, attach_shortcut: crate::config::ShortcutBindings, refresh_shortcut: crate::config::ShortcutBindings, summary_trigger_percent: f64, output_buffer_percent: f64, summary_percent: f64, default_show_mode: String) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            endpoint,
            model,
            draft: String::new(),
            attachments: Vec::new(),
            transcript: VecDeque::new(),
            scroll: 0,
            cursor_line: usize::MAX,
            cursor_col: usize::MAX,
            last_inner_width: 80,
            last_inner_height: 24,
            rx: None,
            streaming_response: String::new(),
            provider_open: false,
            model_open: false,
            options_open: false,
            available_models: Vec::new(),
            markdown_parsed: default_show_mode.to_lowercase() != "raw",
            selected_model_idx: 0,
            selected_option_idx: 0,
            options: {
                let mut m = serde_json::Map::new();
                let ctx = if token_count == "lowest" {
                    512
                } else {
                    token_count.parse::<i64>().unwrap_or(2048)
                };
                m.insert("num_ctx".to_string(), Value::Number(ctx.into()));
                m.insert("temperature".to_string(), Value::Number(serde_json::Number::from_f64(0.7).unwrap()));
                m.insert("top_p".to_string(), Value::Number(serde_json::Number::from_f64(0.9).unwrap()));
                m.insert("top_k".to_string(), Value::Number(40.into()));
                m.insert("repeat_penalty".to_string(), Value::Number(serde_json::Number::from_f64(1.1).unwrap()));
                m
            },
            models_rx: None,
            spinner_frame: 0,
            open_files: Vec::new(),
            at_symbol_open: false,
            at_symbol_query: String::new(),
            at_symbol_results: Vec::new(),
            at_symbol_selected_idx: 0,
            at_symbol_scroll: 0,
            at_symbol_expanded: BTreeSet::new(),
            no_of_parallel_requests,
            attach_shortcut,
            refresh_shortcut,
            last_request_payload: None,
            summary_trigger_percent,
            output_buffer_percent,
            summary_percent,
            use_thinking_model,
        };
        sidebar.restore_state(cwd, persisted);
        sidebar.update_model_specific_options();
        aicoder_log("initialized");
        sidebar
    }

    fn submit_input(&mut self) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[submit_input] entering, draft: {:?}", self.draft));
        let input = self.draft.trim().to_string();
        if input.is_empty() {
            aicoder_log("[submit_input] empty input after trim, returning Vec::new()");
            return Vec::new();
        }

        self.commit_streaming_response();

        self.draft.clear();
        aicoder_log(&format!("[submit_input] sending prompt text: {:?}", input));
        let result = self.send_text_request(&input);

        
        self.attachments.clear();
        result
    }

    fn commit_streaming_response(&mut self) {
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(chunk) => {
                        aicoder_log(&format!("[commit_streaming_response] received chunk: {:?}", chunk));
                        self.streaming_response.push_str(&chunk);
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        aicoder_log("[commit_streaming_response] stream disconnected");
                        disconnected = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        
        let in_toks = INPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let is_active = self.rx.is_some();

        let resp = std::mem::take(&mut self.streaming_response);
        if !resp.trim().is_empty() || (is_active && out_toks > 0) {
            let mut final_content = resp.trim().to_string();
            if final_content.starts_with("SUMMARY_UPDATE:") {
                if let Some(idx) = final_content.find("\nBODY:") {
                    let summary = final_content["SUMMARY_UPDATE:".len()..idx].to_string();
                    crate::extensions::history_memory::update_summary(summary.clone());
                    final_content = final_content[idx + "\nBODY:".len()..].to_string().trim().to_string();
                    aicoder_log(&format!("[commit_streaming_response] updated summary memory via history_memory extension: {} chars", summary.len()));
                }
            }
            
            if !final_content.is_empty() {
                let formatted = format_think_tags(&final_content);
                if !formatted.is_empty() {
                    self.push_transcript(CODER_RESPONSE_PREFIX, &formatted);
                    self.push_transcript(CODER_TOOL_PREFIX, &format!("[Tokens: In={}, Out={}]", in_toks, out_toks));
                }
                if let Some(req) = self.last_request_payload.take() {
                    crate::extensions::history_memory::update_history(req, formatted);
                }
            }
        }
        if disconnected || self.rx.is_none() {
            self.rx = None;
        }
    }

    fn send_text_request(&mut self, request: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("Preparing to send text request: {request}"));
        let payload = match self.build_text_request_payload(request) {
            Ok(payload) => payload,
            Err(error) => {
                aicoder_log(&format!("Failed to build payload: {}", error));
                return vec![SidebarCommand::SetError(error.to_string())];
            }
        };
        aicoder_log(&format!("Payload: {}", payload));
        let summary = request.to_string();
        let context_paths = self.attachments.clone();
        let result = self.send_remote_request(&summary, &payload, &context_paths);
        aicoder_log(&format!("send_remote_request result: {:?}", result));
        result
    }

    fn attach_file(&mut self, argument: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[attach_file] argument: {:?}", argument));
        let path = match self.resolve_workspace_path(argument, CODER_ATTACH_ERROR) {
            Ok(path) => {
                if path.is_file() {
                    path
                } else {
                    
                    let mut found = None;
                    if let Ok(entries) = walkdir::WalkDir::new(&self.cwd).into_iter().collect::<Result<Vec<_>, _>>() {
                        for entry in entries {
                            let f = entry.path();
                            if f.file_name().map(|n| n == argument.trim()).unwrap_or(false) && f.is_file() {
                                found = Some(f.to_path_buf());
                                break;
                            }
                        }
                    }
                    if let Some(found_path) = found {
                        aicoder_log(&format!("[attach_file] recursively found: {:?}", found_path));
                        found_path
                    } else {
                        aicoder_log(&format!("[attach_file] not found: {:?}", argument));
                        return vec![SidebarCommand::SetError(io::Error::from(io::ErrorKind::NotFound).to_string())];
                    }
                }
            },
            Err(error) => {
                aicoder_log(&format!("[attach_file] error resolving path: {}", error));
                return vec![SidebarCommand::SetError(error.to_string())];
            }
        };
        if !self.attachments.iter().any(|candidate| candidate == &path) {
            aicoder_log(&format!("[attach_file] adding to attachments: {:?}", path));
            self.attachments.push(path.clone());
        } else {
            aicoder_log(&format!("[attach_file] already attached: {:?}", path));
        }
        
        self.push_transcript(CODER_ATTACHED_STATUS_PREFIX, &self.display_path(&path));
        vec![SidebarCommand::SetStatus(format!(
            "{CODER_ATTACHED_STATUS_PREFIX}{}",
            self.display_path(&path)
        ))]
    }

    fn update_model_specific_options(&mut self) {
        // Unconditionally sync the option parameter logic so we send this parameter to Ollama or the backed
        self.options.insert("thinking".to_string(), Value::Bool(self.use_thinking_model));
    }

    fn fetch_models_async(&mut self) {
        aicoder_log("[fetch_models_async] spawning thread to fetch tags");
        let (models_tx, models_rx) = std::sync::mpsc::channel();
        let fetch_endpoint = self.endpoint.clone();
        std::thread::spawn(move || {
            let fetch_url = format!("http://{}:{}/api/tags", fetch_endpoint.host, fetch_endpoint.port);
            aicoder_log(&format!("[fetch_models_async] fetching from: {}", fetch_url));
            if let Ok(response) = ureq::get(&fetch_url).timeout(std::time::Duration::from_secs(5)).call() {
                if let Ok(json_str) = response.into_string() {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                        if let Some(models) = json.get("models").and_then(|m| m.as_array()) {
                            let model_names: Vec<String> = models.iter()
                                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                                .collect();
                            aicoder_log(&format!("[fetch_models_async] found {} models", model_names.len()));
                            let _ = models_tx.send(model_names);
                        }
                    }
                }
            } else {
                aicoder_log("[fetch_models_async] request failed");
            }
        });
        self.models_rx = Some(models_rx);
    }

    };
}
