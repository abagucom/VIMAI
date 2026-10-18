use anyhow::Result;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::config::{Config, ConfigManager};
use crate::init_script::load_env_file;
use crate::input::{key_to_pty_bytes, matches_any_binding};
use crate::layout::{
    add_tab, collect_leaf_ids, compute_layout_rects, remove_leaf, resize_focused,
    split_leaf, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO,
};
use crate::plugins::{
    command_palette::CommandPalettePlugin, SidebarCommand, SidebarHost, SidebarPlugin,
};
use crate::session::{PaneSession, SessionManager};
use crate::state::{load_state, save_state, PersistedState};
use crate::swap_file::process_swap_files;
use crate::ui::{centered_rect, render_screen_lines};

pub const PRIMARY_PANE_ID: u32 = 3;
pub const SECONDARY_PANE_ID: u32 = 4;

pub struct VimaiApp {
    pub cwd: PathBuf,
    pub config: Config,
    pub layout: LayoutNode,
    pub panes: HashMap<u32, PaneSession>,
    pub focused: String, // "sidebarNav", "sidebar", or pane id as string "3", "4"
    pub sidebar_host: SidebarHost,
    pub session_manager: SessionManager,
    pub help_visible: bool,
    pub status_message: Option<String>,
    pub should_quit: bool,
    pub next_pane_id: u32,
    pub workspace_roots: Vec<PathBuf>,
}

impl VimaiApp {
    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let config = ConfigManager::load(&config_path);
        let persisted = load_state(cwd).unwrap_or_default();

        let initial_sidebar_view = Self::resolve_initial_sidebar_view(
            &config.commands.pane1_left,
            &config.commands.sidebar_default,
            persisted.active_view.as_deref(),
        );

        let mut sidebar_host = SidebarHost::new(cwd, &config);
        sidebar_host.activate_view(&initial_sidebar_view);

        let layout = persisted.layout.unwrap_or_else(|| LayoutNode::Split {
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
        });

        let focused_id = persisted
            .focused
            .map(|id| id.to_string())
            .unwrap_or_else(|| PRIMARY_PANE_ID.to_string());

        let mut app = Self {
            cwd: cwd.to_path_buf(),
            config,
            layout,
            panes: HashMap::new(),
            focused: focused_id,
            sidebar_host,
            session_manager: SessionManager::new(),
            help_visible: false,
            status_message: None,
            should_quit: false,
            next_pane_id: 10,
            workspace_roots: if persisted.workspace_roots.is_empty() {
                vec![cwd.to_path_buf()]
            } else {
                persisted.workspace_roots
            },
        };

        app.spawn_initial_panes(&persisted.panes)?;
        Ok(app)
    }

    pub fn builtin_plugin_ids() -> Vec<&'static str> {
        vec![
            "explorer",
            "search",
            "file_search",
            "git",
            "layout",
            "command_palette",
        ]
    }

    pub fn resolve_startup_commands(
        pane2_right_top: &str,
        pane3_right_bottom: &str,
        persisted_panes: &HashMap<u32, String>,
    ) -> (String, String) {
        let primary = persisted_panes
            .get(&PRIMARY_PANE_ID)
            .or_else(|| persisted_panes.get(&2))
            .cloned()
            .unwrap_or_else(|| {
                if !pane2_right_top.is_empty() {
                    pane2_right_top.to_string()
                } else {
                    "vim".to_string()
                }
            });

        let secondary = persisted_panes
            .get(&SECONDARY_PANE_ID)
            .or_else(|| persisted_panes.get(&3))
            .cloned()
            .unwrap_or_else(|| pane3_right_bottom.to_string());

        (primary, secondary)
    }

    pub fn resolve_initial_sidebar_view(
        pane1_left: &str,
        sidebar_default: &str,
        persisted_view: Option<&str>,
    ) -> String {
        if let Some(view) = persisted_view {
            if !view.is_empty() {
                return view.to_string();
            }
        }
        if !pane1_left.is_empty() {
            pane1_left.to_string()
        } else if !sidebar_default.is_empty() {
            sidebar_default.to_string()
        } else {
            "explorer".to_string()
        }
    }

    pub fn resolve_open_target_pane_id(open_panes: &[u32], active_pane_id: u32) -> u32 {
        if open_panes.contains(&PRIMARY_PANE_ID) {
            PRIMARY_PANE_ID
        } else {
            active_pane_id
        }
    }

    pub fn build_focus_targets(open_panes: &[u32]) -> Vec<String> {
        let mut targets = vec!["sidebarNav".to_string(), "sidebar".to_string()];
        for pane_id in open_panes {
            targets.push(pane_id.to_string());
        }
        targets
    }

    pub fn resolve_relative_focus_target(
        targets: &[String],
        current: &str,
        delta: isize,
    ) -> String {
        if targets.is_empty() {
            return current.to_string();
        }
        let current_idx = targets.iter().position(|t| t == current).unwrap_or(0);
        let len = targets.len() as isize;
        let next_idx = (((current_idx as isize + delta) % len) + len) % len;
        targets[next_idx as usize].clone()
    }

    pub fn build_sidebar_panel_label(name: &str, is_active: bool) -> String {
        if is_active {
            format!(" * {} ", name.to_uppercase())
        } else {
            format!("   {} ", name.to_uppercase())
        }
    }

    pub fn build_nav_sidebar_label(active_view: &str, is_focused: bool) -> String {
        let name = if active_view.is_empty() {
            "nav".to_string()
        } else if active_view.to_lowercase().starts_with("nav-") {
            active_view.to_string()
        } else {
            format!("nav-{}", active_view.replace('_', "-"))
        };
        Self::build_sidebar_panel_label(&name, is_focused)
    }


    pub fn build_pane_label(pane_id: u32, is_focused: bool) -> String {
        let title = match pane_id {
            PRIMARY_PANE_ID => "EDITOR",
            SECONDARY_PANE_ID => "TERMINAL",
            _ => "PANE",
        };
        let prefix = if is_focused { " *" } else { "  " };
        if pane_id == PRIMARY_PANE_ID || pane_id == SECONDARY_PANE_ID {
            format!("{} {} ", prefix, title)
        } else {
            format!("{} {} {} ", prefix, title, pane_id)
        }
    }

    pub fn resolve_sidebar_nav_icon(id: &str) -> &'static str {
        match id {
            "explorer" => "📁",
            "search" => "🔍",
            "file_search" => "📄",
            "git" => "🌿",
            "layout" => "🪟",
            "command_palette" => "⚙️",
            _ => "📌",
        }
    }

    pub fn build_sidebar_navigation_lines(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let pad = width.saturating_sub(2) as usize;
        for plugin in plugins {
            let icon = Self::resolve_sidebar_nav_icon(plugin);
            let marker = if plugin == active { ">" } else { " " };
            lines.push(format!("{}{:width$}", marker, icon, width = pad));
        }
        lines
    }

    pub fn build_shortcut_help_lines(config: &Config) -> Vec<String> {
        let base = &config.shortcuts.base_shortcut;
        vec![
            format!("Shortcuts Reference (Base: {})", base),
            "────────────────────────────────────────".to_string(),
            format!("  {}+v            : split vertically", base),
            format!("  {}+space        : split horizontally", base),
            format!("  {}+t            : new tab", base),
            format!("  {}+w            : close pane", base),
            format!("  {}+r            : reset layout", base),
            format!("  {}+l/h          : resize width inc/dec", base),
            format!("  {}+k/j          : resize height inc/dec", base),
            format!("  {}+n / Tab      : focus next panel", base),
            format!("  {}+b / Shift+Tab: focus previous panel", base),
            format!("  {}+m            : toggle shortcuts help", base),
            format!("  {}+s            : save workspace state", base),
            format!("  {}+q            : quit", base),
            "  ctrl+e          : open file search".to_string(),
            "  ctrl+shift+f    : open search".to_string(),
            "  ctrl+shift+e    : open explorer".to_string(),
            "  ctrl+shift+p    : open command palette".to_string(),
            "".to_string(),
            "Explorer only:".to_string(),
            "  browse and open external file from explorer".to_string(),
            "  browse and add external dir from explorer".to_string(),
            "  open workspace picker from explorer".to_string(),
            "  create file from explorer".to_string(),
            "  create dir from explorer".to_string(),
            "  remove selected external file or dir".to_string(),
            "docs/neovim-shortcuts-reference.md".to_string(),
        ]
    }

    pub fn build_status_bar_content(config: &Config) -> String {
        let base = &config.shortcuts.base_shortcut;
        let v_bind = config
            .shortcuts
            .split_vertical
            .first()
            .cloned()
            .unwrap_or_default()
            .replace(&format!("{}+", base), "");
        let h_bind = config
            .shortcuts
            .split_horizontal
            .first()
            .cloned()
            .unwrap_or_default()
            .replace(&format!("{}+", base), "");
        let next_bind = config
            .shortcuts
            .focus_next
            .iter()
            .find(|b| b.contains(base))
            .cloned()
            .unwrap_or_default()
            .replace(&format!("{}+", base), "");
        let prev_bind = config
            .shortcuts
            .focus_previous
            .iter()
            .find(|b| b.contains(base))
            .cloned()
            .unwrap_or_default()
            .replace(&format!("{}+", base), "");

        format!(
            " Base {} | File Search base+e | Search base+shift+f | Split base+{},{} | Resize base+h,j,k,l | Focus base+{},{} | Help base+m | Quit base+q",
            base, v_bind, h_bind, next_bind, prev_bind
        )
    }

    pub fn layout_height(height: u16) -> u16 {
        height.saturating_sub(1)
    }

    pub fn compute_body_layout(body_area: Rect) -> (Rect, Rect, Rect) {
        let body_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(5),
                Constraint::Percentage(15),
                Constraint::Percentage(80),
            ])
            .split(body_area);

        (body_chunks[0], body_chunks[1], body_chunks[2])
    }


    fn spawn_initial_panes(&mut self, persisted_panes: &HashMap<u32, String>) -> Result<()> {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        let (mut primary_cmd, mut secondary_cmd) = Self::resolve_startup_commands(
            &self.config.commands.pane2_right_top,
            &self.config.commands.pane3_right_bottom,
            persisted_panes,
        );

        if primary_cmd.contains("${managed_vim_command}") {
            primary_cmd = "vim".to_string();
        }
        if secondary_cmd.is_empty() {
            secondary_cmd = "bash".to_string();
        }

        let env_map = load_env_file(&self.cwd);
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
        self.focused.parse::<u32>().unwrap_or(PRIMARY_PANE_ID)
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
        self.focused = target.to_string();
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
            let env_map = load_env_file(&self.cwd);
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
            let env_map = load_env_file(&self.cwd);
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
            let mut remaining = Vec::new();
            collect_leaf_ids(&self.layout, &mut remaining);
            if let Some(&first) = remaining.first() {
                self.focused = first.to_string();
            }
        }
    }

    pub fn reset_layout(&mut self) {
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

        let env_map = load_env_file(&self.cwd);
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

        self.focused = PRIMARY_PANE_ID.to_string();
    }

    pub fn open_file_in_editor(&mut self, path: &Path, _line: Option<usize>) {
        process_swap_files(path, &self.config.explorer.swap_file_action, &self.cwd);
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = format!(":e {}\r", path.display());
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.focused = target_pane.to_string();
    }

    pub fn remove_folder_from_workspace(&mut self, target: Option<&Path>) {
        if self.workspace_roots.len() <= 1 {
            self.status_message = Some("Workspace must contain at least one folder".to_string());
            return;
        }

        let removed = if let Some(target_path) = target {
            if let Some(pos) = self
                .workspace_roots
                .iter()
                .position(|r| r == target_path || target_path.starts_with(r))
            {
                Some(self.workspace_roots.remove(pos))
            } else {
                Some(self.workspace_roots.pop().unwrap())
            }
        } else {
            Some(self.workspace_roots.pop().unwrap())
        };

        if let Some(ref r) = removed {
            let name = r.file_name().unwrap_or_default().to_string_lossy();
            let display_name = if name.is_empty() {
                r.to_string_lossy()
            } else {
                name
            };
            self.status_message = Some(format!("Removed '{}' from workspace", display_name));
        }

        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
    }

    pub fn apply_sidebar_command(&mut self, cmd: SidebarCommand) {
        match cmd {
            SidebarCommand::ActivateView(id) => {
                self.sidebar_host.activate_view(&id);
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenFile { path, line, .. } => {
                self.open_file_in_editor(&path, line);
            }
            SidebarCommand::OpenWorkspacePicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenExternalFilePicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenExternalFolderPicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::RemoveExternal => {
                self.remove_folder_from_workspace(None);
            }
            SidebarCommand::RemoveFolderFromWorkspace(target) => {
                self.remove_folder_from_workspace(target.as_deref());
            }
            SidebarCommand::SplitVertical => self.split_active_pane(SplitDirection::Vertical),
            SidebarCommand::SplitHorizontal => self.split_active_pane(SplitDirection::Horizontal),
            SidebarCommand::ClosePane => self.close_focused_pane(),
            SidebarCommand::NewTab => self.add_new_tab(),
            SidebarCommand::ResizeWidthIncrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, 0.05, SplitDirection::Vertical);
            }
            SidebarCommand::ResizeWidthDecrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, -0.05, SplitDirection::Vertical);
            }
            SidebarCommand::ResizeHeightIncrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, 0.05, SplitDirection::Horizontal);
            }
            SidebarCommand::ResizeHeightDecrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, -0.05, SplitDirection::Horizontal);
            }
            SidebarCommand::ResetLayout => self.reset_layout(),
            SidebarCommand::SetStatus(msg) => self.status_message = Some(msg),
            SidebarCommand::ClearStatus => self.status_message = None,
            SidebarCommand::FocusTarget => self.focus_next_pane(),
            SidebarCommand::SetWorkspaceRoots(roots) => {
                self.workspace_roots = roots.clone();
                self.sidebar_host.notify_roots_changed(&roots);
            }
        }
    }

    pub fn handle_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        // 1. Global Shortcuts
        if matches_any_binding(code, modifiers, &self.config.shortcuts.quit) {
            self.should_quit = true;
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.help) {
            self.help_visible = !self.help_visible;
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.save_workspace) {
            let _ = self.save_workspace_state();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.split_vertical) {
            self.split_active_pane(SplitDirection::Vertical);
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.split_horizontal) {
            self.split_active_pane(SplitDirection::Horizontal);
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.new_tab) {
            self.add_new_tab();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.close_pane) {
            self.close_focused_pane();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.reset_layout) {
            self.reset_layout();
            return;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_width_increase,
        ) {
            let id = self.get_active_pane_id();
            resize_focused(&mut self.layout, id, 0.05, SplitDirection::Vertical);
            return;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_width_decrease,
        ) {
            let id = self.get_active_pane_id();
            resize_focused(&mut self.layout, id, -0.05, SplitDirection::Vertical);
            return;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_height_increase,
        ) {
            let id = self.get_active_pane_id();
            resize_focused(&mut self.layout, id, 0.05, SplitDirection::Horizontal);
            return;
        }

        if matches_any_binding(
            code,
            modifiers,
            &self.config.shortcuts.resize_height_decrease,
        ) {
            let id = self.get_active_pane_id();
            resize_focused(&mut self.layout, id, -0.05, SplitDirection::Horizontal);
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.focus_next) {
            self.focus_next_pane();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.focus_previous) {
            self.focus_previous_pane();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.command_palette) {
            self.sidebar_host.activate_view("command_palette");
            self.focused = "sidebar".to_string();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.file_search_popup) {
            self.sidebar_host.activate_view("file_search");
            self.focused = "sidebar".to_string();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.search) {
            self.sidebar_host.activate_view("search");
            self.focused = "sidebar".to_string();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.explorer) {
            self.sidebar_host.activate_view("explorer");
            self.focused = "sidebar".to_string();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.open_file) {
            self.sidebar_host.activate_view("explorer");
            self.focused = "sidebar".to_string();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.new_file) {
            self.sidebar_host.activate_view("explorer");
            if let Some(exp) = self.sidebar_host.get_plugin_mut("explorer") {
                let _ = exp.execute_by_index(0, &self.config);
            }
            self.focused = "sidebar".to_string();
            return;
        }

        // Numeric palette shortcuts (alt+shift+1 .. alt+shift+6)
        if modifiers.contains(KeyModifiers::ALT) && modifiers.contains(KeyModifiers::SHIFT) {
            if let KeyCode::Char(c) = code {
                if ('1'..='6').contains(&c) {
                    let idx = (c as usize) - ('1' as usize);
                    let mut cmd_plugin = CommandPalettePlugin::new(&self.cwd, &self.config);
                    let cmds = cmd_plugin.execute_by_index(idx, &self.config);
                    for cmd in cmds {
                        self.apply_sidebar_command(cmd);
                    }
                    return;
                }
            }
        }

        // 2. Focused Target Input Handling
        if self.focused == "sidebarNav" {
            if modifiers.is_empty() {
                match code {
                    KeyCode::Right => {
                        self.focused = "sidebar".to_string();
                        return;
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let prev_idx = if idx == 0 { ids.len() - 1 } else { idx - 1 };
                        self.sidebar_host.activate_view(&ids[prev_idx]);
                        return;
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        let ids = self.sidebar_host.get_all_plugin_ids();
                        let cur_id = self.sidebar_host.get_active_view_id().to_string();
                        let idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
                        let next_idx = (idx + 1) % ids.len();
                        self.sidebar_host.activate_view(&ids[next_idx]);
                        return;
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
            return;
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

            if let Some(session) = self.panes.get_mut(&pane_id) {
                if let Some(bytes) = key_to_pty_bytes(code, modifiers) {
                    let _ = session.write_bytes(&bytes);
                }
            }
        }
    }

    pub fn poll_sessions(&mut self) {
        while let Ok(output) = self.session_manager.output_rx.try_recv() {
            if let Some(session) = self.panes.get_mut(&output.pane_id) {
                session.process_output(&output.bytes);
            }
        }
    }

    pub fn render(&mut self, f: &mut Frame) {
        let size = f.area();
        let main_height = Self::layout_height(size.height);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(main_height), Constraint::Length(1)])
            .split(size);

        let body_area = chunks[0];
        let status_area = chunks[1];

        // Body split: ICONS (5%), NAV (15%), Panes (80%)
        let (icons_area, nav_area, panes_area) = Self::compute_body_layout(body_area);

        // 1. Render ICONS Sidebar
        let icons_focused = self.focused == "sidebarNav";
        let icons_label = Self::build_sidebar_panel_label("ICONS", icons_focused);
        let all_plugin_ids = self.sidebar_host.get_all_plugin_ids();
        let active_id = self.sidebar_host.get_active_view_id();
        let icon_lines =
            Self::build_sidebar_navigation_lines(&all_plugin_ids, active_id, icons_area.width);

        let icon_block = Block::default()
            .borders(Borders::ALL)
            .title(icons_label)
            .border_style(if icons_focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::DarkGray)
            });

        let icon_paragraph = Paragraph::new(
            icon_lines
                .into_iter()
                .map(Line::from)
                .collect::<Vec<Line>>(),
        )
        .block(icon_block);
        f.render_widget(icon_paragraph, icons_area);

        // 2. Render NAV Sidebar
        let nav_focused = self.focused == "sidebar";
        let nav_label = Self::build_nav_sidebar_label(active_id, nav_focused);
        let nav_lines = self.sidebar_host.render_active_lines(nav_area.width);

        let nav_block = Block::default()
            .borders(Borders::ALL)
            .title(nav_label)
            .border_style(if nav_focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::DarkGray)
            });

        let nav_paragraph = Paragraph::new(
            nav_lines
                .into_iter()
                .map(Line::from)
                .collect::<Vec<Line>>(),
        )
        .block(nav_block);
        f.render_widget(nav_paragraph, nav_area);

        // 3. Render Panes
        let mut pane_rects = Vec::new();
        compute_layout_rects(&self.layout, panes_area, &mut pane_rects);

        for (pane_id, area) in pane_rects {
            let is_focused = self.focused == pane_id.to_string();
            let label = Self::build_pane_label(pane_id, is_focused);

            let pane_block = Block::default()
                .borders(Borders::ALL)
                .title(label)
                .border_style(if is_focused {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::DarkGray)
                });

            let inner = pane_block.inner(area);
            if let Some(session) = self.panes.get_mut(&pane_id) {
                let _ = session.resize(inner.height, inner.width);
                let lines = render_screen_lines(session.terminal.screen());
                let p = Paragraph::new(lines).block(pane_block);
                f.render_widget(p, area);
            } else {
                let p = Paragraph::new("Initializing terminal...").block(pane_block);
                f.render_widget(p, area);
            }
        }

        // 4. Render Status Bar
        let status_content = if let Some(ref msg) = self.status_message {
            format!(" {}", msg)
        } else {
            Self::build_status_bar_content(&self.config)
        };
        let status_p = Paragraph::new(status_content).style(
            Style::default()
                .bg(Color::Blue)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        );
        f.render_widget(status_p, status_area);

        // 5. Render Help Overlay if visible
        if self.help_visible {
            let help_rect = centered_rect(60, 24, size);
            let help_lines = Self::build_shortcut_help_lines(&self.config);
            let help_block = Block::default()
                .borders(Borders::ALL)
                .title(" Shortcuts Help ")
                .style(Style::default().bg(Color::Black).fg(Color::White));
            let help_p = Paragraph::new(
                help_lines
                    .into_iter()
                    .map(Line::from)
                    .collect::<Vec<Line>>(),
            )
            .block(help_block);
            f.render_widget(Clear, help_rect);
            f.render_widget(help_p, help_rect);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_plugin_ids_list() {
        assert_eq!(
            VimaiApp::builtin_plugin_ids(),
            vec![
                "explorer",
                "search",
                "file_search",
                "git",
                "layout",
                "command_palette"
            ]
        );
    }

    #[test]
    fn resolve_startup_commands_test() {
        let mut map = HashMap::new();
        map.insert(PRIMARY_PANE_ID, "hx".to_string());
        map.insert(SECONDARY_PANE_ID, "git status".to_string());
        let (p, s) = VimaiApp::resolve_startup_commands("nvim", "htop", &map);
        assert_eq!(p, "hx");
        assert_eq!(s, "git status");
    }

    #[test]
    fn build_focus_targets_test() {
        let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
        assert_eq!(
            targets,
            vec![
                "sidebarNav".to_string(),
                "sidebar".to_string(),
                PRIMARY_PANE_ID.to_string(),
                SECONDARY_PANE_ID.to_string()
            ]
        );
    }

    #[test]
    fn build_sidebar_panel_label_test() {
        assert_eq!(VimaiApp::build_sidebar_panel_label("nav", true), " * NAV ");
        assert_eq!(
            VimaiApp::build_sidebar_panel_label("explorer", false),
            "   EXPLORER "
        );
        assert_eq!(
            VimaiApp::build_sidebar_panel_label("nav-explorer", true),
            " * NAV-EXPLORER "
        );
        assert_eq!(
            VimaiApp::build_sidebar_panel_label("nav-search", false),
            "   NAV-SEARCH "
        );
        assert_eq!(
            VimaiApp::build_sidebar_panel_label("nav-git", true),
            " * NAV-GIT "
        );
    }

    #[test]
    fn build_nav_sidebar_label_test() {
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("explorer", true),
            " * NAV-EXPLORER "
        );
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("search", false),
            "   NAV-SEARCH "
        );
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("git", true),
            " * NAV-GIT "
        );
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("file_search", false),
            "   NAV-FILE-SEARCH "
        );
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("command_palette", true),
            " * NAV-COMMAND-PALETTE "
        );
        assert_eq!(
            VimaiApp::build_nav_sidebar_label("", true),
            " * NAV "
        );
    }

    #[test]
    fn compute_body_layout_proportions() {
        let area = Rect::new(0, 0, 100, 40);
        let (icons, nav, panes) = VimaiApp::compute_body_layout(area);
        assert_eq!(icons.width, 5);
        assert_eq!(nav.width, 15);
        assert_eq!(panes.width, 80);
    }

    #[test]
    fn build_pane_label_test() {
        assert_eq!(
            VimaiApp::build_pane_label(PRIMARY_PANE_ID, false),
            "   EDITOR "
        );
        assert_eq!(
            VimaiApp::build_pane_label(PRIMARY_PANE_ID, true),
            " * EDITOR "
        );
        assert_eq!(
            VimaiApp::build_pane_label(SECONDARY_PANE_ID, false),
            "   TERMINAL "
        );
        assert_eq!(
            VimaiApp::build_pane_label(SECONDARY_PANE_ID, true),
            " * TERMINAL "
        );
        assert_eq!(VimaiApp::build_pane_label(5, false), "   PANE 5 ");
        assert_eq!(VimaiApp::build_pane_label(5, true), " * PANE 5 ");
    }

    #[test]
    fn remove_folder_from_workspace_test() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert_eq!(app.workspace_roots.len(), 1);

        // Attempting to remove single root should fail gracefully
        app.remove_folder_from_workspace(None);
        assert_eq!(app.workspace_roots.len(), 1);
        assert_eq!(
            app.status_message.as_deref(),
            Some("Workspace must contain at least one folder")
        );

        // Add second root
        let dir2 = tempfile::tempdir().unwrap();
        let new_roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
        app.workspace_roots = new_roots.clone();
        app.sidebar_host.notify_roots_changed(&new_roots);
        assert_eq!(app.workspace_roots.len(), 2);

        // Remove second root by path
        app.remove_folder_from_workspace(Some(dir2.path()));
        assert_eq!(app.workspace_roots.len(), 1);
        assert_eq!(app.workspace_roots[0], dir.path());
        assert!(app.status_message.as_ref().unwrap().starts_with("Removed '"));
    }
}
