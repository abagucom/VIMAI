use anyhow::Result;
use std::collections::HashMap;

use crate::config::ConfigManager;
use crate::layout::{
    add_tab, collect_leaf_ids, remove_leaf, resize_focused, split_leaf, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO,
};
use crate::session::PaneSession;
use crate::state::{save_state, PersistedState};
use super::types::{ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabClickAction {
    SelectTab(u32),
    SelectFlowCanvas,
    NewTab(u32),
}

impl VimaiApp {
    pub(crate) fn spawn_initial_panes(&mut self, persisted_panes: &HashMap<u32, String>) -> Result<()> {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        let (mut primary_cmd, mut secondary_cmd) = Self::resolve_startup_commands(
            &self.config.commands.pane2_right_top,
            &self.config.commands.pane3_right_bottom,
            persisted_panes,
        );

        if primary_cmd.contains("${managed_vim_command}") || primary_cmd == "vim" {
            primary_cmd = Self::editor_command_name().to_string();
        }
        if secondary_cmd.is_empty() {
            secondary_cmd = "bash".to_string();
        }

        let env_map = ConfigManager::load_env_bindings(&self.cwd);
        let env_vec: Vec<(String, String)> = env_map.into_iter().collect();

        for pane_id in leaf_ids {
            let cmd = if pane_id == PRIMARY_PANE_ID {
                &primary_cmd
            } else if pane_id == SECONDARY_PANE_ID {
                &secondary_cmd
            } else {
                "bash"
            };

            if let Ok(session) = PaneSession::new(
                pane_id,
                cmd,
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(pane_id, session);
            }
        }

        Ok(())
    }

    pub fn get_active_pane_id(&self) -> u32 {
        if self.focused == "sidebarNav"
            || self.focused == "0"
            || self.focused == "sidebar"
            || self.focused == "1"
        {
            PRIMARY_PANE_ID
        } else {
            self.focused.parse::<u32>().unwrap_or(PRIMARY_PANE_ID)
        }
    }

    pub fn get_focused_pane_id(&self) -> u32 {
        match self.focused.as_str() {
            "sidebarNav" | "0" => ICONS_PANE_ID,
            "sidebar" | "1" => NAV_PANE_ID,
            other => other.parse::<u32>().unwrap_or(PRIMARY_PANE_ID),
        }
    }

    fn focus_relative_pane(&mut self, delta: isize) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            leaf_ids.retain(|&id| id == PRIMARY_PANE_ID);
        }
        let targets = Self::build_focus_targets(&leaf_ids);
        self.focused = Self::resolve_relative_focus_target(&targets, &self.focused, delta);
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
            if id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let canvas = self.active_flow_canvas_mut();
                if canvas.selected_card_id.is_none() {
                    canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
                }
            }
        }
        if self.config.accessibility.status_announcements || self.config.accessibility.screen_reader_mode {
            let label = self.focused_pane_accessible_label();
            self.announce(&format!("Focused {}", label));
        }
    }

    pub fn focus_next_pane(&mut self) {
        self.focus_relative_pane(1);
    }

    pub fn focus_previous_pane(&mut self) {
        self.focus_relative_pane(-1);
    }

    pub fn focus_target(&mut self, target: &str) {
        self.focused = match target {
            "0" => "sidebarNav".to_string(),
            "1" => "sidebar".to_string(),
            _ => target.to_string(),
        };
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
        }
        if self.config.accessibility.status_announcements || self.config.accessibility.screen_reader_mode {
            let label = self.focused_pane_accessible_label();
            self.announce(&format!("Focused {}", label));
        }
    }

    pub fn save_workspace_state(&mut self) -> Result<()> {
        let mut panes_map = HashMap::new();
        for (id, session) in &self.panes {
            panes_map.insert(*id, session.last_command.clone());
        }

        let state = PersistedState {
            layout: Some(self.layout.clone()),
            panes: panes_map,
            focused: self.focused.parse::<u32>().ok(),
            active_view: Some(self.sidebar_host.get_active_view_id().to_string()),
            workspace_roots: self.workspace_roots.clone(),
            workspace_name: self.workspace_name.clone(),
            sidebar_width_percent: Some(self.sidebar_width_percent),
        };

        save_state(&self.cwd, &state)?;
        self.status_message = Some("Workspace saved successfully".to_string());
        Ok(())
    }

    pub fn split_active_pane(&mut self, direction: SplitDirection) {
        let active_id = self.get_active_pane_id();
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;
        self.maximized_pane = None;
        self.flow_terminal_collapsed = false;

        if split_leaf(&mut self.layout, active_id, new_id, direction) {
            let env_map = ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            if let Ok(session) = PaneSession::new(
                new_id,
                "bash",
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(new_id, session);
            }
            self.focused = new_id.to_string();
        }
    }

    pub fn add_new_tab_to_group(&mut self, target_pane_id: u32) {
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;

        if add_tab(&mut self.layout, target_pane_id, new_id) {
            let env_map = ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            if let Ok(session) = PaneSession::new(
                new_id,
                "bash",
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(new_id, session);
            }
            self.focused = new_id.to_string();
        }
    }

    pub fn add_new_tab(&mut self) {
        let active_id = self.get_active_pane_id();
        self.add_new_tab_to_group(active_id);
    }

    pub fn cycle_focused_tab(&mut self, forward: bool) {
        let active_id = self.get_active_pane_id();
        if let Some(new_pane_id) = crate::layout::cycle_tab(&mut self.layout, active_id, forward) {
            let was_focused = self.focused == new_pane_id.to_string();
            self.focused = new_pane_id.to_string();
            if !was_focused && new_pane_id == PRIMARY_PANE_ID {
                self.on_focus_editor();
            }
        }
    }

    pub fn close_focused_pane(&mut self) {
        let active_id = self.get_active_pane_id();
        if self.maximized_pane == Some(active_id) {
            self.maximized_pane = None;
        }
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        if leaf_ids.len() > 1 {
            let sibling_to_focus = crate::layout::find_tab_group(&self.layout, active_id)
                .and_then(|(active_idx, panes)| {
                    if panes.len() > 1 {
                        let next_idx = if active_idx + 1 < panes.len() {
                            active_idx + 1
                        } else {
                            active_idx.saturating_sub(1)
                        };
                        Some(panes[next_idx])
                    } else {
                        None
                    }
                });

            if remove_leaf(&mut self.layout, active_id) {
                if let Some(mut session) = self.panes.remove(&active_id) {
                    let _ = session.kill();
                }
                if active_id == PRIMARY_PANE_ID {
                    self.active_file = None;
                    self.comparing_files.clear();
                    self.file_watcher.unwatch();
                    self.pending_editor_reload = false;
                    self.editing_file_override = None;
                }
                if let Some(next_id) = sibling_to_focus {
                    crate::layout::activate_tab(&mut self.layout, next_id);
                    self.focused = next_id.to_string();
                } else {
                    let mut remaining = Vec::new();
                    collect_leaf_ids(&self.layout, &mut remaining);
                    if let Some(&first) = remaining.first() {
                        crate::layout::activate_tab(&mut self.layout, first);
                        self.focused = first.to_string();
                    }
                }
            }
        }
    }

    pub fn find_tab_click_action(
        &self,
        active_pane_id: u32,
        rect: ratatui::layout::Rect,
        col: u16,
    ) -> Option<TabClickAction> {
        let (_active_idx, panes) = crate::layout::find_tab_group(&self.layout, active_pane_id)
            .unwrap_or((0, vec![active_pane_id]));

        if col <= rect.x {
            return None;
        }

        let mut current_offset = rect.x + 1;
        if self.config.accessibility.uses_roles() {
            let role_tag = if active_pane_id == PRIMARY_PANE_ID {
                " [LANDMARK: Main]"
            } else {
                " [LANDMARK: Terminal]"
            };
            current_offset += unicode_width::UnicodeWidthStr::width(role_tag) as u16;
        }
        current_offset += 1;

        let is_focused = self.focused == active_pane_id.to_string();
        let expanded_suffix = if self.maximized_pane == Some(active_pane_id) {
            " [EXPANDED]"
        } else {
            ""
        };
        let focused_suffix = if is_focused && self.config.accessibility.screen_reader_mode {
            " [FOCUSED]"
        } else {
            ""
        };

        if active_pane_id == PRIMARY_PANE_ID {
            let prefix = if is_focused { "* " } else { "" };

            if self.flow_canvas_active {
                let tab1_text = format!("[{}1: FLOW{}{}]", prefix, expanded_suffix, focused_suffix);
                let tab1_len = unicode_width::UnicodeWidthStr::width(tab1_text.as_str()) as u16;
                if col >= current_offset && col < current_offset + tab1_len {
                    return Some(TabClickAction::SelectFlowCanvas);
                }
                current_offset += tab1_len + 1;
            } else {
                let name1 = self.pane_tab_name(PRIMARY_PANE_ID);
                let tab1_text = format!("[{}1: {}{}{}]", prefix, name1, expanded_suffix, focused_suffix);
                let tab1_len = unicode_width::UnicodeWidthStr::width(tab1_text.as_str()) as u16;

                if col >= current_offset && col < current_offset + tab1_len {
                    return Some(TabClickAction::SelectTab(PRIMARY_PANE_ID));
                }
                current_offset += tab1_len + 1;

                let tab2_len = "[2: FLOW]".chars().count() as u16;
                if col >= current_offset && col < current_offset + tab2_len {
                    return Some(TabClickAction::SelectFlowCanvas);
                }
                current_offset += tab2_len + 1;
            }

            let plus_len = 3;
            if col >= current_offset && col < current_offset + plus_len {
                return Some(TabClickAction::NewTab(active_pane_id));
            }

            return None;
        }

        for (i, &p_id) in panes.iter().enumerate() {
            let name = self.pane_tab_name(p_id);
            let is_active_tab = p_id == active_pane_id;
            let prefix = if is_active_tab && is_focused {
                "* "
            } else {
                ""
            };
            let exp = if is_active_tab { expanded_suffix } else { "" };
            let foc = if is_active_tab { focused_suffix } else { "" };
            let tab_text = format!("[{}{}: {}{}{}]", prefix, i + 1, name, exp, foc);
            let tab_len = unicode_width::UnicodeWidthStr::width(tab_text.as_str()) as u16;

            if col >= current_offset && col < current_offset + tab_len {
                return Some(TabClickAction::SelectTab(p_id));
            }
            current_offset += tab_len + 1;
        }

        let plus_len = 3;
        if col >= current_offset && col < current_offset + plus_len {
            return Some(TabClickAction::NewTab(active_pane_id));
        }

        None
    }

    pub fn handle_panes_click(&mut self, panes_area: ratatui::layout::Rect, col: u16, row: u16) {
        let mut pane_rects = Vec::new();
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            pane_rects.push((PRIMARY_PANE_ID, panes_area));
        } else if let Some(max_id) = self.maximized_pane {
            pane_rects.push((max_id, panes_area));
        } else {
            crate::layout::compute_layout_rects(&self.layout, panes_area, &mut pane_rects);
        }
        for (id, rect) in pane_rects {
            if col >= rect.x && col < rect.x + rect.width && row >= rect.y && row < rect.y + rect.height {
                if row == rect.y {
                    if let Some(action) = self.find_tab_click_action(id, rect, col) {
                        match action {
                            TabClickAction::SelectFlowCanvas => {
                                self.open_flow_canvas();
                                return;
                            }
                            TabClickAction::SelectTab(target_id) => {
                                if target_id == PRIMARY_PANE_ID {
                                    self.close_flow_canvas();
                                }
                                crate::layout::activate_tab(&mut self.layout, target_id);
                                let was_focused = self.focused == target_id.to_string();
                                self.focused = target_id.to_string();
                                if !was_focused && target_id == PRIMARY_PANE_ID {
                                    self.on_focus_editor();
                                }
                                return;
                            }
                            TabClickAction::NewTab(target_id) => {
                                if self.flow_canvas_active {
                                    if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                                        let cmds = plugin.handle_key(crossterm::event::KeyCode::Char('N'), crossterm::event::KeyModifiers::empty(), &self.config);
                                        for cmd in cmds {
                                            self.apply_sidebar_command(cmd);
                                        }
                                        return;
                                    }
                                }
                                self.add_new_tab_to_group(target_id);
                                return;
                            }
                        }
                    }
                }
                if id == PRIMARY_PANE_ID && self.is_explorer_toolbar_visible() {
                    let border_kind = if self.config.accessibility.screen_reader_mode {
                        ratatui::widgets::Borders::TOP
                    } else {
                        ratatui::widgets::Borders::ALL
                    };
                    let inner = ratatui::widgets::Block::default().borders(border_kind).inner(rect);
                    if inner.height >= 4
                        && inner.width >= 10
                        && col >= inner.x
                        && col < inner.x + inner.width
                        && row >= inner.y
                        && row < inner.y + inner.height
                    {
                        let rel_x = col - inner.x;
                        let rel_y = row - inner.y;
                        let (buttons, sep_y) = self.explorer_toolbar_button_layout(inner.width, inner.height);
                        if rel_y <= sep_y {
                            for (bx, by, text, idx) in buttons {
                                if idx > 2 {
                                    continue;
                                }
                                let btn_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
                                if rel_y == by && rel_x >= bx && rel_x < bx + btn_w {
                                    let action_id = match idx {
                                        0 => "toggle-select",
                                        1 => "compare-selected",
                                        2 => "clear-selection",
                                        _ => "",
                                    };
                                    if !action_id.is_empty() {
                                        let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                                            plugin.execute_file_action(action_id)
                                        } else {
                                            Vec::new()
                                        };
                                        for cmd in cmds {
                                            self.apply_sidebar_command(cmd);
                                        }
                                    }
                                    return;
                                }
                            }
                            return;
                        }
                    }
                }
                let was_already_focused = self.focused == id.to_string();
                crate::layout::activate_tab(&mut self.layout, id);
                self.focused = id.to_string();
                if !was_already_focused && id == PRIMARY_PANE_ID {
                    self.on_focus_editor();
                }
                return;
            }
        }
    }

    pub fn get_sidebar_total_lines(&self, width: u16) -> usize {
        self.sidebar_host.render_active_styled_lines(width).len()
    }

    pub fn get_sidebar_max_scroll(&self, width: u16, inner_height: usize) -> usize {
        self.get_sidebar_total_lines(width).saturating_sub(inner_height)
    }

    pub fn scroll_sidebar(&mut self, delta: i32, max_scroll: usize) {
        if max_scroll == 0 {
            self.sidebar_scroll_offset = 0;
            return;
        }

        let new_offset = if delta < 0 {
            self.sidebar_scroll_offset.saturating_sub((-delta) as usize)
        } else {
            (self.sidebar_scroll_offset + delta as usize).min(max_scroll)
        };

        self.sidebar_scroll_offset = new_offset;
    }

    pub fn set_sidebar_scroll(&mut self, target_offset: usize, max_scroll: usize) {
        let clamped = target_offset.min(max_scroll);
        self.sidebar_scroll_offset = clamped;
    }

    pub fn reset_layout(&mut self) {
        self.next_pane_id = 4;
        self.maximized_pane = None;
        self.sidebar_collapsed = false;
        self.layout = LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: DEFAULT_SPLIT_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![PRIMARY_PANE_ID],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![SECONDARY_PANE_ID],
            }),
        };

        let mut to_remove = Vec::new();
        for &id in self.panes.keys() {
            if id != PRIMARY_PANE_ID && id != SECONDARY_PANE_ID {
                to_remove.push(id);
            }
        }
        for id in to_remove {
            if let Some(mut s) = self.panes.remove(&id) {
                let _ = s.kill();
            }
        }

        let env_map = ConfigManager::load_env_bindings(&self.cwd);
        let env_vec: Vec<(String, String)> = env_map.into_iter().collect();

        if !self.panes.contains_key(&PRIMARY_PANE_ID) {
            if let Ok(s) = PaneSession::new(
                PRIMARY_PANE_ID,
                "vim",
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(PRIMARY_PANE_ID, s);
            }
        }

        if !self.panes.contains_key(&SECONDARY_PANE_ID) {
            if let Ok(s) = PaneSession::new(
                SECONDARY_PANE_ID,
                "bash",
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(SECONDARY_PANE_ID, s);
            }
        }

        if self.focused != "sidebarNav" && self.focused != "sidebar" && self.focused != SECONDARY_PANE_ID.to_string() {
            self.focused = PRIMARY_PANE_ID.to_string();
        }
        self.sidebar_width_percent = 20;
    }

    pub fn resize_pane_width(&mut self, delta: f32) {
        if self.focused == "sidebar"
            || self.focused == "sidebarNav"
            || self.focused == "0"
            || self.focused == "1"
        {
            if delta > 0.0 {
                self.sidebar_width_percent = (self.sidebar_width_percent + 1).min(50);
            } else {
                self.sidebar_width_percent = (self.sidebar_width_percent.saturating_sub(1)).max(10);
            }
        } else {
            let id = self.get_active_pane_id();
            if !resize_focused(&mut self.layout, id, delta, SplitDirection::Vertical) {
                // If there's no vertical split among editor panes, adjust boundary with sidebar:
                if delta > 0.0 {
                    self.sidebar_width_percent = (self.sidebar_width_percent.saturating_sub(1)).max(10);
                } else {
                    self.sidebar_width_percent = (self.sidebar_width_percent + 1).min(50);
                }
            }
        }
    }

    pub fn resize_pane_height(&mut self, delta: f32) {
        let id = self.get_active_pane_id();
        resize_focused(&mut self.layout, id, delta, SplitDirection::Horizontal);
    }
}
