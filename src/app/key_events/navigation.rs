use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::key_to_pty_bytes;
use crate::layout::{collect_leaf_ids, compute_layout_rects};
use super::super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub(crate) fn handle_focused_target_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if self.focused == "sidebarNav" || self.focused == "0" {
            if modifiers.is_empty() {
                match code {
                    KeyCode::Left => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let prev_idx = if idx == 0 { ids.len() - 1 } else { idx - 1 };
                        let cmds = self.sidebar_host.activate_view(&ids[prev_idx]);
                        for c in cmds {
                            self.apply_sidebar_command(c);
                        }
                        if self.config.accessibility.screen_reader_mode
                            || self.config.accessibility.enabled
                        {
                            self.announce_polite(&format!(
                                "View {} of {}: {}",
                                prev_idx + 1,
                                ids.len(),
                                ids[prev_idx]
                            ));
                        }
                    }
                    KeyCode::Right => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let next_idx = (idx + 1) % ids.len();
                        let cmds = self.sidebar_host.activate_view(&ids[next_idx]);
                        for c in cmds {
                            self.apply_sidebar_command(c);
                        }
                        if self.config.accessibility.screen_reader_mode
                            || self.config.accessibility.enabled
                        {
                            self.announce_polite(&format!(
                                "View {} of {}: {}",
                                next_idx + 1,
                                ids.len(),
                                ids[next_idx]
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
        } else if self.focused == "sidebar" || self.focused == "1" {
            let handled_cmds = if let Some(plugin) = self.sidebar_host.get_active_view_mut() {
                plugin.handle_key(code, modifiers, &self.config)
            } else {
                Vec::new()
            };

            if !handled_cmds.is_empty() {
                for cmd in handled_cmds {
                    self.apply_sidebar_command(cmd);
                }
            }
        } else if let Ok(pane_id) = self.focused.parse::<u32>() {
            if pane_id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let prev_selected = self.active_flow_canvas().selected_card_id.clone();
                let action = self.active_flow_canvas_mut().handle_key(code, modifiers);
                match action {
                    crate::flow_canvas::CanvasAction::Close => {
                        self.close_flow_canvas();
                    }
                    crate::flow_canvas::CanvasAction::StatusMessage(msg) => {
                        self.autosave_flow_if_linked(&msg);
                        let lower = msg.to_lowercase();
                        if lower.contains("cannot") || lower.contains("invalid") || lower.contains("at least 1") {
                            self.announce_error(&msg);
                        } else {
                            self.announce_polite(&msg);
                        }
                        self.status_message = Some(msg);
                    }
                    crate::flow_canvas::CanvasAction::NewFlow => {
                        if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                            let cmds = plugin.handle_key(crossterm::event::KeyCode::Char('N'), crossterm::event::KeyModifiers::empty(), &self.config);
                            for cmd in cmds {
                                self.apply_sidebar_command(cmd);
                            }
                        }
                    }
                    crate::flow_canvas::CanvasAction::SwitchFlow => {
                        if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                            let cmds = plugin.handle_key(crossterm::event::KeyCode::Char('F'), crossterm::event::KeyModifiers::empty(), &self.config);
                            for cmd in cmds {
                                self.apply_sidebar_command(cmd);
                            }
                        }
                    }
                    crate::flow_canvas::CanvasAction::None => {
                        if prev_selected != self.active_flow_canvas().selected_card_id
                            && (self.config.accessibility.screen_reader_mode
                                || self.config.accessibility.enabled)
                        {
                            if let Some(desc) =
                                self.active_flow_canvas().selected_card_accessible_description()
                            {
                                self.status_message = Some(desc.clone());
                                self.announce_polite(&desc);
                            } else {
                                self.announce_polite("No card selected on canvas");
                            }
                        }
                    }
                }
                return;
            }
            if let Some(session) = self.panes.get_mut(&pane_id) {
                if let Some(bytes) = key_to_pty_bytes(code, modifiers) {
                    let _ = session.write_bytes(&bytes);
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn resolve_directional_target(
        &self,
        current_pane_id: u32,
        code: KeyCode,
    ) -> Option<String> {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        let mut rects = Vec::new();
        compute_layout_rects(
            &self.layout,
            ratatui::layout::Rect::new(0, 0, 1000, 1000),
            &mut rects,
        );

        let cur_rect = rects
            .iter()
            .find(|(id, _)| *id == current_pane_id)
            .map(|(_, r)| *r);

        match code {
            KeyCode::Down => {
                if let Some(cur) = cur_rect {
                    let cur_bottom = cur.y + cur.height;
                    let cur_cx = cur.x as i32 + (cur.width as i32) / 2;

                    let mut candidates: Vec<(u32, i32, i32)> = rects
                        .iter()
                        .filter(|(id, _)| *id != current_pane_id)
                        .filter(|(_, r)| {
                            r.y >= cur_bottom
                                || (r.y as i32 + (r.height as i32) / 2)
                                    > (cur.y as i32 + (cur.height as i32) / 2)
                        })
                        .map(|(id, r)| {
                            let dist_y = (r.y as i32 - cur_bottom as i32).max(0);
                            let other_cx = r.x as i32 + (r.width as i32) / 2;
                            let dist_x = (other_cx - cur_cx).abs();
                            (*id, dist_y, dist_x)
                        })
                        .collect();

                    candidates.sort_by_key(|&(_, dy, dx)| (dy, dx));
                    if let Some((target_id, _, _)) = candidates.first() {
                        return Some(target_id.to_string());
                    }
                }

                // Fallback for default 2-pane layout
                if current_pane_id == PRIMARY_PANE_ID {
                    if self.panes.contains_key(&SECONDARY_PANE_ID) {
                        return Some(SECONDARY_PANE_ID.to_string());
                    } else if let Some(&other) = leaf_ids.iter().find(|&&id| id != PRIMARY_PANE_ID) {
                        return Some(other.to_string());
                    }
                }
                None
            }
            KeyCode::Up => {
                if let Some(cur) = cur_rect {
                    let cur_top = cur.y;
                    let cur_cx = cur.x as i32 + (cur.width as i32) / 2;

                    let mut candidates: Vec<(u32, i32, i32)> = rects
                        .iter()
                        .filter(|(id, _)| *id != current_pane_id)
                        .filter(|(_, r)| {
                            r.y + r.height <= cur_top
                                || (r.y as i32 + (r.height as i32) / 2)
                                    < (cur.y as i32 + (cur.height as i32) / 2)
                        })
                        .map(|(id, r)| {
                            let dist_y = (cur_top as i32 - (r.y + r.height) as i32).max(0);
                            let other_cx = r.x as i32 + (r.width as i32) / 2;
                            let dist_x = (other_cx - cur_cx).abs();
                            (*id, dist_y, dist_x)
                        })
                        .collect();

                    candidates.sort_by_key(|&(_, dy, dx)| (dy, dx));
                    if let Some((target_id, _, _)) = candidates.first() {
                        return Some(target_id.to_string());
                    }
                }

                // Fallback for default 2-pane layout
                if current_pane_id == SECONDARY_PANE_ID {
                    if self.panes.contains_key(&PRIMARY_PANE_ID) {
                        return Some(PRIMARY_PANE_ID.to_string());
                    } else if let Some(&other) = leaf_ids.first() {
                        return Some(other.to_string());
                    }
                }
                None
            }
            KeyCode::Right => {
                if let Some(cur) = cur_rect {
                    let cur_right = cur.x + cur.width;
                    let cur_cy = cur.y as i32 + (cur.height as i32) / 2;

                    let mut candidates: Vec<(u32, i32, i32)> = rects
                        .iter()
                        .filter(|(id, _)| *id != current_pane_id)
                        .filter(|(_, r)| {
                            r.x >= cur_right
                                || (r.x as i32 + (r.width as i32) / 2)
                                    > (cur.x as i32 + (cur.width as i32) / 2)
                        })
                        .map(|(id, r)| {
                            let dist_x = (r.x as i32 - cur_right as i32).max(0);
                            let other_cy = r.y as i32 + (r.height as i32) / 2;
                            let dist_y = (other_cy - cur_cy).abs();
                            (*id, dist_x, dist_y)
                        })
                        .collect();

                    candidates.sort_by_key(|&(_, dx, dy)| (dx, dy));
                    if let Some((target_id, _, _)) = candidates.first() {
                        return Some(target_id.to_string());
                    }
                }

                // Fallback for default layout (Right on editor moves to terminal)
                if current_pane_id == PRIMARY_PANE_ID {
                    if self.panes.contains_key(&SECONDARY_PANE_ID) {
                        return Some(SECONDARY_PANE_ID.to_string());
                    } else if let Some(&other) = leaf_ids.iter().find(|&&id| id != PRIMARY_PANE_ID) {
                        return Some(other.to_string());
                    }
                }
                None
            }
            KeyCode::Left => {
                if let Some(cur) = cur_rect {
                    let cur_left = cur.x;
                    let cur_cy = cur.y as i32 + (cur.height as i32) / 2;

                    let mut candidates: Vec<(u32, i32, i32)> = rects
                        .iter()
                        .filter(|(id, _)| *id != current_pane_id)
                        .filter(|(_, r)| {
                            r.x + r.width <= cur_left
                                || (r.x as i32 + (r.width as i32) / 2)
                                    < (cur.x as i32 + (cur.width as i32) / 2)
                        })
                        .map(|(id, r)| {
                            let dist_x = (cur_left as i32 - (r.x + r.width) as i32).max(0);
                            let other_cy = r.y as i32 + (r.height as i32) / 2;
                            let dist_y = (other_cy - cur_cy).abs();
                            (*id, dist_x, dist_y)
                        })
                        .collect();

                    candidates.sort_by_key(|&(_, dx, dy)| (dx, dy));
                    if let Some((target_id, _, _)) = candidates.first() {
                        return Some(target_id.to_string());
                    }
                }

                // If no pane to the left:
                // Terminal fallback: moves back to Editor
                if current_pane_id == SECONDARY_PANE_ID {
                    if self.panes.contains_key(&PRIMARY_PANE_ID) {
                        return Some(PRIMARY_PANE_ID.to_string());
                    } else if let Some(&other) = leaf_ids.first() {
                        return Some(other.to_string());
                    }
                }

                // Editor or leftmost pane: moves to sidebar
                if current_pane_id == PRIMARY_PANE_ID {
                    return Some("sidebar".to_string());
                } else if let Some(session) = self.panes.get(&current_pane_id) {
                    if session.cursor_x == 0 {
                        return Some("sidebar".to_string());
                    }
                }

                None
            }
            _ => None,
        }
    }
}
