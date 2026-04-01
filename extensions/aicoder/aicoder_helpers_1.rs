fn format_think_tags(input: &str) -> String {
    let mut result = String::new();
    let mut current = input;
    
    while let Some(start) = current.find("<think>") {
        result.push_str(&current[..start]);
        
        let after_start = &current[start + "<think>".len()..];
        if let Some(end) = after_start.find("</think>") {
            result.push_str("> **AI Thinking:**\n> ");
            let thought = &after_start[..end];
            result.push_str(&thought.replace('\n', "\n> "));
            result.push_str("\n\n");
            current = &after_start[end + "</think>".len()..];
        } else {
            result.push_str("> **AI Thinking:**\n> ");
            result.push_str(&after_start.replace('\n', "\n> "));
            current = "";
            break;
        }
    }
    result.push_str(current);
    
    result
}

fn parse_copilot_instruction_document(content: &str) -> CopilotInstructionDocument {
    let normalized = content.replace(CODER_WINDOWS_NEWLINE, CODER_NEWLINE);
    let opening = format!("{CODER_FRONTMATTER_DELIMITER}{CODER_NEWLINE}");
    let closing = format!("{CODER_NEWLINE}{CODER_FRONTMATTER_DELIMITER}{CODER_NEWLINE}");

    if let Some(rest) = normalized.strip_prefix(&opening) {
        if let Some(frontmatter_end) = rest.find(&closing) {
            let frontmatter = parse_copilot_instruction_frontmatter(&rest[..frontmatter_end]);
            let body_start = frontmatter_end + closing.len();
            return CopilotInstructionDocument {
                frontmatter,
                body: rest[body_start..].trim().to_string(),
            };
        }
    }

    CopilotInstructionDocument {
        frontmatter: CopilotInstructionFrontmatter::default(),
        body: normalized.trim().to_string(),
    }
}

fn parse_copilot_instruction_frontmatter(content: &str) -> CopilotInstructionFrontmatter {
    let mut frontmatter = CopilotInstructionFrontmatter::default();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, raw_value)) = trimmed.split_once(CODER_FRONTMATTER_KEY_VALUE_SEPARATOR) else {
            continue;
        };

        let parsed_values = parse_copilot_instruction_list(raw_value);
        match key.trim() {
            CODER_FRONTMATTER_APPLY_TO => frontmatter.apply_to_patterns.extend(parsed_values),
            CODER_FRONTMATTER_EXCLUDE_AGENT => frontmatter.exclude_agents.extend(
                parsed_values
                    .into_iter()
                    .map(|value| value.to_ascii_lowercase()),
            ),
            _ => {}
        }
    }

    frontmatter
}

fn parse_copilot_instruction_list(raw_value: &str) -> Vec<String> {
    trim_wrapping_quotes(raw_value.trim())
        .split(CODER_FRONTMATTER_LIST_SEPARATOR)
        .map(str::trim)
        .map(trim_wrapping_quotes)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn trim_wrapping_quotes(value: &str) -> &str {
    value
        .strip_prefix(CODER_DOUBLE_QUOTE)
        .and_then(|trimmed| trimmed.strip_suffix(CODER_DOUBLE_QUOTE))
        .or_else(|| {
            value
                .strip_prefix(CODER_SINGLE_QUOTE)
                .and_then(|trimmed| trimmed.strip_suffix(CODER_SINGLE_QUOTE))
        })
        .unwrap_or(value)
}

fn matches_instruction_context_paths(patterns: &[String], relative_context_paths: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        relative_context_paths
            .iter()
            .any(|relative_path| matches_instruction_pattern(pattern, relative_path))
    })
}

fn matches_instruction_pattern(pattern: &str, relative_path: &str) -> bool {
    let normalized_pattern = normalize_instruction_pattern(pattern);
    if normalized_pattern.is_empty() {
        return false;
    }

    let match_options = MatchOptions {
        case_sensitive: true,
        require_literal_separator: true,
        require_literal_leading_dot: false,
    };

    match Pattern::new(&normalized_pattern) {
        Ok(pattern) => pattern.matches_with(relative_path, match_options),
        Err(error) => {
            aicoder_log(&format!(
                "[matches_instruction_pattern] invalid pattern {:?}: {}",
                normalized_pattern,
                error
            ));
            false
        }
    }
}

fn normalize_instruction_pattern(pattern: &str) -> String {
    pattern
        .trim()
        .trim_start_matches(CODER_CURRENT_DIR_PREFIX)
        .trim_start_matches(CODER_ROOT_DIR_PREFIX)
        .replace(CODER_WINDOWS_PATH_SEPARATOR, CODER_UNIX_PATH_SEPARATOR)
}

fn display_path_from_root(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|relative| relative.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

fn build_history_block(current_summary: Option<&str>, history: &[(String, String)]) -> String {
    let mut history_block = String::new();
    if let Some(summary) = current_summary.filter(|value| !value.trim().is_empty()) {
        history_block.push_str("Previous Conversation Summary:\n");
        history_block.push_str(summary);
        history_block.push_str("\n\n");
    }

    for (request, response) in history {
        history_block.push_str("User: ");
        history_block.push_str(request);
        history_block.push_str("\nAssistant: ");
        history_block.push_str(response);
        history_block.push_str("\n\n");
    }

    history_block
}

fn build_chat_messages(
    request_body: &str,
    current_summary: Option<&str>,
    history: &[(String, String)],
) -> Vec<CoderChatMessage> {
    let mut messages = vec![CoderChatMessage::system(CODER_TOOL_SYSTEM_PROMPT)];

    if let Some(summary) = current_summary.filter(|value| !value.trim().is_empty()) {
        messages.push(CoderChatMessage::system(format!(
            "Conversation Summary:\n{summary}"
        )));
    }

    for (request, response) in history {
        messages.push(CoderChatMessage::user(request.clone()));
        messages.push(CoderChatMessage::assistant(response.clone()));
    }

    messages.push(CoderChatMessage::user(request_body.to_string()));
    messages
}

fn build_chat_tool_definitions() -> Vec<CoderChatToolDefinition> {
    vec![
        CoderChatToolDefinition {
            kind: "function".to_string(),
            function: CoderChatToolFunctionDefinition {
                name: CODER_RUN_LINUX_TOOL_NAME.to_string(),
                description: CODER_RUN_LINUX_TOOL_DESCRIPTION.to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "string",
                            "description": "The full Linux shell command to run inside the workspace directory."
                        }
                    },
                    "required": ["command"]
                }),
            },
        },
        CoderChatToolDefinition {
            kind: "function".to_string(),
            function: CoderChatToolFunctionDefinition {
                name: CODER_FETCH_WEBPAGE_TOOL_NAME.to_string(),
                description: CODER_FETCH_WEBPAGE_TOOL_DESCRIPTION.to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "url": {
                            "type": "string",
                            "description": "The HTTP or HTTPS URL to fetch."
                        }
                    },
                    "required": ["url"]
                }),
            },
        },
    ]
}

fn format_chat_message_content(message: &CoderChatMessage) -> String {
    let mut parts = Vec::new();
    if let Some(thinking) = message.thinking.as_deref().filter(|value| !value.trim().is_empty()) {
        parts.push(format!(
            "> **AI Thinking:**\n> {}",
            thinking.replace('\n', "\n> ")
        ));
    }
    if !message.content.trim().is_empty() {
        parts.push(message.content.clone());
    }
    parts.join("\n\n")
}

fn run_command_in_dir(cwd: &Path, command_text: &str) -> io::Result<CommandExecution> {
    let output = Command::new(CODER_DEFAULT_SHELL)
        .arg("-lc")
        .arg(command_text)
        .current_dir(cwd)
        .output()?;
    Ok(CommandExecution {
        exit_code: output.status.code().unwrap_or_default(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

fn execute_tool_call(cwd: &Path, tool_call: &CoderToolCall) -> ExecutedToolCall {
    let tool_name = tool_call.function.name.clone();
    let content = match tool_name.as_str() {
        CODER_RUN_LINUX_TOOL_NAME => match serde_json::from_value::<RunLinuxCommandArguments>(tool_call.function.arguments.clone()) {
            Ok(arguments) => match run_command_in_dir(cwd, &arguments.command) {
                Ok(execution) => serde_json::json!({
                    "command": arguments.command,
                    "exit_code": execution.exit_code,
                    "stdout": execution.stdout,
                    "stderr": execution.stderr,
                })
                .to_string(),
                Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
            },
            Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
        },
        CODER_FETCH_WEBPAGE_TOOL_NAME => match serde_json::from_value::<FetchWebpageArguments>(tool_call.function.arguments.clone()) {
            Ok(arguments) => match fetch_url(&arguments.url) {
                Ok(content) => serde_json::json!({
                    "url": arguments.url,
                    "content": content,
                })
                .to_string(),
                Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
            },
            Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
        },
        _ => serde_json::json!({
            "error": format!("Unsupported tool call: {tool_name}"),
        })
        .to_string(),
    };

    ExecutedToolCall { tool_name, content }
}

fn update_token_totals_from_chat_response(response: &CoderChatResponse) {
    if let Some(in_tokens) = response.prompt_eval_count {
        INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
    }
    if let Some(out_tokens) = response.eval_count {
        OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
    }
    if let Some(usage) = &response.usage {
        if let Some(in_tokens) = usage.prompt_tokens {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.completion_tokens {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    if let Some(usage_metadata) = &response.usage_metadata {
        if let Some(in_tokens) = usage_metadata.prompt_token_count {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage_metadata.candidates_token_count {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
}

