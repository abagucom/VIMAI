use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::matches_any_binding;
use crate::layout::SplitDirection;
use crate::plugins::command_palette::CommandPalettePlugin;
use crate::plugins::SidebarPlugin;
use super::super::types::{PRIMARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub(crate) fn handle_global_shortcut(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        let current_combo = crate::input::KeyCombo { code, modifiers };

        // Handle pending chord if one was waiting
        if let Some(prev) = self.pending_chord.take() {
            self.status_message = None;
            if code == KeyCode::Esc {
                return true;
            }
            let history = [prev];
            if crate::input::matches_any_chord(&history, current_combo, &self.config.shortcuts.open_folder) {
                self.show_open_folder_popup();
                return true;
            }
        }

        // Check if current key starts a chord (e.g. Ctrl+K in Ctrl+K Ctrl+O)
        if crate::input::is_any_chord_prefix(&[], current_combo, &self.config.shortcuts.open_folder) {
            self.pending_chord = Some(current_combo);
            self.status_message = Some("(Ctrl+K) was pressed. Waiting for second key of chord...".to_string());
            return true;
        }

        // Direct match for open_folder (if configured as single key without chord)
        if crate::input::matches_any_chord(&[], current_combo, &self.config.shortcuts.open_folder) {
            self.show_open_folder_popup();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.quit) {
            self.should_quit = true;
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.help) {
            self.help_visible = !self.help_visible;
            self.help_scroll_offset = 0;
            if self.help_visible {
                self.announce_polite("Opened Shortcuts Help. Use Up/Down to scroll, Esc or Alt+m to close.");
            } else {
                self.announce_polite("Closed Shortcuts Help.");
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.accessibility_help) {
            self.toggle_accessibility_help();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.toggle_accessibility) {
            self.toggle_accessibility_mode();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.toggle_high_contrast) {
            self.toggle_high_contrast();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.toggle_screen_reader) {
            self.toggle_screen_reader();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.toggle_reduced_motion) {
            self.toggle_reduced_motion();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.skip_to_main) {
            self.skip_to_main_content();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.toggle_pane_expand) {
            self.toggle_pane_expand();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.save_workspace) {
            let _ = self.save_workspace_state();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.split_vertical) {
            self.split_active_pane(SplitDirection::Vertical);
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.split_horizontal) {
            self.split_active_pane(SplitDirection::Horizontal);
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.new_tab) {
            self.add_new_tab();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.next_tab) {
            self.cycle_focused_tab(true);
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.previous_tab) {
            self.cycle_focused_tab(false);
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.close_pane) {
            self.close_focused_pane();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.reset_layout) {
            self.reset_layout();
            return true;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_width_increase,
        ) {
            self.resize_pane_width(0.01);
            return true;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_width_decrease,
        ) {
            self.resize_pane_width(-0.01);
            return true;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_height_increase,
        ) {
            self.resize_pane_height(0.01);
            return true;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_height_decrease,
        ) {
            self.resize_pane_height(-0.01);
            return true;
        }

        // Tab navigates panes globally, except while inline-editing a Flow card where Tab cycles files.
        let flow_edit_tab = self.flow_canvas_active
            && self.focused.parse::<u32>() == Ok(PRIMARY_PANE_ID)
            && code == KeyCode::Tab
            && modifiers.is_empty()
            && self.active_flow_canvas().is_editing();

        if !flow_edit_tab && matches_any_binding(code, modifiers, &self.config.shortcuts.focus_next) {
            self.focus_next_pane();
            return true;
        }

        if !flow_edit_tab && matches_any_binding(code, modifiers, &self.config.shortcuts.focus_previous) {
            self.focus_previous_pane();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.command_palette) {
            let cmds = self.sidebar_host.activate_view("command_palette");
            self.focused = "sidebar".to_string();
            for c in cmds {
                self.apply_sidebar_command(c);
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.file_search_popup) {
            let cmds = self.sidebar_host.activate_view("file_search");
            self.focused = "sidebar".to_string();
            for c in cmds {
                self.apply_sidebar_command(c);
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.search) {
            let cmds = self.sidebar_host.activate_view("search");
            self.focused = "sidebar".to_string();
            for c in cmds {
                self.apply_sidebar_command(c);
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.explorer) {
            let cmds = self.sidebar_host.activate_view("explorer");
            self.focused = "sidebar".to_string();
            for c in cmds {
                self.apply_sidebar_command(c);
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.aicoder) {
            let cmds = self.sidebar_host.activate_view("aicoder");
            self.focused = "sidebar".to_string();
            for c in cmds {
                self.apply_sidebar_command(c);
            }
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.open_file) {
            self.show_open_file_popup();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.new_file) {
            self.new_file_in_editor();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.save_file) {
            self.save_file_in_editor();
            return true;
        }

        // Let F2 rename flow cards/flows instead of opening the file rename popup in Flow mode.
        let flow_rename_override = self.flow_canvas_active
            && (self.focused.parse::<u32>() == Ok(PRIMARY_PANE_ID)
                || (self.focused == "sidebar"
                    && self.sidebar_host.get_active_view_id() == "aicoder"));

        if !flow_rename_override && matches_any_binding(code, modifiers, &self.config.shortcuts.rename) {
            let target = if self.focused == "sidebar" {
                self.sidebar_host
                    .get_active_view()
                    .and_then(|p| p.get_selected_path())
            } else {
                None
            };
            self.show_rename_popup(target, None);
            return true;
        }

        // Numeric palette shortcuts (alt+1 .. alt+9 or alt+shift+1 .. alt+shift+9)
        if modifiers == KeyModifiers::ALT || (modifiers.contains(KeyModifiers::ALT) && modifiers.contains(KeyModifiers::SHIFT)) {
            if let KeyCode::Char(c) = code {
                if ('1'..='9').contains(&c) {
                    let idx = (c as usize) - ('1' as usize);
                    let mut cmd_plugin = CommandPalettePlugin::new(&self.cwd, &self.config);
                    let cmds = cmd_plugin.execute_by_index(idx, &self.config);
                    for cmd in cmds {
                        self.apply_sidebar_command(cmd);
                    }
                    return true;
                }
            }
        }

        false
    }
}

