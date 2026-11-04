use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::matches_any_binding;
use crate::layout::SplitDirection;
use crate::plugins::command_palette::CommandPalettePlugin;
use crate::plugins::SidebarPlugin;
use super::super::types::VimaiApp;

impl VimaiApp {
    pub(crate) fn handle_global_shortcut(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if matches_any_binding(code, modifiers, &self.config.shortcuts.quit) {
            self.should_quit = true;
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.help) {
            self.help_visible = !self.help_visible;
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

        if matches_any_binding(code, modifiers, &self.config.shortcuts.focus_next) {
            self.focus_next_pane();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.focus_previous) {
            self.focus_previous_pane();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.command_palette) {
            self.sidebar_host.activate_view("command_palette");
            self.focused = "sidebar".to_string();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.file_search_popup) {
            self.sidebar_host.activate_view("file_search");
            self.focused = "sidebar".to_string();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.search) {
            self.sidebar_host.activate_view("search");
            self.focused = "sidebar".to_string();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.explorer) {
            self.sidebar_host.activate_view("explorer");
            self.focused = "sidebar".to_string();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.aicoder) {
            self.sidebar_host.activate_view("aicoder");
            self.focused = "sidebar".to_string();
            return true;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.open_file) {
            self.show_open_folder_popup();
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

        if matches_any_binding(code, modifiers, &self.config.shortcuts.rename) {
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

