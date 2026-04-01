macro_rules! aicoder_mouse_controls {
    () => {
    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[handle_click] x: {}, y: {}", column, row));
        if inner.width == 0 || inner.height == 0 {
            return Vec::new();
        }

        
        let lines = self.render_lines(inner.width);
        let clicked_line_idx = (row as usize)
            .saturating_sub(inner.y as usize)
            .saturating_add(self.scroll);
        if clicked_line_idx >= lines.len() {
            return Vec::new();
        }
        let line_text = lines[clicked_line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
        
        if clicked_line_idx >= lines.len().saturating_sub(3) {
            self.cursor_line = usize::MAX;
        } else {
            self.cursor_line = clicked_line_idx;
        }
        let mut local_col = (column as usize).saturating_sub(inner.x as usize);
        let min_col = if line_text.starts_with(CODER_PROMPT_PREFIX) {
            CODER_PROMPT_PREFIX.len()
        } else {
            0
        };
        let mut max_col = lines[clicked_line_idx].width();
        if (line_text.contains("[Parsed]") || line_text.contains("[Raw]")) && line_text.contains("View:") {
            if let Some(pos) = line_text.rfind(']') {
                max_col = line_text[..pos].chars().count();
            }
        }
        local_col = local_col.clamp(min_col, max_col);
        self.cursor_col = local_col;

        
        if self.at_symbol_open {
            let mut clicked_entry = None;
            for (idx, entry) in self.at_symbol_results.iter().enumerate() {
                let indent = "  ".repeat(entry.depth);
                let full_expected = if entry.display_name == "All open files" && entry.path.is_none() {
                    format!("{}{}", indent, entry.display_name)
                } else if entry.is_dir {
                    let expand_marker = if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) { "[-]" } else { "[+]" }
                    } else { "[+]" };
                    format!("{}[D]{} {}/", indent, expand_marker, entry.display_name)
                } else {
                    format!("{}[F] {}", indent, entry.display_name)
                };

                if line_text.contains(&full_expected) {
                    clicked_entry = Some((idx, entry.clone()));
                    break;
                }
            }

            if let Some((idx, entry)) = clicked_entry {
                self.at_symbol_selected_idx = idx;
                if entry.is_dir {
                    if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) {
                            self.at_symbol_expanded.remove(path);
                        } else {
                            self.at_symbol_expanded.insert(path.clone());
                        }
                        self.update_at_symbol_results();
                    }
                } else {
                    let mut commands = Vec::new();
                    if entry.display_name == "All open files" && entry.path.is_none() {
                        let open_paths: Vec<String> = self.open_files.iter().map(|f| self.display_path(f)).collect();
                        for path_str in open_paths {
                            commands.extend(self.attach_file(&path_str));
                        }
                    } else if let Some(path) = &entry.path {
                        let path_str = self.display_path(path);
                        commands.extend(self.attach_file(&path_str));
                        self.draft.push_str(&entry.display_name);
                    }
                    self.at_symbol_open = false;
                    self.at_symbol_query.clear();
                    self.cursor_line = usize::MAX;
                    self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                    return commands;
                }
                return Vec::new();
            }
        }

        
        if line_text.contains("Provider:") || line_text.contains("Model:") || line_text.contains("Options:") || line_text.contains("View:") || line_text.contains("Markdown") {
            let mut current_pos = 0;
            for part in line_text.split('|') {
                let part_len = part.chars().count();
                if local_col >= current_pos && local_col < current_pos + part_len {
                    if part.contains("Provider:") {
                        self.provider_open = !self.provider_open;
                        if self.provider_open { self.model_open = false; self.options_open = false; }
                        return Vec::new();
                    } else if part.contains("Model:") {
                        self.model_open = !self.model_open;
                        if self.model_open {
                            self.provider_open = false;
                            self.options_open = false;
                            self.fetch_models_async();
                        }
                        return Vec::new();
                    } else if part.contains("Options:") {
                        self.options_open = !self.options_open;
                        if self.options_open {
                            self.provider_open = false;
                            self.model_open = false;
                        }
                        return Vec::new();
                    } else if part.contains("View:") || part.contains("Markdown") {
                        self.markdown_parsed = !self.markdown_parsed;
                        return Vec::new();
                    }
                }
                current_pos += part_len + 1; 
            }
        }

        
        let trimmed = line_text.trim();
        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
            if self.model_open {
                self.selected_model_idx = idx;
                self.model = self.available_models[idx].clone();
                self.selected_model_idx = idx;
                self.model_open = false;
                self.update_model_specific_options();
                let msg = format!("{CODER_MODEL_SWITCHED_PREFIX}{}", self.model);
                return vec![SidebarCommand::SetStatus(msg)];
            }
        }

        
        let candidate_key = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
        let mut keys: Vec<String> = self.options.keys().cloned().collect();
        keys.sort();
        if let Some(idx) = keys.iter().position(|k| k == candidate_key) {
            if self.options_open {
                self.selected_option_idx = idx;
                let key = &keys[idx];
                if let Some(val) = self.options.get_mut(key) {
                    match val {
                        Value::Bool(b) => *val = Value::Bool(!*b),
                        Value::Number(n) => {
                            if key == "temperature" || key == "top_p" || key == "repeat_penalty" {
                                let current = n.as_f64().unwrap_or(0.7);
                                let step = if key == "repeat_penalty" { 0.1 } else { 0.1 };
                                let mut next = current + step;
                                if key == "temperature" || key == "top_p" {
                                    if next > 1.0 { next = 0.0; }
                                } else if key == "repeat_penalty" {
                                    if next > 2.0 { next = 0.0; }
                                }
                                *val = Value::Number(serde_json::Number::from_f64((next * 10.0).round() / 10.0).unwrap());
                            } else if key == "num_ctx" || key == "top_k" {
                                let current = n.as_i64().unwrap_or(2048);
                                if key == "num_ctx" {
                                    let next = if current >= 32768 { 512 } else { current * 2 };
                                    *val = Value::Number(next.into());
                                } else if key == "top_k" {
                                    let next = if current >= 100 { 0 } else { current + 10 };
                                    *val = Value::Number(next.into());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                return Vec::new();
            }
        }
        Vec::new()

    }

    };
}

macro_rules! aicoder_sidebar_state {
    () => {
    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        aicoder_log("[on_activated] extension became active");
        vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())]
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedCoderState {
            draft: self.draft.clone(),
            attachments: self
                .attachments
                .iter()
                .map(|path| self.display_path(path))
                .collect(),
            options: self.options.clone(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        aicoder_log(&format!("[restore_state] cwd: {:?}, state present: {}", cwd, state.is_some()));
        self.cwd = cwd.to_path_buf();
        self.roots = vec![cwd.to_path_buf()];
        self.draft.clear();
        self.attachments.clear();
        self.transcript.clear();
        self.scroll = 0;
        let Some(value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedCoderState>(value.clone()) else {
            aicoder_log("[restore_state] failed to deserialize state");
            return;
        };
        self.draft = persisted.draft;
        if !persisted.options.is_empty() {
            self.options = persisted.options;
            self.options.insert("thinking".to_string(), Value::Bool(self.use_thinking_model));
        }
        self.update_model_specific_options();
        self.attachments = persisted
            .attachments
            .into_iter()
            .filter_map(|path| self.resolve_workspace_path(&path, CODER_ATTACH_ERROR).ok())
            .filter(|path| path.is_file())
            .collect();
        aicoder_log(&format!("[restore_state] restored draft ({} chars) and {} attachments", self.draft.len(), self.attachments.len()));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        if !roots.is_empty() {
            aicoder_log(&format!("[on_roots_changed] roots={:?}", roots));
            self.roots = roots;
        }
    }
    };
}
