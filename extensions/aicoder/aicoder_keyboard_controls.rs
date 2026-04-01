macro_rules! aicoder_keyboard_controls {
    () => {
    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &config.shortcuts;
        match code {
            KeyCode::Enter => {
                if self.at_symbol_open {
                    let mut commands = Vec::new();
                    let selected = self.at_symbol_results.get(self.at_symbol_selected_idx).cloned();
                    if let Some(selected) = selected {
                        if selected.display_name == "All open files" && selected.path.is_none() {
                            let open_paths: Vec<String> = self.open_files.iter().map(|f| self.display_path(f)).collect();
                            for path_str in open_paths {
                                commands.extend(self.attach_file(&path_str));
                            }
                            self.at_symbol_open = false;
                            self.at_symbol_query.clear();
                            self.cursor_line = usize::MAX;
                            self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                        } else if selected.is_dir {
                            if let Some(path) = selected.path {
                                if self.at_symbol_expanded.contains(&path) {
                                    self.at_symbol_expanded.remove(&path);
                                } else {
                                    self.at_symbol_expanded.insert(path);
                                }
                                self.update_at_symbol_results();
                            }
                            return Vec::new();
                        } else {
                            if let Some(path) = selected.path {
                                let path_str = self.display_path(&path);
                                commands.extend(self.attach_file(&path_str));
                                self.draft.push_str(&selected.display_name);
                            }
                            self.at_symbol_open = false;
                            self.at_symbol_query.clear();
                            self.cursor_line = usize::MAX;
                            self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                        }
                    }
                    return commands;
                }

                let lines = self.render_lines(self.last_inner_width as u16);
                let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();

                if self.cursor_line == usize::MAX || line_text.starts_with(CODER_PROMPT_PREFIX) {
                    return self.submit_input();
                }

                if line_text.contains("Provider:") || line_text.contains("Model:") || line_text.contains("Options:") || line_text.contains("View:") {
                    let mut current_pos = 0;
                    for part in line_text.split(" - ") {
                        let part_len = part.chars().count();
                        if self.cursor_col >= current_pos && self.cursor_col < current_pos + part_len + 3 {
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
                            } else if part.contains("View:") {
                                self.markdown_parsed = !self.markdown_parsed;
                                
                                let new_lines = self.render_lines(self.last_inner_width as u16);
                                let new_line_text = new_lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                                let mut max_col = new_lines[line_idx].width();
                                if (new_line_text.contains("[Parsed]") || new_line_text.contains("[Raw]")) && new_line_text.contains("View:") {
                                    if let Some(pos) = new_line_text.rfind(']') {
                                        max_col = pos;
                                    }
                                }
                                self.cursor_col = self.cursor_col.min(max_col);
                                return Vec::new();
                            }
                        }
                        current_pos += part_len + 3; 
                    }
                }

                if self.options_open && !self.options.is_empty() {
                    let trimmed = line_text.trim();
                    let candidate_key = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                    let mut keys: Vec<String> = self.options.keys().cloned().collect();
                    keys.sort();
                    if let Some(idx) = keys.iter().position(|k| k == candidate_key) {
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

                if self.model_open && !self.available_models.is_empty() {
                    let trimmed = line_text.trim();
                    let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                    if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                        self.selected_model_idx = idx;
                        self.model = self.available_models[idx].clone();
                        self.update_model_specific_options();
                        self.model_open = false;
                        let msg = format!("{CODER_MODEL_SWITCHED_PREFIX}{}", self.model);
                        return vec![SidebarCommand::SetStatus(msg)];
                    }
                }

                if self.model_open {
                    if let Some(m) = self.available_models.get(self.selected_model_idx) {
                        self.model = m.clone();
                    }
                    self.model_open = false;
                    return Vec::new();
                }
                if self.options_open {
                    self.options_open = false;
                    return Vec::new();
                }
                if self.provider_open {
                    self.provider_open = false;
                    return Vec::new();
                }
                self.submit_input()
            }
            KeyCode::Esc => {
                if self.at_symbol_open {
                    self.at_symbol_open = false;
                    self.at_symbol_query.clear();
                    return Vec::new();
                }
                if self.model_open || self.provider_open || self.options_open {
                    self.model_open = false;
                    self.provider_open = false;
                    self.options_open = false;
                    return vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())];
                }
                self.draft.clear();
                vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())]
            }
            KeyCode::Backspace => {
                if self.at_symbol_open {
                    if self.at_symbol_query.is_empty() {
                        self.at_symbol_open = false;
                    } else {
                        self.at_symbol_query.pop();
                        self.update_at_symbol_results();
                    }
                } else {
                    self.draft.pop();
                }
                self.cursor_line = usize::MAX;
                self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count() + if self.at_symbol_open { self.at_symbol_query.chars().count() + 1 } else { 0 };
                self.scroll = usize::MAX;
                Vec::new()
            }
            _ if self.attach_shortcut.iter().any(|b| matches_key_combo(code, modifiers, b)) && !self.at_symbol_open => {
                 self.at_symbol_open = true;
                 self.at_symbol_query.clear();
                 self.at_symbol_selected_idx = 0;
                 self.at_symbol_scroll = 0;
                 self.update_at_symbol_results();
                 Vec::new()
            }
            _ if self.refresh_shortcut.iter().any(|b| matches_key_combo(code, modifiers, b)) && self.model_open => {
                
                self.fetch_models_async();
                Vec::new()
            }
            _ if shortcuts.nav_down.iter().any(|b| matches_key_combo(code, modifiers, b)) && (self.at_symbol_open || modifiers.contains(KeyModifiers::CONTROL) || self.draft.is_empty()) => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx + 1 < self.at_symbol_results.len() {
                        self.at_symbol_selected_idx += 1;
                        if self.at_symbol_selected_idx >= self.at_symbol_scroll + 10 {
                            self.at_symbol_scroll = self.at_symbol_selected_idx - 9;
                        }
                    }
                } else {
                    
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(1, h);

                    
                    if self.model_open && !self.available_models.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                            self.selected_model_idx = idx;
                        }
                    }

                    
                    if self.options_open && !self.options.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                        let mut keys: Vec<String> = self.options.keys().cloned().collect();
                        keys.sort();
                        if let Some(idx) = keys.iter().position(|k| k == candidate) {
                            self.selected_option_idx = idx;
                        }
                    }
                }
                Vec::new()
            }
            _ if shortcuts.nav_up.iter().any(|b| matches_key_combo(code, modifiers, b)) && (self.at_symbol_open || modifiers.contains(KeyModifiers::CONTROL) || self.draft.is_empty()) => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx > 0 {
                        self.at_symbol_selected_idx -= 1;
                        if self.at_symbol_selected_idx < self.at_symbol_scroll {
                            self.at_symbol_scroll = self.at_symbol_selected_idx;
                        }
                    }
                } else {
                    
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(-1, h);

                    
                    if self.model_open && !self.available_models.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                            self.selected_model_idx = idx;
                        }
                    }

                    
                    if self.options_open && !self.options.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                        let mut keys: Vec<String> = self.options.keys().cloned().collect();
                        keys.sort();
                        if let Some(idx) = keys.iter().position(|k| k == candidate) {
                            self.selected_option_idx = idx;
                        }
                    }
                }
                Vec::new()
            }
            _ if shortcuts.nav_page_down.iter().any(|b| matches_key_combo(code, modifiers, b)) && (modifiers.contains(KeyModifiers::CONTROL) || code == KeyCode::PageDown) => {
                let h = self.last_inner_height;
                self.move_cursor_vertical(h as isize, h);
                Vec::new()
            }
            _ if shortcuts.nav_page_up.iter().any(|b| matches_key_combo(code, modifiers, b)) && (modifiers.contains(KeyModifiers::CONTROL) || code == KeyCode::PageUp) => {
                let h = self.last_inner_height;
                self.move_cursor_vertical(-(h as isize), h);
                Vec::new()
            }
            KeyCode::Up => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx > 0 {
                        self.at_symbol_selected_idx -= 1;
                        if self.at_symbol_selected_idx < self.at_symbol_scroll {
                            self.at_symbol_scroll = self.at_symbol_selected_idx;
                        }
                    }
                } else {
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(-1, h);
                }
                Vec::new()
            }
            KeyCode::Down => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx + 1 < self.at_symbol_results.len() {
                        self.at_symbol_selected_idx += 1;
                        if self.at_symbol_selected_idx >= self.at_symbol_scroll + 10 {
                            self.at_symbol_scroll = self.at_symbol_selected_idx - 9;
                        }
                    }
                } else {
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(1, h);
                }
                Vec::new()
            }
            KeyCode::Right => {
                self.move_cursor_horizontal(1);
                Vec::new()
            }
            KeyCode::Left => {
                self.move_cursor_horizontal(-1);
                Vec::new()
            }
            KeyCode::Char(character) if is_plain_text_input(modifiers) && !character.is_control() => {
                if self.at_symbol_open {
                    if character == ' ' {
                        self.at_symbol_open = false;
                        let mut commands = Vec::new();
                        if !self.at_symbol_query.is_empty() {
                            let top_entry = self.at_symbol_results.first().cloned();
                            if let Some(entry) = top_entry {
                                if !entry.is_dir && entry.display_name != "All open files" && entry.path.is_some() {
                                    if let Some(path) = &entry.path {
                                        let path_str = self.display_path(path);
                                        commands.extend(self.attach_file(&path_str));
                                        self.draft.push_str(&entry.display_name);
                                    }
                                } else {
                                    self.draft.push('@');
                                    self.draft.push_str(&self.at_symbol_query);
                                }
                            } else {
                                self.draft.push('@');
                                self.draft.push_str(&self.at_symbol_query);
                            }
                        } else {
                            self.draft.push('@');
                        }
                        self.draft.push(character);
                        self.at_symbol_query.clear();
                        return commands;
                    } else {
                        self.at_symbol_query.push(character);
                        self.update_at_symbol_results();
                    }
                } else {
                    self.draft.push(character);
                }
                self.cursor_line = usize::MAX;
                self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count() + if self.at_symbol_open { self.at_symbol_query.chars().count() + 1 } else { 0 };
                self.scroll = usize::MAX;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    };
}
