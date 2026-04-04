macro_rules! aicoder_transport_and_navigation {
    () => {
    fn send_remote_request(
        &mut self,
        summary: &str,
        request_body: &str,
        context_paths: &[PathBuf],
    ) -> Vec<SidebarCommand> {
        let request_body_with_instructions =
            match self.build_request_body_with_copilot_instructions(request_body, context_paths) {
                Ok(body) => body,
                Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
            };
        if self.no_of_parallel_requests == 1 && self.rx.is_some() {
            aicoder_log("[send_remote_request] blocking parallel request");
            return vec![SidebarCommand::SetError("Please wait for the current request to complete.".to_string())];
        }
        aicoder_log(&format!("--- NEW REQUEST ---"));
        aicoder_log(&format!("request summary: {}", summary));
        aicoder_log(&format!("request raw body: {}", request_body));
        aicoder_log(&format!("request full body: {}", request_body_with_instructions));
        
        self.commit_streaming_response();
        
        INPUT_TOKENS_TOTAL.store(0, Ordering::Relaxed);
        OUTPUT_TOKENS_TOTAL.store(0, Ordering::Relaxed);
        
        self.push_transcript(CODER_REQUEST_PREFIX, summary);
        self.last_request_payload = Some(request_body.to_string());
        
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.streaming_response.clear();
        
        let endpoint = self.endpoint.clone();
        let model = self.model.clone();
        let body = request_body_with_instructions;
        let options = self.options.clone();
        let cwd = self.cwd.clone();
        
        
        let (current_summary, history) = crate::extensions::history_memory::get_history_content();
        let trigger_pct = self.summary_trigger_percent;
        let buffer_pct = self.output_buffer_percent;
        let summary_pct = self.summary_percent;
        
        aicoder_log(&format!("[send_remote_request] spawning thread for endpoint: {}, model: {}", endpoint.url(), model));
        std::thread::spawn(move || {
            aicoder_log("[send_remote_request] stream thread started");
            
            let num_ctx = options.get("num_ctx").and_then(|v| v.as_i64()).unwrap_or(2048) as usize;
            let output_buffer = (num_ctx as f64 * buffer_pct) as usize;
            let _max_input = num_ctx.saturating_sub(output_buffer);
            let trigger = (num_ctx as f64 * trigger_pct) as usize;
            let summary_size = (num_ctx as f64 * summary_pct) as usize;
            
            let final_history_block = build_history_block(current_summary.as_deref(), &history);
            for (idx, (req, resp)) in history.iter().enumerate() {
                aicoder_log(&format!("[send_remote_request] history item {}: req_len={}, resp_len={}", idx, req.len(), resp.len()));
            }
            let full_payload = format!("{}{}", final_history_block, body);
            let total_tokens = crate::extensions::history_memory::estimate_tokens(&full_payload);
            INPUT_TOKENS_TOTAL.store(total_tokens, Ordering::Relaxed);
            
            let mut request_body_with_history = full_payload;
            let mut summary_override = None;
            
            if total_tokens >= trigger {
                aicoder_log(&format!("[send_remote_request] Context trigger hit ({} tokens >= {}), summarising history...", total_tokens, trigger));
                
                let summary_prompt = format!(
                    "Summarize the following conversation history concisely in under {} tokens, focusing on key decisions and facts:\n\n{}",
                    summary_size,
                    final_history_block
                );
                
                if let Ok(new_summary) = post_to_ai_sync(&endpoint, &model, &summary_prompt, options.clone()) {
                    aicoder_log("[send_remote_request] New summary generated");
                    
                    let _ = tx.send(format!("SUMMARY_UPDATE:{}\nBODY:", new_summary));
                    request_body_with_history = format!("Conversation Summary:\n{}\n\nUser: {}", new_summary, body);
                    summary_override = Some(new_summary);
                }
            }

            if model.is_empty() {
                post_to_ai_stream(&endpoint, &model, &request_body_with_history, options, tx);
                return;
            }

            let messages = match summary_override.as_deref() {
                Some(summary_text) => build_chat_messages(&body, Some(summary_text), &[]),
                None => build_chat_messages(&body, current_summary.as_deref(), &history),
            };

            post_chat_with_tools(&endpoint, &model, messages, options, &cwd, tx);
        });
        
        vec![SidebarCommand::ClearError]
    }

    

    fn resolve_workspace_path(&self, raw_path: &str, usage_message: &str) -> io::Result<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, usage_message));
        }
        let input_path = Path::new(trimmed);
        if !input_path.is_absolute() && input_path.components().any(|component| matches!(component, std::path::Component::ParentDir)) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_PARENT_DIR_ERROR));
        }
        let resolved = if input_path.is_absolute() {
            input_path.to_path_buf()
        } else {
            self.cwd.join(input_path)
        };

        let workspace_root = fs::canonicalize(&self.cwd).unwrap_or_else(|_| self.cwd.clone());
        if resolved.exists() {
            let canonical = fs::canonicalize(&resolved)?;
            if !canonical.starts_with(&workspace_root) {
                aicoder_log(&format!("[resolve_workspace_path] OUTSIDE WORKSPACE: {:?} (cwd: {:?})", canonical, self.cwd));
                return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_OUTSIDE_WORKSPACE_ERROR));
            }
            aicoder_log(&format!("[resolve_workspace_path] resolved existing path: {:?}", canonical));
            return Ok(canonical);
        }

        if let Some(existing_ancestor) = resolved.ancestors().find(|ancestor| ancestor.exists()) {
            let canonical_ancestor = fs::canonicalize(existing_ancestor)?;
            if !canonical_ancestor.starts_with(&workspace_root) {
                aicoder_log(&format!("[resolve_workspace_path] OUTSIDE WORKSPACE VIA ANCESTOR: {:?} (cwd: {:?})", canonical_ancestor, self.cwd));
                return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_OUTSIDE_WORKSPACE_ERROR));
            }
        } else if !resolved.starts_with(&self.cwd) {
            aicoder_log(&format!("[resolve_workspace_path] OUTSIDE WORKSPACE: {:?} (cwd: {:?})", resolved, self.cwd));
            return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_OUTSIDE_WORKSPACE_ERROR));
        }

        aicoder_log(&format!("[resolve_workspace_path] resolved: {:?}", resolved));
        Ok(resolved)
    }

    fn display_path(&self, path: &Path) -> String {
        path.strip_prefix(&self.cwd)
            .map(|relative| relative.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string())
    }

    fn push_transcript(&mut self, prefix: &str, body: &str) {
        aicoder_log(&format!("[push_transcript] prefix: {:?}, full body: {:?}", prefix, body));
        for (index, line) in body.lines().enumerate() {
            if index == 0 {
                self.transcript.push_back(format!("{prefix}{line}"));
                aicoder_log(&format!("[push_transcript] pushed line 0: {:?}", format!("{prefix}{line}")));
            } else {
                self.transcript.push_back(line.to_string());
                aicoder_log(&format!("[push_transcript] pushed subsequent line: {:?}", line.to_string()));
            }
        }
        if body.is_empty() {
            self.transcript.push_back(prefix.to_string());
            aicoder_log(&format!("[push_transcript] pushed empty body prefix: {:?}", prefix.to_string()));
        }
        aicoder_log(&format!("[push_transcript] total transcript len: {}", self.transcript.len()));
        while self.transcript.len() > CODER_MAX_TRANSCRIPT_LINES {
            self.transcript.pop_front();
        }
        self.scroll = usize::MAX;
        
        self.cursor_line = usize::MAX;
        self.cursor_col = usize::MAX;
    }

    
    
    fn move_cursor_vertical(&mut self, delta: isize, inner_height: usize) {
        if inner_height == 0 {
            return;
        }

        
        
        let lines = self.render_lines(self.last_inner_width as u16);
        let total = lines.len();
        if total == 0 {
            return;
        }
        let start_line = self.cursor_line.min(total.saturating_sub(3));
        let new_line = (start_line as isize).saturating_add(delta);
        self.cursor_line = (new_line.max(0) as usize).min(total.saturating_sub(3));

        
        if self.cursor_line >= total.saturating_sub(1) {
            // Transition to sticky-bottom mode: reset scroll sentinel so
            // update_viewport will snap to max_scroll on the next frame.
            self.cursor_line = usize::MAX;
            self.scroll = usize::MAX;
        } else if self.cursor_line < self.scroll {
            self.scroll = self.cursor_line;
        } else if self.cursor_line >= self.scroll + inner_height {
            self.scroll = self.cursor_line.saturating_sub(inner_height - 1);
        }
    }

    fn move_cursor_horizontal(&mut self, delta: isize) {
        let lines = self.render_lines(self.last_inner_width as u16);
        let total = lines.len();
        if total == 0 { return; }

        // In sticky-bottom mode (at the prompt) horizontal wrapping doesn't
        // apply — the prompt has no "next line" to wrap into.
        let in_sticky = self.cursor_line == usize::MAX;
        let idx = self.cursor_line.min(total.saturating_sub(3));
        let line_text: String = lines[idx].spans.iter().map(|s| s.content.as_ref()).collect();

        let min_col = if line_text.starts_with(CODER_PROMPT_PREFIX) {
            CODER_PROMPT_PREFIX.len()
        } else {
            0
        };

        let mut max_col = lines[idx].width();
        let is_prompt_line = line_text.starts_with(CODER_PROMPT_PREFIX);

        if !is_prompt_line {
            if (line_text.contains("[Parsed]") || line_text.contains("[Raw]")) && line_text.contains("View:") {
                if let Some(pos) = line_text.rfind(']') {
                    max_col = line_text[..pos].chars().count();
                }
            }
        }

        let current_col = if self.cursor_col == usize::MAX { max_col } else { self.cursor_col };
        let new_col = (current_col as isize).saturating_add(delta);

        // ── Vim whichwrap+=h,l behaviour ────────────────────────────────────
        // l at end-of-line  →  col 0 of next line
        // h at start-of-line → end of previous line
        let inner_height = self.last_inner_height;

        if !in_sticky && new_col > max_col as isize {
            // Forward wrap: jump to start of next navigable line.
            let next = idx + 1;
            // total.saturating_sub(3) is the last navigable index (same bound
            // as move_cursor_vertical).  Going further enters sticky mode but
            // we prefer to simply stop — pressing j will handle that.
            if next <= total.saturating_sub(3) {
                self.cursor_line = next;
                let next_text: String = lines[next].spans.iter().map(|s| s.content.as_ref()).collect();
                self.cursor_col = if next_text.starts_with(CODER_PROMPT_PREFIX) {
                    CODER_PROMPT_PREFIX.len()
                } else {
                    0
                };
                // Scroll so the new line stays visible.
                if self.cursor_line < self.scroll {
                    self.scroll = self.cursor_line;
                } else if self.cursor_line >= self.scroll + inner_height {
                    self.scroll = self.cursor_line.saturating_sub(inner_height.saturating_sub(1));
                }
            }
        } else if !in_sticky && new_col < min_col as isize && idx > 0 {
            // Backward wrap: jump to end of previous line.
            let prev = idx - 1;
            self.cursor_line = prev;
            let prev_text: String = lines[prev].spans.iter().map(|s| s.content.as_ref()).collect();
            let prev_max = if (prev_text.contains("[Parsed]") || prev_text.contains("[Raw]"))
                && prev_text.contains("View:")
            {
                if let Some(pos) = prev_text.rfind(']') {
                    prev_text[..pos].chars().count()
                } else {
                    lines[prev].width()
                }
            } else {
                lines[prev].width()
            };
            self.cursor_col = prev_max;
            // Scroll so the new line stays visible.
            if self.cursor_line < self.scroll {
                self.scroll = self.cursor_line;
            } else if self.cursor_line >= self.scroll + inner_height {
                self.scroll = self.cursor_line.saturating_sub(inner_height.saturating_sub(1));
            }
        } else {
            // Normal horizontal movement (no wrap needed).
            self.cursor_col = (new_col.max(min_col as isize) as usize).min(max_col);
        }
        // ────────────────────────────────────────────────────────────────────
    }

    };
}
