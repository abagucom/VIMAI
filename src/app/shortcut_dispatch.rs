macro_rules! app_shortcut_dispatch {
    () => {
    fn build_persisted_state(&self) -> PersistedState {
        let mut pane_commands = BTreeMap::new();
        for (id, session) in &self.panes {
            pane_commands.insert(*id, session.last_command.clone());
        }
        self.state.to_persisted(
            self.layout.clone(),
            pane_commands,
            self.sidebar.persisted_active_view(),
            self.sidebar.persisted_extension_state(),
        )
    }

    fn handle_global_shortcut_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Option<bool> {
        let key = KeyComboEvent { code, modifiers };

        if !self.pending_shortcut.is_empty() {
            let mut candidate = self.pending_shortcut.clone();
            candidate.push(key);
            if let Some(should_quit) = self.execute_global_shortcut(&candidate) {
                self.pending_shortcut.clear();
                return Some(should_quit);
            }
            if self.global_shortcut_has_prefix(&candidate) {
                self.pending_shortcut = candidate;
                return Some(false);
            }
            self.pending_shortcut.clear();
        }

        let sequence = [key];
        if let Some(should_quit) = self.execute_global_shortcut(&sequence) {
            return Some(should_quit);
        }
        if self.global_shortcut_has_prefix(&sequence) {
            self.pending_shortcut = vec![key];
            return Some(false);
        }
        None
    }

    fn execute_global_shortcut(&mut self, sequence: &[KeyComboEvent]) -> Option<bool> {
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.file_search_popup) {
            self.file_search_popup.show();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.help) {
            self.show_shortcuts_help = !self.show_shortcuts_help;
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.split_vertical) {
            self.split_focused(SplitDirection::Vertical);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.split_horizontal) {
            self.split_focused(SplitDirection::Horizontal);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.new_tab) {
            self.add_tab_focused();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.focus_next) {
            self.cycle_focus();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.focus_previous) {
            self.cycle_focus_previous();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.close_pane) {
            self.close_focused_pane();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.reset_layout) {
            if let Err(error) = self.reset_layout() {
                self.status_message = error.to_string();
            }
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_width_increase) {
            self.resize_focused_pane_width(PANE_WIDTH_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_width_decrease) {
            self.resize_focused_pane_width(-PANE_WIDTH_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_height_increase) {
            self.resize_focused_pane_height(PANE_HEIGHT_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_height_decrease) {
            self.resize_focused_pane_height(-PANE_HEIGHT_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.quit) {
            return Some(true);
        }
        None
    }

    fn global_shortcut_has_prefix(&self, sequence: &[KeyComboEvent]) -> bool {
        let bindings = [
            &self.config.shortcuts.help,
            &self.config.shortcuts.split_vertical,
            &self.config.shortcuts.split_horizontal,
            &self.config.shortcuts.new_tab,
            &self.config.shortcuts.focus_next,
            &self.config.shortcuts.focus_previous,
            &self.config.shortcuts.close_pane,
            &self.config.shortcuts.reset_layout,
            &self.config.shortcuts.resize_width_increase,
            &self.config.shortcuts.resize_width_decrease,
            &self.config.shortcuts.resize_height_increase,
            &self.config.shortcuts.resize_height_decrease,
            &self.config.shortcuts.quit,
        ];

        bindings
            .into_iter()
            .any(|binding| shortcut_bindings_have_prefix(sequence, binding))
    }

    fn get_shortcuts_help_lines(&self) -> Vec<String> {
        let shortcuts = &self.config.shortcuts;
        let mut lines = vec![
            format!("{} : split vertically", &shortcuts.split_vertical),
            format!("{} : split horizontally", &shortcuts.split_horizontal),
            format!("{} : focus next pane", &shortcuts.focus_next),
            format!("{} : focus previous pane", &shortcuts.focus_previous),
            format!("{} : close focused pane", &shortcuts.close_pane),
            format!("{} : reset layout", &shortcuts.reset_layout),
            format!(
                "{} : increase focused pane width",
                &shortcuts.resize_width_increase
            ),
            format!(
                "{} : decrease focused pane width",
                &shortcuts.resize_width_decrease
            ),
            format!(
                "{} : increase focused pane height",
                &shortcuts.resize_height_increase
            ),
            format!(
                "{} : decrease focused pane height",
                &shortcuts.resize_height_decrease
            ),
            format!("{} : toggle this help", &shortcuts.help),
            format!("{} : quit app", &shortcuts.quit),
        ];
        lines.extend(self.sidebar.help_lines(&self.config));
        lines.push("Mouse: drag split to resize, click to focus".to_string());
        lines.push("Mouse: native terminal selection/context menu".to_string());
        lines.push("Reference: docs/neovim-shortcuts-reference.md".to_string());
        lines
    }

    fn execute_shortcuts_help_action(&mut self, index: usize) -> Option<bool> {
        self.show_shortcuts_help = false;
        match index {
            0 => { self.split_focused(SplitDirection::Vertical); Some(false) }
            1 => { self.split_focused(SplitDirection::Horizontal); Some(false) }
            2 => { self.cycle_focus(); Some(false) }
            3 => { self.cycle_focus_previous(); Some(false) }
            4 => { self.close_focused_pane(); Some(false) }
            5 => { 
                if let Err(error) = self.reset_layout() {
                    self.status_message = error.to_string();
                }
                Some(false) 
            }
            6 => { self.resize_focused_pane_width(PANE_WIDTH_RESIZE_STEP); Some(false) }
            7 => { self.resize_focused_pane_width(-PANE_WIDTH_RESIZE_STEP); Some(false) }
            8 => { self.resize_focused_pane_height(PANE_HEIGHT_RESIZE_STEP); Some(false) }
            9 => { self.resize_focused_pane_height(-PANE_HEIGHT_RESIZE_STEP); Some(false) }
            10 => { self.show_shortcuts_help = !self.show_shortcuts_help; Some(false) }
            11 => { Some(true) }
            _ => { Some(false) }
        }
    }
    };
}
