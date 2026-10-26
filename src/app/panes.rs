use anyhow::Result;
use std::collections::HashMap;

use crate::config::ConfigManager;
use crate::layout::{
    add_tab, collect_leaf_ids, remove_leaf, resize_focused, split_leaf, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO,
};
use crate::session::PaneSession;
use crate::state::{save_state, PersistedState};
use super::types::{ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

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

    pub fn focus_next_pane(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let targets = Self::build_focus_targets(&leaf_ids);
        self.focused = Self::resolve_relative_focus_target(&targets, &self.focused, 1);
    }

    pub fn focus_previous_pane(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let targets = Self::build_focus_targets(&leaf_ids);
        self.focused = Self::resolve_relative_focus_target(&targets, &self.focused, -1);
    }

    pub fn focus_target(&mut self, target: &str) {
        self.focused = match target {
            "0" => "sidebarNav".to_string(),
            "1" => "sidebar".to_string(),
            _ => target.to_string(),
        };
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

    pub fn add_new_tab(&mut self) {
        let active_id = self.get_active_pane_id();
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;

        if add_tab(&mut self.layout, active_id, new_id) {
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

    pub fn close_focused_pane(&mut self) {
        let active_id = self.get_active_pane_id();
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        if leaf_ids.len() > 1 && remove_leaf(&mut self.layout, active_id) {
            if let Some(mut session) = self.panes.remove(&active_id) {
                let _ = session.kill();
            }
            if active_id == PRIMARY_PANE_ID {
                self.active_file = None;
                self.file_watcher.unwatch();
                self.pending_editor_reload = false;
                self.editing_file_override = None;
            }
            let mut remaining = Vec::new();
            collect_leaf_ids(&self.layout, &mut remaining);
            if let Some(&first) = remaining.first() {
                self.focused = first.to_string();
            }
        }
    }

    pub fn reset_layout(&mut self) {
        self.next_pane_id = 4;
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
