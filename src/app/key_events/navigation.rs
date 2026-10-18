use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::key_to_pty_bytes;
use crate::layout::collect_leaf_ids;
use super::super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub(crate) fn handle_focused_target_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if self.focused == "sidebarNav" {
            if modifiers.is_empty() {
                match code {
                    KeyCode::Right => {
                        self.focused = "sidebar".to_string();
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let prev_idx = if idx == 0 { ids.len() - 1 } else { idx - 1 };
                        self.sidebar_host.activate_view(&ids[prev_idx]);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let next_idx = (idx + 1) % ids.len();
                        self.sidebar_host.activate_view(&ids[next_idx]);
                    }
                    _ => {}
                }
            }
        } else if self.focused == "sidebar" {
            if modifiers.is_empty() {
                match code {
                    KeyCode::Left => {
                        self.focused = "sidebarNav".to_string();
                        return;
                    }
                    KeyCode::Right => {
                        self.focused = PRIMARY_PANE_ID.to_string();
                        return;
                    }
                    _ => {}
                }
            }

            if let Some(plugin) = self.sidebar_host.get_active_view_mut() {
                let cmds = plugin.handle_key(code, modifiers, &self.config);
                for cmd in cmds {
                    self.apply_sidebar_command(cmd);
                }
            }
        } else if let Ok(pane_id) = self.focused.parse::<u32>() {
            // Directional navigation out of editor:
            if pane_id == PRIMARY_PANE_ID && modifiers.is_empty() && code == KeyCode::Left {
                if let Some(session) = self.panes.get(&pane_id) {
                    if session.cursor_x == 0 {
                        self.focused = "sidebar".to_string();
                        return;
                    }
                }
            }

            // Right arrow on editor moves to terminal if not editing a file:
            if pane_id == PRIMARY_PANE_ID
                && modifiers.is_empty()
                && code == KeyCode::Right
                && !self.is_editing_file()
            {
                if self.panes.contains_key(&SECONDARY_PANE_ID) {
                    self.focused = SECONDARY_PANE_ID.to_string();
                    return;
                } else {
                    let mut leaf_ids = Vec::new();
                    collect_leaf_ids(&self.layout, &mut leaf_ids);
                    if let Some(&other) = leaf_ids.iter().find(|&&id| id != PRIMARY_PANE_ID) {
                        self.focused = other.to_string();
                        return;
                    }
                }
            }

            // Left arrow on terminal moves to editor if not editing a file (and vice versa):
            if pane_id == SECONDARY_PANE_ID
                && modifiers.is_empty()
                && code == KeyCode::Left
                && !self.is_terminal_editing_file()
            {
                if self.panes.contains_key(&PRIMARY_PANE_ID) {
                    self.focused = PRIMARY_PANE_ID.to_string();
                    return;
                } else {
                    let mut leaf_ids = Vec::new();
                    collect_leaf_ids(&self.layout, &mut leaf_ids);
                    if let Some(&other) = leaf_ids.first() {
                        self.focused = other.to_string();
                        return;
                    }
                }
            }

            if let Some(session) = self.panes.get_mut(&pane_id) {
                if let Some(bytes) = key_to_pty_bytes(code, modifiers) {
                    let _ = session.write_bytes(&bytes);
                }
            }
        }
    }
}
