macro_rules! aicoder_sidebar_rendering {
    () => {
    fn id(&self) -> &'static str {
        CODER_SIDEBAR_EXTENSION_ID
    }

    fn on_open_files_changed(&mut self, files: Vec<PathBuf>) {
        self.set_open_files(files);
    }

    fn label(&self) -> &'static str {
        CODER_LABEL
    }

    fn command_label(&self) -> String {
        if self.attachments.is_empty() {
            CODER_COMMAND_PREFIX.to_string()
        } else {
            format!("{CODER_COMMAND_PREFIX} +{}", self.attachments.len())
        }
    }

    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>> {
        let width = inner_width.max(1) as usize;
        let wrap_width = width;

        
        let mut chrome_lines: Vec<String> = vec![CODER_TITLE.to_string()];
        chrome_lines.push(format!("endpoint: {}", self.endpoint.url()));
        chrome_lines.push(format!("method: {CODER_HTTP_METHOD}"));
        chrome_lines.push(CODER_COMMANDS_HINT.to_string());
        chrome_lines.push(CODER_HELP_HINT.to_string());
        if !self.attachments.is_empty() {
            chrome_lines.push(CODER_ATTACHMENT_HEADER.to_string());
            for attachment in &self.attachments {
                chrome_lines.push(format!("- {}", self.display_path(attachment)));
            }
        }

        let mut lines = Vec::new();
        
        
        for raw in chrome_lines {
            for wrapped in wrap_text_to_lines(&raw, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        }
        lines.push(Line::from(""));

        
        if self.transcript.is_empty() && self.streaming_response.is_empty() {
            for wrapped in wrap_text_to_lines(CODER_EMPTY_TRANSCRIPT, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        } else {
            
            let mut i = 0;
            let transcript_len = self.transcript.len();
            while i < transcript_len {
                let is_response = self.transcript[i].starts_with(CODER_RESPONSE_PREFIX);
                let is_request = self.transcript[i].starts_with(CODER_REQUEST_PREFIX);
                let is_tool = self.transcript[i].starts_with(CODER_TOOL_PREFIX);
                let is_help = self.transcript[i].starts_with(CODER_HELP_PREFIX);
                
                let block_prefix = if is_response { Some(CODER_RESPONSE_PREFIX) } 
                                  else if is_request { Some(CODER_REQUEST_PREFIX) } 
                                  else if is_tool { Some(CODER_TOOL_PREFIX) }
                                  else if is_help { Some(CODER_HELP_PREFIX) }
                                  else { None };
                
                let mut block_lines = Vec::new();
                loop {
                    let current_raw = &self.transcript[i];
                    let body = if let Some(p) = block_prefix {
                        if current_raw.starts_with(p) { &current_raw[p.len()..] } else { current_raw.as_str() }
                    } else {
                        current_raw.as_str()
                    };
                    block_lines.push(body);
                    i += 1;
                    if i >= transcript_len { break; }
                    if self.transcript[i].starts_with(CODER_RESPONSE_PREFIX) 
                       || self.transcript[i].starts_with(CODER_REQUEST_PREFIX)
                       || self.transcript[i].starts_with(CODER_TOOL_PREFIX)
                       || self.transcript[i].starts_with(CODER_HELP_PREFIX) {
                        break;
                    }
                }
                self.render_block(&mut lines, &block_lines, block_prefix, is_response || is_tool, is_request, wrap_width);
            }

            let stripped_streaming = format_think_tags(&self.streaming_response);
            
            if self.rx.is_some() && stripped_streaming.is_empty() {
                let spinner = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
                let frame = spinner[self.spinner_frame % spinner.len()];
                let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
                
                let thinking_text = if out_toks > 0 {
                    format!("{} AI is reasoning ({} tokens)...", frame, out_toks)
                } else {
                    format!("{} AI is processing...", frame)
                };
                lines.push(Line::from(vec![Span::styled(thinking_text, Style::default().fg(Color::Yellow))]));
            }

            
            if !stripped_streaming.is_empty() {
                let block_lines: Vec<&str> = stripped_streaming.lines().collect();
                self.render_block(&mut lines, &block_lines, Some(CODER_RESPONSE_PREFIX), true, false, wrap_width);
            }
        }

        
        let mut footer_lines: Vec<String> = Vec::new();
        footer_lines.push(CODER_EMPTY_LINE.to_string());
        let provider_label = if self.provider_open { "[-] Provider" } else { "[+] Provider" };
        let model_label = if self.model_open { "[-] Model" } else { "[+] Model" };
        let options_label = if self.options_open { "[-] Options" } else { "[+] Options" };
        let view_label = if self.markdown_parsed { "[-] [Parsed]" } else { "[+] [Raw]" };
        let in_toks = INPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        footer_lines.push(format!("<sep>{}:</sep> Ollama - <sep>{}:</sep> {} - <sep>Tokens:</sep> In {}, Out {} - <sep>{}: [Details]</sep> - <sep>View:</sep> <sep>{}</sep>", provider_label, model_label, self.model, in_toks, out_toks, options_label, view_label));
        if self.provider_open {
            footer_lines.push("  > Ollama".to_string());
        }
        if self.model_open {
            if self.available_models.is_empty() {
                footer_lines.push("  (Loading models...)".to_string());
            } else {
                for (i, m) in self.available_models.iter().enumerate() {
                    let prefix = if i == self.selected_model_idx { "  > " } else { "    " };
                    footer_lines.push(format!("{prefix}{m}"));
                }
            }
        }
        if self.options_open {
            if self.options.is_empty() {
                footer_lines.push("  (No options available)".to_string());
            } else {
                for (i, (k, v)) in self.options.iter().enumerate() {
                    let prefix = if i == self.selected_option_idx { "  > " } else { "    " };
                    footer_lines.push(format!("{prefix}{k}: {v}"));
                }
            }
        }
        if self.at_symbol_open {
            footer_lines.push("--- Attach File (@) ---".to_string());
            let visible_results = self.at_symbol_results.iter()
                .skip(self.at_symbol_scroll)
                .take(10);
            for (i, entry) in visible_results.enumerate() {
                let idx = i + self.at_symbol_scroll;
                let marker = if idx == self.at_symbol_selected_idx { "> " } else { "  " };
                let indent = "  ".repeat(entry.depth);
                if entry.display_name == "All open files" && entry.path.is_none() {
                    footer_lines.push(format!("{}{}{}", marker, indent, entry.display_name));
                } else if entry.is_dir {
                    let expand_marker = if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) { "[-]" } else { "[+]" }
                    } else { "[+]" };
                    footer_lines.push(format!("{}{}[D]{} {}/", marker, indent, expand_marker, entry.display_name));
                } else {
                    footer_lines.push(format!("{}{}[F] {}", marker, indent, entry.display_name));
                }
            }
            if self.at_symbol_results.len() > 10 + self.at_symbol_scroll {
                footer_lines.push(format!("... {} more", self.at_symbol_results.len() - 10 - self.at_symbol_scroll));
            }
            footer_lines.push(CODER_EMPTY_LINE.to_string());
        }
        let prompt_line = if self.at_symbol_open {
            format!("{CODER_PROMPT_PREFIX}{}@{}", self.draft, self.at_symbol_query)
        } else {
            format!("{CODER_PROMPT_PREFIX}{}", self.draft)
        };
        footer_lines.push(prompt_line);
        footer_lines.push(CODER_EMPTY_LINE.to_string());
        footer_lines.push(CODER_EMPTY_LINE.to_string());

        // Identify prompt prefix to find the cursor injection line dynamically.
        // Also record where footer lines start so we know if the cursor target
        // falls in the pre-footer (transcript/chrome) region instead.
        let footer_start_idx = lines.len();
        let mut prompt_line_idx = None;

        let mut current_phys_idx = lines.len();
        let mut processed_footer = Vec::new();

        for raw in footer_lines {
            let processed = if raw.contains("<sep>") {
                 raw.replace("<sep>", "").replace("</sep>", "")
            } else {
                 raw.clone()
            };
            
            let wrapped = wrap_text_to_lines(&processed, wrap_width);
            if processed.starts_with(CODER_PROMPT_PREFIX) {
                prompt_line_idx = Some(current_phys_idx);
            }
            current_phys_idx += wrapped.len();
            processed_footer.push((processed, wrapped));
        }

        let target_line_idx = if self.cursor_line == usize::MAX {
            prompt_line_idx.unwrap_or(current_phys_idx.saturating_sub(1))
        } else {
            self.cursor_line.min(current_phys_idx.saturating_sub(1))
        };

        // ── Pre-footer cursor injection ──────────────────────────────────────
        // The footer processing loop below only visits lines it is about to
        // push.  If target_line_idx points into chrome/transcript lines that
        // were already pushed, the loop condition can never fire.  Detect that
        // case here and mutate the already-built line directly.
        if self.cursor_line != usize::MAX && target_line_idx < footer_start_idx {
            let col = self.cursor_col;
            if let Some(line) = lines.get_mut(target_line_idx) {
                // Flatten styled spans to a plain string, inject the cursor
                // glyph, then replace the line.  Styling on the cursor line is
                // intentionally dropped (same behaviour as the footer branch).
                let content: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                let char_count = content.chars().count();
                let new_content = if col < char_count {
                    let mut next = String::new();
                    for (idx, c) in content.chars().enumerate() {
                        if idx == col { next.push('┃'); }
                        next.push(c);
                    }
                    next
                } else {
                    let mut s = content;
                    s.push('┃');
                    s
                };
                *line = Line::from(new_content);
            }
        }
        // ────────────────────────────────────────────────────────────────────

        for (processed, wrapped_lines) in processed_footer {
            let is_prompt_line = processed.starts_with(CODER_PROMPT_PREFIX);

            if is_prompt_line && self.cursor_line == usize::MAX {
                // Sticky-bottom (typing) mode: find which wrapped line the cursor
                // actually falls on by tracking character offsets across all wrapped lines.
                let abs_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                let mut chars_consumed: usize = 0;
                let total_wrapped = wrapped_lines.len();
                for (wi, wrapped) in wrapped_lines.into_iter().enumerate() {
                    let line_char_count = wrapped.chars().count();
                    let next_consumed = chars_consumed + line_char_count;
                    let is_last = wi == total_wrapped - 1;

                    if abs_col < next_consumed || is_last {
                        // Cursor lands on this wrapped line.
                        let local_col = abs_col.saturating_sub(chars_consumed);
                        let mut content = wrapped;
                        if local_col < content.chars().count() {
                            let mut next = String::new();
                            for (idx, c) in content.chars().enumerate() {
                                if idx == local_col {
                                    next.push('┃');
                                }
                                next.push(c);
                            }
                            lines.push(Line::from(next));
                        } else {
                            content.push('┃');
                            lines.push(Line::from(content));
                        }
                        break; // remaining wrapped lines of this prompt are after cursor
                    } else {
                        lines.push(Line::from(wrapped));
                        chars_consumed = next_consumed;
                    }
                }
            } else {
                // Non-prompt or manual-cursor mode: inject on the exact physical line.
                // Guard: only inject here for footer-range lines; pre-footer lines
                // were already handled by the block above.
                for wrapped in wrapped_lines {
                    let current_idx = lines.len();
                    if current_idx == target_line_idx && current_idx >= footer_start_idx {
                        let col = self.cursor_col;
                        let mut content = wrapped;
                        if col < content.chars().count() {
                            let mut next = String::new();
                            for (idx, c) in content.chars().enumerate() {
                                if idx == col {
                                    next.push('┃');
                                }
                                next.push(c);
                            }
                            lines.push(Line::from(next));
                        } else {
                            content.push('┃');
                            lines.push(Line::from(content));
                        }
                    } else {
                        lines.push(Line::from(wrapped));
                    }
                }
            }
        }
        lines
    }


    fn scroll(&self) -> usize {
        self.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        if let Some(rx) = &self.models_rx {
            if let Ok(models) = rx.try_recv() {
                self.available_models = models;
                if let Some(idx) = self.available_models.iter().position(|m| m == &self.model) {
                    self.selected_model_idx = idx;
                }
                self.models_rx = None;
            }
        }

        let inner_height = inner.height as usize;
        let inner_width = inner.width as usize;
        self.last_inner_height = inner_height.max(1);
        self.last_inner_width = inner_width.max(1);

        
        let mut updated = false;
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(chunk) => {
                        if !chunk.is_empty() {
                            aicoder_log(&format!("[update_viewport] received chunk: {:?}", chunk));
                            self.streaming_response.push_str(&chunk);
                        } else {
                            aicoder_log("[update_viewport] received empty chunk (ping)");
                        }
                        updated = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        aicoder_log("[update_viewport] stream disconnected");
                        disconnected = true;
                        updated = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        
        if disconnected {
            self.commit_streaming_response();
        }
        
        if self.rx.is_some() && self.streaming_response.is_empty() {
            self.spinner_frame = self.spinner_frame.wrapping_add(1);
        }

        
        let lines = self.render_lines(inner.width);
        let total = lines.len();
        if total == 0 { return; }
        let effective_height = inner_height.max(1);
        let max_scroll = total.saturating_sub(effective_height);
        let was_at_bottom = self.scroll >= max_scroll.saturating_sub(5);

        if self.cursor_line == usize::MAX {
            // Sticky-bottom mode: always snap to the very last line so all
            // footer content (token line, toolbar, prompt) is fully visible.
            // We snap unconditionally so that the virtual cursor is never
            // scrolled off-screen after key navigation without new data.
            self.scroll = max_scroll;
        } else {
            // Manual cursor mode: keep the selected line in view.
            let target_line = self.cursor_line.min(total.saturating_sub(1));
            if updated && was_at_bottom {
                self.scroll = max_scroll;
            } else if target_line < self.scroll {
                self.scroll = target_line;
            } else if target_line >= self.scroll.saturating_add(effective_height) {
                self.scroll = target_line.saturating_sub(effective_height.saturating_sub(1));
            }
        }
        self.scroll = self.scroll.min(max_scroll);
        
        if updated {
            aicoder_log(&format!("[update_viewport] updated: {}, total lines: {}, height: {}, effective_height: {}, scroll: {}, max_scroll: {}", updated, total, inner_height, effective_height, self.scroll, max_scroll));
        }
    }

    fn cursor_position(&self, _inner: Rect) -> Option<Position> {
        // We use a virtual cursor injected in render_lines for visibility and selection.
        // Returning None here hides the physical terminal cursor in this pane.
        None
    }

    };
}
