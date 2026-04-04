macro_rules! app_input_dispatch {
    () => {
    fn handle_normal_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if self.file_search_popup.visible {
            if let Some(path) = self.file_search_popup.handle_input(code, modifiers) {
                self.open_file_from_popup(&path);
            }
            return false;
        }
        if let Some(should_quit) = self.handle_global_shortcut_key(code, modifiers) {
            return should_quit;
        }

        if self.is_nav_panel_mode(self.state.focused) {
            let effects = self
                .sidebar
                .handle_nav_key(code, modifiers, &self.config.shortcuts);

            let produced_open_file = effects
                .iter()
                .any(|e| matches!(e, crate::extensions::SidebarEffect::OpenFile { .. }));
            let triggered_nav_open =
                matches!(code, KeyCode::Enter | KeyCode::Right) && modifiers.is_empty();
            if produced_open_file || (triggered_nav_open && !effects.is_empty()) {
                self.state.focused = SIDEBAR_PANE_ID;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
            }
            self.apply_sidebar_effects(effects);
            return false;
        }

        if self.state.focused == SIDEBAR_PANE_ID {
            let effects = self
                .sidebar
                .handle_active_key(code, modifiers, &self.config);
            self.apply_sidebar_effects(effects);
            return false;
        }

        if self.state.focused == OUTPUT_PANE_ID {
            let commands = self
                .output_sidebar
                .handle_key(code, modifiers, &self.config);
            self.handle_output_sidebar_commands(commands);
            return false;
        }

        if self.forward_key_to_focused_pane(code, modifiers) {
            return false;
        }

        false
    }

    fn forward_key_to_focused_pane(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        let Some(bytes) = key_to_pty_bytes(code, modifiers) else {
            return false;
        };

        let mut should_clear = false;
        let mut handled_in_log_mode = false;

        if let Some(session) = self.panes.get_mut(&self.state.focused) {
            if session.last_command.starts_with("buffer-log:") {
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_up,
                ) {
                    let height = 20;
                    session.cursor_y = session.cursor_y.saturating_add(1);
                    if session.cursor_y >= session.scroll + height - 2 {
                        session.scroll = session.scroll.saturating_add(1);
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_down,
                ) {
                    if session.cursor_y > 0 {
                        session.cursor_y -= 1;
                        if session.cursor_y < session.scroll {
                            session.scroll = session.cursor_y;
                        }
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_page_up,
                ) {
                    session.scroll = session.scroll.saturating_add(20);
                    session.cursor_y = session.cursor_y.saturating_add(20);
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_page_down,
                ) {
                    if session.scroll > 20 {
                        session.scroll = session.scroll.saturating_sub(20);
                    } else {
                        session.scroll = 0;
                    }
                    session.cursor_y = session.cursor_y.saturating_sub(20);
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_right,
                ) {
                    let total_lines = session.lines.len();
                    let current_line_idx = total_lines.saturating_sub(1 + session.cursor_y);
                    let line_len = session
                        .lines
                        .get(current_line_idx)
                        .map(|l| l.len())
                        .unwrap_or(0);

                    if session.cursor_x >= line_len {
                        if session.cursor_y > 0 {
                            session.cursor_y -= 1;
                            if session.scroll > 0 {
                                session.scroll -= 1;
                            }
                            session.cursor_x = 0;
                            session.horizontal_scroll = 0;
                        }
                    } else {
                        session.cursor_x += 1;
                        if session.cursor_x >= 20 {
                            session.horizontal_scroll = session.horizontal_scroll.saturating_add(1);
                        }
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_left,
                ) {
                    if session.cursor_x > 0 {
                        session.cursor_x -= 1;
                        if session.cursor_x < session.horizontal_scroll {
                            session.horizontal_scroll = session.cursor_x;
                        }
                    } else {
                        let total_lines = session.lines.len();
                        if session.cursor_y + 1 < total_lines {
                            session.cursor_y += 1;
                            session.scroll += 1;
                            let prev_line_idx = total_lines.saturating_sub(1 + session.cursor_y);
                            session.cursor_x = session
                                .lines
                                .get(prev_line_idx)
                                .map(|l| l.len())
                                .unwrap_or(0);
                        }
                    }
                    return true;
                }

                match code {
                    KeyCode::Char('l') if modifiers.contains(KeyModifiers::CONTROL) => {
                        should_clear = true;
                        handled_in_log_mode = true;
                    }
                    KeyCode::Char(c) => {
                        session.input_buffer.push(c);

                        let buffer_str = session.input_buffer.as_str();
                        let mut matched = false;

                        let is_match = |bindings: &crate::config::ShortcutBindings| {
                            bindings.iter().any(|b| b.replace(" ", "") == buffer_str)
                        };
                        let is_potential_prefix = |bindings: &crate::config::ShortcutBindings| {
                            bindings.iter().any(|b| {
                                let norm = b.replace(" ", "");
                                norm.starts_with(buffer_str) && norm.len() > buffer_str.len()
                            })
                        };

                        if is_match(&self.config.shortcuts.log_clear) {
                            should_clear = true;
                            matched = true;
                        } else if is_match(&self.config.shortcuts.log_top) {
                            session.scroll = 1000000;
                            matched = true;
                        } else if is_match(&self.config.shortcuts.log_bottom) {
                            session.scroll = 0;
                            matched = true;
                        }

                        if matched {
                            let has_longer = is_potential_prefix(&self.config.shortcuts.log_clear)
                                || is_potential_prefix(&self.config.shortcuts.log_top)
                                || is_potential_prefix(&self.config.shortcuts.log_bottom);

                            if !has_longer {
                                session.input_buffer.clear();
                            }
                        } else if session.input_buffer.len() > 10 {
                            session.input_buffer.clear();
                        }
                        handled_in_log_mode = true;
                    }
                    _ => {}
                }

                if handled_in_log_mode {
                    if !should_clear {
                        return true;
                    }
                } else {
                    return true;
                }
            }
        }

        if should_clear {
            self.clear_pane_logs(self.state.focused);
            return true;
        }

        let Some(session) = self.panes.get_mut(&self.state.focused) else {
            return false;
        };

        if self.state.focused == 6 {
            return true;
        }

        match code {
            KeyCode::Char(c) if is_plain_text_input(modifiers) => {
                session.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                session.input_buffer.pop();
            }
            KeyCode::Enter => {
                let trimmed = session.input_buffer.trim();
                if !trimmed.is_empty() {
                    session.last_command = trimmed.to_string();
                }
                session.input_buffer.clear();
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::Esc => {
                session.input_buffer.clear();
            }
            _ => {}
        };

        if session.writer.write_all(&bytes).is_err() {
            self.status_message = format!(
                "Write error: {}",
                io::Error::from(io::ErrorKind::BrokenPipe)
            );
            return false;
        }
        if session.writer.flush().is_err() {
            self.status_message = format!(
                "Flush error: {}",
                io::Error::from(io::ErrorKind::BrokenPipe)
            );
            return false;
        }
        true
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> bool {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.focus_pane_at_position(mouse.column, mouse.row);

                if let Some(rect) = self.pane_rect(self.state.focused) {
                    if mouse.row == rect.y {
                        if let Some(session) = self.panes.get(&self.state.focused) {
                            if session.last_command.starts_with("buffer-log:") {
                                let clear_hint = self
                                    .config
                                    .shortcuts
                                    .log_clear
                                    .0
                                    .first()
                                    .map(|s| s.replace(" ", ""))
                                    .unwrap_or_else(|| "ggdG".to_string());
                                let hint_width = clear_hint.len() as u16 + 3;
                                let button_width = 8 + hint_width;
                                if mouse.column >= rect.x + 2
                                    && mouse.column <= rect.x + 2 + button_width
                                {
                                    self.clear_pane_logs(self.state.focused);
                                    return false;
                                }
                            }
                        }
                    }
                }

                self.drag_split_index = self.find_split_boundary_index(mouse.column, mouse.row);
                if self.drag_split_index.is_none() {
                    if self.is_nav_panel_mode(self.state.focused) {
                        if let Some(inner) = self.pane_inner_area(NAV_PANE_ID) {
                            let effects =
                                self.sidebar
                                    .handle_nav_click(inner, mouse.column, mouse.row);
                            if !effects.is_empty() {
                                self.state.focused = SIDEBAR_PANE_ID;
                                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                            }
                            self.apply_sidebar_effects(effects);
                        }
                    } else if self.state.focused == SIDEBAR_PANE_ID {
                        if let Some(inner) = self.pane_inner_area(SIDEBAR_PANE_ID) {
                            let effects =
                                self.sidebar
                                    .handle_active_click(inner, mouse.column, mouse.row);
                            self.apply_sidebar_effects(effects);
                        }
                    } else if self.state.focused == OUTPUT_PANE_ID {
                        if let Some(inner) = self.pane_inner_area(OUTPUT_PANE_ID) {
                            let commands =
                                self.output_sidebar
                                    .handle_click(inner, mouse.column, mouse.row);
                            self.handle_output_sidebar_commands(commands);
                        }
                    }
                }
                false
            }
            MouseEventKind::Down(MouseButton::Right) => false,
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(split_index) = self.drag_split_index {
                    self.resize_split_at(split_index, mouse.column, mouse.row);
                }
                false
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag_split_index = None;
                false
            }
            _ => false,
        }
    }

    };
}
