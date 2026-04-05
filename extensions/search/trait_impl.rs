impl SidebarExtension for SearchSidebar {
    fn id(&self) -> &'static str {
        SEARCH_SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        "search"
    }

    fn command_label(&self) -> String {
        if self.state.query.trim().is_empty() {
            "search".to_string()
        } else {
            format!("search {}", self.state.query.trim())
        }
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        build_search_lines_with_focus(&self.state, Some(self.focus))
    }

    fn scroll(&self) -> usize {
        self.state.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        self.drain_background_events();
        let inner_height = inner.height as usize;
        let _scrolloff = 2;
        if self.state.results.is_empty() {
            self.state.scroll = 0;
            return;
        }

        let target_line = self.state.selected + SEARCH_HEADER_LINES;
        let scrolloff = 1;
        if target_line < self.state.scroll + scrolloff {
            self.state.scroll = target_line.saturating_sub(scrolloff);
        } else if inner_height > 0
            && target_line >= self.state.scroll + inner_height.saturating_sub(scrolloff)
        {
            self.state.scroll =
                target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
        }
    }

    fn cursor_position(&self, inner: Rect) -> Option<ratatui::prelude::Position> {
        
        let (column, row) = match self.focus {
            0 => (0, 0), 
            1 => (0, 1), 
            2 => (0, 2), 
            3 => (
                SEARCH_PROMPT_PREFIX.chars().count() + self.state.query.chars().count(),
                3,
            ), 
            4 => (0, 4), 
            5 => ("replace: ".chars().count() + self.state.replacement.chars().count(), 5),
            _ => (0, 0),
        };
        cursor_position_in_area(inner, column, row, self.state.scroll)
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec![format!("Search: type to search, {}/{} move, {} opens selected result", _config.shortcuts.nav_down, _config.shortcuts.nav_up, _config.shortcuts.nav_open)]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        self.drain_background_events();
        match code {
            KeyCode::Esc => {
                if self.state.query.trim().is_empty() && self.state.replacement.is_empty() {
                    vec![SidebarCommand::ActivateView(EXPLORER_SIDEBAR_EXTENSION_ID.to_string())]
                } else if !self.state.replacement.is_empty() {
                    self.state.replacement.clear();
                    Vec::new()
                } else {
                    self.state.query.clear();
                    self.state.clear_results();
                    vec![SidebarCommand::ClearStatus]
                }
            }
            
            KeyCode::Up => {
                
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    Vec::new()
                } else if self.state.selected == 0 {
                    self.focus = SEARCH_HEADER_LINES - 1;
                    Vec::new()
                } else {
                    self.move_selection(-1);
                    Vec::new()
                }
            }
            KeyCode::Down => {
                if self.focus < SEARCH_HEADER_LINES {
                    
                    if self.focus + 1 < SEARCH_HEADER_LINES {
                        self.focus += 1;
                        Vec::new()
                    } else {
                        
                        self.focus = SEARCH_HEADER_LINES;
                        Vec::new()
                    }
                } else {
                    self.move_selection(1);
                    Vec::new()
                }
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    Vec::new()
                } else if self.state.selected == 0 {
                    self.focus = SEARCH_HEADER_LINES - 1;
                    Vec::new()
                } else {
                    self.move_selection(-1);
                    Vec::new()
                }
            }
            KeyCode::Char('j') if modifiers.is_empty() => {
                
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus + 1 < SEARCH_HEADER_LINES {
                        self.focus += 1;
                        Vec::new()
                    } else {
                        
                        self.focus = SEARCH_HEADER_LINES;
                        Vec::new()
                    }
                } else {
                    self.move_selection(1);
                    Vec::new()
                }
            }
            
            KeyCode::Backspace => {
                
                if self.focus == 5 {
                    self.state.replacement.pop();
                    Vec::new()
                } else {
                    self.state.query.pop();
                    self.refresh_results()
                }
            }
            KeyCode::Tab => {
                
                self.focus = (self.focus + 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::BackTab => {
                
                self.focus = (self.focus + SEARCH_HEADER_LINES - 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                if self.focus == 5 {
                    
                    self.state.replacement.push(value);
                    Vec::new()
                } else {
                    
                    self.state.query.push(value);
                    self.refresh_results()
                }
            }
            KeyCode::Enter => {
                
                match self.focus {
                    0 => {
                        self.state.whole_word = !self.state.whole_word;
                        self.refresh_results()
                    }
                    1 => {
                        self.state.case_sensitive = !self.state.case_sensitive;
                        self.refresh_results()
                    }
                    2 => {
                        self.state.preserve_case = !self.state.preserve_case;
                        Vec::new()
                    }
                    3 => self.open_selected_result(), 
                    4 => self.replace_selected(false), 
                    5 => Vec::new(),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        self.drain_background_events();
        if !contains_point(inner, column, row) {
            return Vec::new();
        }

        let visual_line = row.saturating_sub(inner.y) as usize + self.state.scroll;

        
        if visual_line == 0 {
            self.focus = 0;
            self.state.whole_word = !self.state.whole_word;
            return self.refresh_results();
        }

        
        if visual_line == 1 {
            self.focus = 1;
            self.state.case_sensitive = !self.state.case_sensitive;
            return self.refresh_results();
        }

        
        if visual_line == 2 {
            self.focus = 2;
            self.state.preserve_case = !self.state.preserve_case;
            return Vec::new();
        }

        
        if visual_line == 3 {
            self.focus = 3;
            return Vec::new();
        }

        
        if visual_line == 4 {
            self.focus = 4;
            
            let local_col = column.saturating_sub(inner.x) as usize;
            let token1_len = "[Replace]".chars().count();
            if local_col < token1_len {
                return self.replace_selected(false);
            } else {
                return self.replace_selected(true);
            }
        }

        
        if visual_line == 5 {
            self.focus = 5;
            return Vec::new();
        }

        
        let Some(selection) = search_selection_at_position(
            inner,
            self.state.scroll,
            self.state.results.len(),
            column,
            row,
        ) else {
            return Vec::new();
        };
        self.state.selected = selection;
        self.open_selected_result()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.drain_background_events();
        let mut commands = vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError];
        commands.extend(self.take_pending_commands());
        commands
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedSearchState {
            query: self.state.query.clone(),
            replacement: self.state.replacement.clone(),
            whole_word: self.state.whole_word,
            case_sensitive: self.state.case_sensitive,
            preserve_case: self.state.preserve_case,
        }).ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        self.cwd = cwd.to_path_buf();
        self.state = SearchState::default();
        self.refresh_in_progress = false;
        self.active_request_id = 0;
        self.pending_commands.clear();
        let Some(value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedSearchState>(value.clone()) else {
            return;
        };
        self.state.query = persisted.query;
        self.state.replacement = persisted.replacement;
        self.state.whole_word = persisted.whole_word;
        self.state.case_sensitive = persisted.case_sensitive;
        self.state.preserve_case = persisted.preserve_case;
        if !self.state.query.trim().is_empty() {
            let refresh_commands = self.schedule_refresh();
            self.pending_commands.extend(refresh_commands);
        }
    }

    fn poll_background_commands(&mut self) -> Vec<SidebarCommand> {
        self.drain_background_events();
        self.take_pending_commands()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

