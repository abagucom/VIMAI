use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::key_to_pty_bytes;

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};

impl VimaiApp {
    pub(crate) fn handle_focused_target_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if self.focused == "sidebarNav" || self.focused == "0" {
            self.handle_sidebar_nav_key(code, modifiers);
            return;
        }
        if self.focused == "sidebar" || self.focused == "1" {
            let handled_cmds = if let Some(plugin) = self.sidebar_host.get_active_view_mut() {
                plugin.handle_key(code, modifiers, &self.config)
            } else {
                Vec::new()
            };
            for cmd in handled_cmds {
                self.apply_sidebar_command(cmd);
            }
            return;
        }
        if let Ok(pane_id) = self.focused.parse::<u32>() {
            if pane_id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let prev_selected = self.active_flow_canvas().selected_card_id.clone();
                let action = self.active_flow_canvas_mut().handle_key(code, modifiers);
                self.apply_flow_canvas_action(action, prev_selected, true);
                return;
            }
            if let Some(session) = self.panes.get_mut(&pane_id) {
                if let Some(bytes) = key_to_pty_bytes(code, modifiers) {
                    let _ = session.write_bytes(&bytes);
                }
            }
        }
    }

    fn handle_sidebar_nav_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if !modifiers.is_empty() {
            return;
        }
        let ids = self.sidebar_host.get_all_plugin_ids();
        let cur_id = self.sidebar_host.get_active_view_id().to_string();
        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);

        match code {
            KeyCode::Left | KeyCode::Right => {
                let target_idx = if code == KeyCode::Left {
                    if idx == 0 { ids.len() - 1 } else { idx - 1 }
                } else {
                    (idx + 1) % ids.len()
                };
                let cmds = self.sidebar_host.activate_view(&ids[target_idx]);
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
                if self.config.accessibility.screen_reader_mode || self.config.accessibility.enabled {
                    self.announce_polite(&format!(
                        "View {} of {}: {}",
                        target_idx + 1,
                        ids.len(),
                        ids[target_idx]
                    ));
                }
            }
            KeyCode::Down => {
                self.focused = "sidebar".to_string();
                if self.config.accessibility.screen_reader_mode
                    || self.config.accessibility.status_announcements
                {
                    let label = self.focused_pane_accessible_label();
                    self.announce_polite(&format!("Focused {}", label));
                }
            }
            _ => {}
        }
    }
}
