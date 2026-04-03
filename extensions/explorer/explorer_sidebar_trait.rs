impl SidebarExtension for ExplorerSidebar {
    fn id(&self) -> &'static str {
        EXPLORER_SIDEBAR_EXTENSION_ID
    }
    fn label(&self) -> &'static str {
        "explorer"
    }
    fn command_label(&self) -> String {
        "explorer".to_string()
    }
    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>> {
        let prompt_lines = build_explorer_top_prompt_lines(
            self.confirmation,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            self.new_prefix_pending,
            self.create_mode,
            &self.create_name,
            inner_width,
        );
        let mut lines = build_explorer_render_lines_from_entries(
            &self.build_entries(),
            MAX_EXPLORER_ITEMS,
            self.selected,
            &self.expanded,
            &self.git_statuses,
            self.ai_commit_in_progress,
            &self.background_action_label,
            self.spinner_frame,
            &self.ai_commit_logs,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            inner_width,
        )
        .into_iter()
        .collect::<Vec<Line<'static>>>();
        if !prompt_lines.is_empty() {
            let insertion_index = explorer_visual_end_line_for_selection(
                &self.build_entries(),
                self.selected,
                &self.expanded,
                &self.git_statuses,
                &self.background_action_label,
                self.spinner_frame,
                self.current_action_scope_root().as_deref(),
                &self.roots,
                inner_width,
            )
            .saturating_add(1);
            lines = insert_explorer_prompt_lines_below_selected(lines, prompt_lines, insertion_index);
        }
        lines
    }
    fn scroll(&self) -> usize {
        self.scroll
    }
    fn update_viewport(&mut self, inner: Rect) {
        self.drain_refresh_events();
        self.drain_ai_commit_events();
        if self.ai_commit_in_progress {
            self.spinner_frame = self.spinner_frame.wrapping_add(1);
        }
        let inner_height = inner.height as usize;
        let entries = self.build_entries();
        let mut target_line = explorer_visual_start_line_for_selection(
            &entries,
            self.selected,
            &self.expanded,
            &self.git_statuses,
            &self.background_action_label,
            self.spinner_frame,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            inner.width,
        );
        let prompt_line_count = count_explorer_top_prompt_lines(
            self.confirmation,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            self.new_prefix_pending,
            self.create_mode,
            &self.create_name,
            inner.width,
        );
        if prompt_line_count > 0 {
            target_line = explorer_visual_end_line_for_selection(
                &entries,
                self.selected,
                &self.expanded,
                &self.git_statuses,
                &self.background_action_label,
                self.spinner_frame,
                self.current_action_scope_root().as_deref(),
                &self.roots,
                inner.width,
            )
            .saturating_add(prompt_line_count);
        }
        let scrolloff = 2;
        if target_line < self.scroll + scrolloff {
            self.scroll = target_line.saturating_sub(scrolloff);
        } else if inner_height > 0
            && target_line >= self.scroll + inner_height.saturating_sub(scrolloff)
        {
            self.scroll = target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
        }
    }
    fn cursor_position(&self, inner: Rect) -> Option<Position> {
        if self.confirmation.is_some() {
            return None;
        }
        let mode = self.create_mode?;
        let prompt = build_explorer_create_prompt(false, Some(mode), &self.create_name)?;
        let cursor_char_index = EXPLORER_CREATE_PROMPT_PREFIX.chars().count()
            + explorer_create_mode_label(mode).chars().count()
            + EXPLORER_CREATE_PROMPT_SEPARATOR.chars().count()
            + self.create_name.chars().count();
        let (column, prompt_row) = explorer_prompt_cursor_visual_position(&prompt, cursor_char_index, inner.width);
        let insertion_index = explorer_visual_end_line_for_selection(
            &self.build_entries(),
            self.selected,
            &self.expanded,
            &self.git_statuses,
            &self.background_action_label,
            self.spinner_frame,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            inner.width,
        )
        .saturating_add(1);
        cursor_position_in_area(inner, column, insertion_index + prompt_row, self.scroll)
    }
    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &self.config.shortcuts;
        vec![
            format!(
                "Explorer: {} up | {} down",
                &shortcuts.tree_up, &shortcuts.tree_down
            ),
            format!(
                "Explorer: {} parent/cancel | Enter base/open+focus | Right expand/open background",
                &shortcuts.tree_parent
            ),
            format!(
                "Explorer: {} opens selected item in background",
                &shortcuts.tree_open
            ),
            format!(
                "Explorer: {} then {} new directory, {} then {} new file",
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_dir,
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_file
            ),
            "Explorer: Enter on [Stage All & Commit] runs in background and writes Git/AI logs to W6/output"
                .to_string(),
            "Explorer: + (Git) under each tree toggles repo-scoped git actions like stage, undo, discard, and fetch+merge"
                .to_string(),
            "Explorer: undo/revert actions require Enter or y to confirm, n or Esc to cancel"
                .to_string(),
            "Explorer: Backspace deletes char during creation".to_string(),
        ]
    }
    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = self.config.shortcuts.clone();
        if self.confirmation.is_some() {
            return match code {
                KeyCode::Enter => self.confirm_pending_action(),
                KeyCode::Esc => self.cancel_confirmation(),
                KeyCode::Char(value) if is_plain_text_input(modifiers) => {
                    match value.to_ascii_lowercase() {
                        'y' => self.confirm_pending_action(),
                        'n' => self.cancel_confirmation(),
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
        }
        if self.create_mode.is_some() {
            return match code {
                KeyCode::Esc => self.cancel_create(),
                KeyCode::Enter => self.submit_create(),
                KeyCode::Backspace => {
                    self.create_name.pop();
                    Vec::new()
                }
                KeyCode::Char(value) if is_plain_text_input(modifiers) => {
                    if is_valid_new_entry_char(value) {
                        self.create_name.push(value);
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            };
        }
        if self.new_prefix_pending {
            if matches_key_combo(code, modifiers, "esc") {
                return self.cancel_create();
            }
            if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_dir) {
                return self.start_create(ExplorerCreateMode::Directory);
            }
            if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_file) {
                return self.start_create(ExplorerCreateMode::File);
            }
            return self.cancel_create();
        }
        let open_or_expand_commands = self.open_or_expand_selected_item(code, modifiers, &shortcuts);
        if !open_or_expand_commands.is_empty() {
            return open_or_expand_commands;
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_toggle) {
            let entries = self.build_entries();
            let selected = self.selected.min(entries.len().saturating_sub(1));
            if matches!(
                entries.get(selected).map(|entry| &entry.kind),
                Some(ExplorerEntryKind::GitActionsToggle { .. })
            ) {
                return self.open_selected_item();
            }
            return self.toggle_directory();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_dir_prefix) {
            self.new_prefix_pending = true;
            return vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError];
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_down) {
            self.move_selection(1);
            return self.preview_selected_item();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_up) {
            self.move_selection(-1);
            return self.preview_selected_item();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_parent) {
            return self.open_parent_directory();
        }
        Vec::new()
    }
    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        if self.confirmation.is_some() {
            return Vec::new();
        }
        let prompt_line_count = count_explorer_top_prompt_lines(
            self.confirmation,
            self.current_action_scope_root().as_deref(),
            &self.roots,
            self.new_prefix_pending,
            self.create_mode,
            &self.create_name,
            inner.width,
        );
        let Some(selection) = explorer_selection_at_position_with_commit_ui(
            inner,
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            self.ai_commit_in_progress,
            &self.ai_commit_logs,
            self.selected,
            &self.git_statuses,
            &self.background_action_label,
            prompt_line_count,
            self.spinner_frame,
            self.scroll,
            column,
            row,
            &self.config,
        ) else {
            return Vec::new();
        };
        self.selected = selection;
        self.update_action_root_index();
        self.open_selected_item()
    }
    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedExplorerState {
            roots: self.roots.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            root: self.roots.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            expanded: self
                .expanded
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
        })
        .ok()
    }
    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        self.roots = vec![cwd.to_path_buf()];
        self.selected = 0;
        self.scroll = 0;
        self.cached_entries.clear();
        self.refresh_in_progress = false;
        self.active_refresh_id = 0;
        self.expanded.clear();
        self.expanded_git_actions.clear();
        self.action_root_index = 0;
        self.confirmation = None;
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();
        let Some(state_value) = state else {
            if let Some(first) = self.roots.first().cloned() {
                self.expanded.insert(first);
            }
            self.refresh_git_statuses();
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedExplorerState>(state_value.clone())
        else {
            self.refresh_git_statuses();
            return;
        };
        if !persisted.roots.is_empty() {
            self.roots = persisted.roots.into_iter().map(PathBuf::from).collect();
        } else if !persisted.root.is_empty() {
            self.roots = vec![PathBuf::from(persisted.root)];
        }
        self.roots.retain(|p| p.is_dir());
        if self.roots.is_empty() {
            self.roots = vec![cwd.to_path_buf()];
        }
        self.expanded = persisted.expanded.into_iter().map(PathBuf::from).collect();
        if self.expanded.is_empty() {
            for root in &self.roots {
                self.expanded.insert(root.clone());
            }
        }
        self.retain_expanded_in_root();
        self.action_root_index = self.action_root_index.min(self.roots.len().saturating_sub(1));
        self.refresh_git_statuses();
    }
    fn on_open_files_changed(&mut self, files: Vec<PathBuf>) {
        self.open_files = files;
        self.refresh_git_statuses();
    }
    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        if !roots.is_empty() {
            self.roots = roots;
            self.retain_expanded_in_root();
            self.expanded_git_actions.clear();
            self.refresh_git_statuses();
        }
    }
    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.drain_refresh_events();
        self.refresh_git_statuses();
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }
    fn poll_background_commands(&mut self) -> Vec<SidebarCommand> {
        self.drain_refresh_events();
        Vec::new()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
