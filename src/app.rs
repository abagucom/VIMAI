use anyhow::Result;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};
use std::{
    collections::HashMap,
    env,
    fs,
    path::{Path, PathBuf},
    process::Command,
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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenFolderPopup {
    pub is_visible: bool,
    pub input: String,
    pub selected_index: usize,
    pub suggestions: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenamePopup {
    pub is_visible: bool,
    pub target_path: PathBuf,
    pub is_dir: bool,
    pub input: String,
}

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
    pub open_folder_popup: OpenFolderPopup,
    pub rename_popup: RenamePopup,
    pub active_file: Option<PathBuf>,
    pub editing_file_override: Option<bool>,
    pub terminal_editing_file: bool,
    pub terminal_editing_override: Option<bool>,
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
            .unwrap_or_else(|| "sidebar".to_string());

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
            open_folder_popup: OpenFolderPopup::default(),
            rename_popup: RenamePopup::default(),
            active_file: None,
            editing_file_override: None,
            terminal_editing_file: false,
            terminal_editing_override: None,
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
            format!("  ctrl+w / {}+w   : close pane", base),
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
            "  ctrl+o          : open folder in new window".to_string(),
            "  ctrl+n          : new tab in editor".to_string(),
            "  ctrl+s          : save file in editor".to_string(),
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
                Constraint::Percentage(20),
                Constraint::Percentage(75),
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
            if active_id == PRIMARY_PANE_ID {
                self.active_file = None;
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
        self.active_file = Some(path.to_path_buf());
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn new_file_in_editor(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = "\x1b:tabnew\r";
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.active_file = Some(PathBuf::from("Untitled"));
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn save_file_in_editor(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = "\x1b:w ";
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.focused = target_pane.to_string();
    }

    pub fn save_file_as_in_editor(&mut self, path: &Path) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = format!("\x1b:w {}\r", path.display());
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.active_file = Some(path.to_path_buf());
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn is_editing_file(&self) -> bool {
        if let Some(override_val) = self.editing_file_override {
            return override_val;
        }
        if self.active_file.is_some() {
            return true;
        }
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            let contents = session.terminal.screen().contents();
            if !contents.trim().is_empty()
                && !contents.contains("VIM - Vi IMproved")
                && !contents.contains("version ")
                && !contents.contains("Bram Moolenaar")
            {
                return true;
            }
        }
        false
    }

    pub fn set_editing_file(&mut self, is_editing: bool) {
        self.editing_file_override = Some(is_editing);
        if is_editing {
            if self.active_file.is_none() {
                self.active_file = Some(PathBuf::from("Untitled"));
            }
        } else {
            self.active_file = None;
        }
    }

    pub fn is_terminal_editing_file(&self) -> bool {
        if let Some(override_val) = self.terminal_editing_override {
            return override_val;
        }
        if self.terminal_editing_file {
            return true;
        }
        if let Some(session) = self.panes.get(&SECONDARY_PANE_ID) {
            if let Some(pid) = session.child.process_id() {
                if Self::has_child_editor_process(pid) {
                    return true;
                }
            }
        }
        false
    }

    pub fn set_terminal_editing_file(&mut self, is_editing: bool) {
        self.terminal_editing_override = Some(is_editing);
        self.terminal_editing_file = is_editing;
    }

    #[cfg(target_os = "linux")]
    fn has_child_editor_process(pid: u32) -> bool {
        let children_path = format!("/proc/{}/task/{}/children", pid, pid);
        if let Ok(content) = fs::read_to_string(&children_path) {
            let child_pids: Vec<u32> = content
                .split_whitespace()
                .filter_map(|s| s.parse::<u32>().ok())
                .collect();
            for cpid in child_pids {
                let comm_path = format!("/proc/{}/comm", cpid);
                if let Ok(comm) = fs::read_to_string(&comm_path) {
                    let comm_clean = comm.trim().to_lowercase();
                    if matches!(
                        comm_clean.as_str(),
                        "vim"
                            | "vi"
                            | "nvim"
                            | "nano"
                            | "pico"
                            | "emacs"
                            | "helix"
                            | "hx"
                            | "micro"
                            | "ed"
                            | "less"
                            | "more"
                    ) {
                        return true;
                    }
                }
                if Self::has_child_editor_process(cpid) {
                    return true;
                }
            }
        }
        false
    }

    #[cfg(not(target_os = "linux"))]
    fn has_child_editor_process(_pid: u32) -> bool {
        false
    }

    pub fn show_open_folder_popup(&mut self) {
        let suggestions = self.scan_folder_suggestions();
        self.open_folder_popup = OpenFolderPopup {
            is_visible: true,
            input: String::new(),
            selected_index: 0,
            suggestions,
        };
    }

    pub fn close_open_folder_popup(&mut self) {
        self.open_folder_popup.is_visible = false;
        self.open_folder_popup.input.clear();
    }

    pub fn scan_folder_suggestions(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for root in &self.workspace_roots {
            if !dirs.contains(root) {
                dirs.push(root.clone());
            }
        }
        if let Ok(entries) = fs::read_dir(&self.cwd) {
            for entry in entries.flatten() {
                if let Ok(ft) = entry.file_type() {
                    if ft.is_dir() {
                        let path = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.starts_with('.') && !dirs.contains(&path) {
                            dirs.push(path);
                        }
                    }
                }
            }
        }
        dirs
    }

    pub fn confirm_open_folder_popup(&mut self) {
        let target = if !self.open_folder_popup.input.trim().is_empty() {
            let input_path = PathBuf::from(self.open_folder_popup.input.trim());
            if input_path.is_absolute() {
                input_path
            } else {
                self.cwd.join(input_path)
            }
        } else if let Some(suggested) = self
            .open_folder_popup
            .suggestions
            .get(self.open_folder_popup.selected_index)
        {
            suggested.clone()
        } else {
            self.cwd.clone()
        };

        self.close_open_folder_popup();
        self.open_folder_in_new_window(&target);
    }

    pub fn open_folder_in_new_window(&mut self, folder: &Path) {
        let current_exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("vimai"));
        let folder_path = if folder.exists() {
            folder.to_path_buf()
        } else {
            let _ = fs::create_dir_all(folder);
            folder.to_path_buf()
        };

        let display_name = folder_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| folder_path.to_string_lossy().to_string());

        let mut spawned = false;
        let terms = [
            ("x-terminal-emulator", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("gnome-terminal", vec!["--", current_exe.to_str().unwrap_or("vimai")]),
            ("ptyxis", vec!["--", current_exe.to_str().unwrap_or("vimai")]),
            ("alacritty", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("kitty", vec![current_exe.to_str().unwrap_or("vimai")]),
            ("konsole", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("wezterm", vec!["start", "--", current_exe.to_str().unwrap_or("vimai")]),
            ("xterm", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
        ];

        for (term, args) in terms {
            if Command::new(term)
                .args(&args)
                .current_dir(&folder_path)
                .spawn()
                .is_ok()
            {
                spawned = true;
                break;
            }
        }

        if !spawned {
            let _ = Command::new(&current_exe)
                .current_dir(&folder_path)
                .spawn();
        }

        self.status_message = Some(format!("Opened '{}' in new window", display_name));
    }

    pub fn show_rename_popup(&mut self, target: Option<PathBuf>, is_dir_hint: Option<bool>) {
        let (resolved_target, is_dir) = if let Some(hint) = is_dir_hint {
            if hint {
                // Rename folder requested
                let path = if let Some(p) = target {
                    p
                } else if self.focused == "sidebar" {
                    if let Some(p) = self
                        .sidebar_host
                        .get_active_view()
                        .and_then(|v| v.get_selected_path())
                    {
                        if p.is_dir() {
                            p
                        } else {
                            p.parent().unwrap_or(&self.cwd).to_path_buf()
                        }
                    } else if let Some(ref active) = self.active_file {
                        active.parent().unwrap_or(&self.cwd).to_path_buf()
                    } else {
                        self.workspace_roots
                            .first()
                            .cloned()
                            .unwrap_or_else(|| self.cwd.clone())
                    }
                } else if let Some(ref active) = self.active_file {
                    active.parent().unwrap_or(&self.cwd).to_path_buf()
                } else {
                    self.workspace_roots
                        .first()
                        .cloned()
                        .unwrap_or_else(|| self.cwd.clone())
                };
                (path, true)
            } else {
                // Rename file requested
                let path = if let Some(p) = target {
                    p
                } else if self.focused == "sidebar" {
                    if let Some(p) = self
                        .sidebar_host
                        .get_active_view()
                        .and_then(|v| v.get_selected_path())
                    {
                        if !p.is_dir() {
                            p
                        } else if let Some(ref active) = self.active_file {
                            active.clone()
                        } else {
                            self.find_first_workspace_file().unwrap_or(p)
                        }
                    } else if let Some(ref active) = self.active_file {
                        active.clone()
                    } else {
                        self.find_first_workspace_file()
                            .unwrap_or_else(|| self.cwd.clone())
                    }
                } else if let Some(ref active) = self.active_file {
                    active.clone()
                } else {
                    self.find_first_workspace_file()
                        .unwrap_or_else(|| self.cwd.clone())
                };
                (path, false)
            }
        } else {
            // No hint (e.g. F2 pressed)
            let path = if let Some(p) = target {
                p
            } else if self.focused == "sidebar" {
                if let Some(p) = self
                    .sidebar_host
                    .get_active_view()
                    .and_then(|v| v.get_selected_path())
                {
                    p
                } else if let Some(ref active) = self.active_file {
                    active.clone()
                } else {
                    self.find_first_workspace_file()
                        .unwrap_or_else(|| self.cwd.clone())
                }
            } else if let Some(ref active) = self.active_file {
                active.clone()
            } else {
                self.find_first_workspace_file()
                    .unwrap_or_else(|| self.cwd.clone())
            };
            let is_d = path.is_dir();
            (path, is_d)
        };

        let initial_name = resolved_target
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        self.rename_popup = RenamePopup {
            is_visible: true,
            target_path: resolved_target,
            is_dir,
            input: initial_name,
        };
    }

    pub fn close_rename_popup(&mut self) {
        self.rename_popup.is_visible = false;
        self.rename_popup.input.clear();
    }

    pub fn confirm_rename_popup(&mut self) {
        let new_name = self.rename_popup.input.trim().to_string();
        let old_path = self.rename_popup.target_path.clone();
        let is_dir = self.rename_popup.is_dir;
        self.close_rename_popup();

        if new_name.is_empty() {
            return;
        }

        let old_name = old_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        if new_name == old_name {
            return;
        }

        let parent = old_path.parent().unwrap_or(&self.cwd);
        let new_path = parent.join(&new_name);

        if let Some(new_parent) = new_path.parent() {
            let _ = fs::create_dir_all(new_parent);
        }

        if let Err(err) = fs::rename(&old_path, &new_path) {
            self.status_message = Some(format!("Failed to rename '{}': {}", old_name, err));
            return;
        }

        // Update active_file if renamed
        if let Some(ref active) = self.active_file {
            if active == &old_path {
                self.active_file = Some(new_path.clone());
                if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                    let cmd = format!(":file {}\r:w\r", new_path.display());
                    let _ = session.write_bytes(cmd.as_bytes());
                }
            } else if active.starts_with(&old_path) {
                if let Ok(suffix) = active.strip_prefix(&old_path) {
                    let updated = new_path.join(suffix);
                    self.active_file = Some(updated.clone());
                    if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                        let cmd = format!(":file {}\r:w\r", updated.display());
                        let _ = session.write_bytes(cmd.as_bytes());
                    }
                }
            }
        }

        // Update workspace_roots if renamed
        for root in &mut self.workspace_roots {
            if root == &old_path {
                *root = new_path.clone();
            }
        }

        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
        let item_type = if is_dir { "folder" } else { "file" };
        self.status_message = Some(format!("Renamed {} '{}' to '{}'", item_type, old_name, new_name));
    }

    fn find_first_workspace_file(&self) -> Option<PathBuf> {
        for root in &self.workspace_roots {
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    if let Ok(ft) = entry.file_type() {
                        if ft.is_file() {
                            return Some(entry.path());
                        }
                    }
                }
            }
        }
        None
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
            SidebarCommand::OpenFolderInNewWindow(folder) => {
                if let Some(path) = folder {
                    self.open_folder_in_new_window(&path);
                } else {
                    self.show_open_folder_popup();
                }
            }
            SidebarCommand::RemoveExternal => {
                self.remove_folder_from_workspace(None);
            }
            SidebarCommand::RemoveFolderFromWorkspace(target) => {
                let actual_target = target.or_else(|| {
                    self.sidebar_host
                        .get_plugin("explorer")
                        .and_then(|p| p.get_selected_path())
                });
                self.remove_folder_from_workspace(actual_target.as_deref());
            }
            SidebarCommand::SplitVertical => self.split_active_pane(SplitDirection::Vertical),
            SidebarCommand::SplitHorizontal => self.split_active_pane(SplitDirection::Horizontal),
            SidebarCommand::ClosePane => self.close_focused_pane(),
            SidebarCommand::NewTab => self.add_new_tab(),
            SidebarCommand::NewFileTab => self.new_file_in_editor(),
            SidebarCommand::SaveFile => self.save_file_in_editor(),
            SidebarCommand::SaveFileAs(target) => self.save_file_as_in_editor(&target),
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
            SidebarCommand::RenameFile(target) => {
                self.show_rename_popup(target, Some(false));
            }
            SidebarCommand::RenameFolder(target) => {
                self.show_rename_popup(target, Some(true));
            }
            SidebarCommand::CreateFile => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("create-file")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::CreateFolder => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("create-dir")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::DeleteSelected => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("delete")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::RestoreDeleted => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("restore")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
        }
    }

    pub fn handle_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        // 0. Modal Dialogs: Open Folder in New Window Popup
        if self.open_folder_popup.is_visible {
            match code {
                KeyCode::Esc => {
                    self.close_open_folder_popup();
                    return;
                }
                KeyCode::Enter => {
                    self.confirm_open_folder_popup();
                    return;
                }
                KeyCode::Backspace => {
                    self.open_folder_popup.input.pop();
                    return;
                }
                KeyCode::Up => {
                    if self.open_folder_popup.selected_index > 0 {
                        self.open_folder_popup.selected_index -= 1;
                    }
                    return;
                }
                KeyCode::Down => {
                    if !self.open_folder_popup.suggestions.is_empty()
                        && self.open_folder_popup.selected_index + 1
                            < self.open_folder_popup.suggestions.len()
                    {
                        self.open_folder_popup.selected_index += 1;
                    }
                    return;
                }
                KeyCode::Tab => {
                    if let Some(s) = self
                        .open_folder_popup
                        .suggestions
                        .get(self.open_folder_popup.selected_index)
                    {
                        self.open_folder_popup.input = s.display().to_string();
                    }
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.open_folder_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

        // Rename Popup
        if self.rename_popup.is_visible {
            match code {
                KeyCode::Esc => {
                    self.close_rename_popup();
                    return;
                }
                KeyCode::Enter => {
                    self.confirm_rename_popup();
                    return;
                }
                KeyCode::Backspace => {
                    self.rename_popup.input.pop();
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.rename_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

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
            self.show_open_folder_popup();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.new_file) {
            self.new_file_in_editor();
            return;
        }

        if matches_any_binding(code, modifiers, &self.config.shortcuts.save_file) {
            self.save_file_in_editor();
            return;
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
            return;
        }

        // Numeric palette shortcuts (alt+shift+1 .. alt+shift+9)
        if modifiers.contains(KeyModifiers::ALT) && modifiers.contains(KeyModifiers::SHIFT) {
            if let KeyCode::Char(c) = code {
                if ('1'..='9').contains(&c) {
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

            // Right arrow on editor moves to terminal if not editing a file:
            if pane_id == PRIMARY_PANE_ID && modifiers.is_empty() && code == KeyCode::Right {
                if !self.is_editing_file() {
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
            }

            // Left arrow on terminal moves to editor if not editing a file (and vice versa):
            if pane_id == SECONDARY_PANE_ID && modifiers.is_empty() && code == KeyCode::Left {
                if !self.is_terminal_editing_file() {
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

        // Body split: ICONS (5%), NAV (20%), Panes (75%)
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

        // 6. Render Open Folder Popup if visible
        if self.open_folder_popup.is_visible {
            let popup_rect = centered_rect(70, 16, size);
            let mut popup_lines = Vec::new();
            popup_lines.push(Line::from(vec![
                Span::styled(
                    " Enter folder path to open in a new window: ",
                    Style::default().add_modifier(Modifier::BOLD),
                ),
            ]));
            popup_lines.push(Line::from(vec![
                Span::raw(" > "),
                Span::styled(
                    &self.open_folder_popup.input,
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::styled("_", Style::default().fg(Color::Gray)),
            ]));
            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " Suggestions (Up/Down to navigate, Tab to select):",
                Style::default().fg(Color::Cyan),
            )));

            for (idx, suggestion) in self.open_folder_popup.suggestions.iter().take(8).enumerate() {
                let is_selected = idx == self.open_folder_popup.selected_index;
                let marker = if is_selected { "> " } else { "  " };
                let style = if is_selected {
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                popup_lines.push(Line::from(vec![
                    Span::raw(marker),
                    Span::styled(format!("📁 {}", suggestion.display()), style),
                ]));
            }

            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Open in New Window | Esc: Cancel | Tab: Complete]",
                Style::default().fg(Color::DarkGray),
            )));

            let popup_block = Block::default()
                .borders(Borders::ALL)
                .title(" Open Folder (New Window) ")
                .border_style(Style::default().fg(Color::Cyan))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
        }

        // 7. Render Rename Popup if visible
        if self.rename_popup.is_visible {
            let popup_rect = centered_rect(65, 10, size);
            let title = if self.rename_popup.is_dir {
                " Rename Folder "
            } else {
                " Rename File "
            };
            let mut popup_lines = Vec::new();
            popup_lines.push(Line::from(vec![
                Span::styled(
                    format!(" Current path: {}", self.rename_popup.target_path.display()),
                    Style::default().fg(Color::Cyan),
                ),
            ]));
            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(vec![
                Span::styled(
                    " Enter new name: ",
                    Style::default().add_modifier(Modifier::BOLD),
                ),
            ]));
            popup_lines.push(Line::from(vec![
                Span::raw(" > "),
                Span::styled(
                    &self.rename_popup.input,
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::styled("_", Style::default().fg(Color::Gray)),
            ]));
            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Rename | Esc: Cancel]",
                Style::default().fg(Color::DarkGray),
            )));

            let popup_block = Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(Color::Yellow))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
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
        assert_eq!(nav.width, 20);
        assert_eq!(panes.width, 75);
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

    #[test]
    fn default_focused_pane_is_nav_explorer() {
        let dir = tempfile::tempdir().unwrap();
        let app = VimaiApp::new(dir.path()).unwrap();
        assert_eq!(app.focused, "sidebar");
        assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
        let label = VimaiApp::build_nav_sidebar_label(
            app.sidebar_host.get_active_view_id(),
            app.focused == "sidebar",
        );
        assert_eq!(label, " * NAV-EXPLORER ");
    }

    #[test]
    fn ctrl_w_closes_focused_pane() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert_eq!(app.panes.len(), 2);
        // Focus pane 4
        app.focused = SECONDARY_PANE_ID.to_string();
        // Send Ctrl+W
        app.handle_key_event(KeyCode::Char('w'), KeyModifiers::CONTROL);
        assert_eq!(app.panes.len(), 1);
        assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn ctrl_n_creates_new_tab_in_editor() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert_eq!(app.focused, "sidebar");
        app.handle_key_event(KeyCode::Char('n'), KeyModifiers::CONTROL);
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn ctrl_s_initiates_save_in_editor() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert_eq!(app.focused, "sidebar");
        app.handle_key_event(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn save_file_as_in_editor_targets_editor() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        let save_target = dir.path().join("my_new_file.txt");
        app.save_file_as_in_editor(&save_target);
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn ctrl_o_shows_open_folder_popup() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert!(!app.open_folder_popup.is_visible);
        app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
        assert!(app.open_folder_popup.is_visible);
    }

    #[test]
    fn open_folder_popup_typing_and_esc() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.show_open_folder_popup();
        assert!(app.open_folder_popup.is_visible);

        // Type characters
        app.handle_key_event(KeyCode::Char('s'), KeyModifiers::empty());
        app.handle_key_event(KeyCode::Char('r'), KeyModifiers::empty());
        app.handle_key_event(KeyCode::Char('c'), KeyModifiers::empty());
        assert_eq!(app.open_folder_popup.input, "src");

        // Backspace
        app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
        assert_eq!(app.open_folder_popup.input, "sr");

        // Esc cancels
        app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
        assert!(!app.open_folder_popup.is_visible);
    }

    #[test]
    fn open_folder_popup_confirm_triggers_window_opening() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.show_open_folder_popup();
        app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
        app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
        assert!(!app.open_folder_popup.is_visible);
        assert!(app.status_message.as_ref().unwrap().contains("in new window"));
    }

    #[test]
    fn command_palette_opens_new_window_command() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.apply_sidebar_command(SidebarCommand::OpenFolderInNewWindow(None));
        assert!(app.open_folder_popup.is_visible);
    }

    #[test]
    fn right_arrow_on_editor_moves_to_terminal_when_not_editing() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.focused = PRIMARY_PANE_ID.to_string();
        assert!(!app.is_editing_file());
        app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
        assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    }

    #[test]
    fn right_arrow_on_editor_stays_in_editor_when_editing() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.focused = PRIMARY_PANE_ID.to_string();
        app.set_editing_file(true);
        assert!(app.is_editing_file());
        app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn left_arrow_on_terminal_moves_to_editor_when_not_editing() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.focused = SECONDARY_PANE_ID.to_string();
        assert!(!app.is_terminal_editing_file());
        app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
        assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    }

    #[test]
    fn left_arrow_on_terminal_stays_in_terminal_when_editing() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.focused = SECONDARY_PANE_ID.to_string();
        app.set_terminal_editing_file(true);
        assert!(app.is_terminal_editing_file());
        app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
        assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    }

    #[test]
    fn open_file_updates_editing_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();
        assert!(!app.is_editing_file());
        let file_path = dir.path().join("test.txt");
        app.open_file_in_editor(&file_path, None);
        assert!(app.is_editing_file());
        assert_eq!(app.active_file, Some(file_path));
    }

    #[test]
    fn f2_shows_rename_popup_and_renames_file() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("old_name.txt");
        fs::write(&file_path, "hello world").unwrap();

        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.active_file = Some(file_path.clone());
        assert!(!app.rename_popup.is_visible);

        // Press F2
        app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
        assert!(app.rename_popup.is_visible);
        assert_eq!(app.rename_popup.input, "old_name.txt");
        assert_eq!(app.rename_popup.target_path, file_path);
        assert!(!app.rename_popup.is_dir);

        // Change name to new_name.txt and confirm with Enter
        app.rename_popup.input = "new_name.txt".to_string();
        app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
        assert!(!app.rename_popup.is_visible);

        let new_file_path = dir.path().join("new_name.txt");
        assert!(!file_path.exists());
        assert!(new_file_path.exists());
        assert_eq!(app.active_file, Some(new_file_path));
        assert!(app.status_message.as_ref().unwrap().contains("Renamed file 'old_name.txt' to 'new_name.txt'"));
    }

    #[test]
    fn f2_shows_rename_popup_and_renames_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder_path = dir.path().join("old_folder");
        fs::create_dir(&folder_path).unwrap();

        let mut app = VimaiApp::new(dir.path()).unwrap();
        app.show_rename_popup(Some(folder_path.clone()), Some(true));
        assert!(app.rename_popup.is_visible);
        assert_eq!(app.rename_popup.input, "old_folder");
        assert!(app.rename_popup.is_dir);

        // Change name to new_folder and press Enter
        app.rename_popup.input = "new_folder".to_string();
        app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
        assert!(!app.rename_popup.is_visible);

        let new_folder_path = dir.path().join("new_folder");
        assert!(!folder_path.exists());
        assert!(new_folder_path.exists());
        assert!(app.status_message.as_ref().unwrap().contains("Renamed folder 'old_folder' to 'new_folder'"));
    }

    #[test]
    fn command_palette_rename_commands_trigger_popup() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();

        // RenameFile command from palette
        app.apply_sidebar_command(SidebarCommand::RenameFile(None));
        assert!(app.rename_popup.is_visible);
        assert!(!app.rename_popup.is_dir);

        // Esc cancels
        app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
        assert!(!app.rename_popup.is_visible);

        // RenameFolder command from palette
        app.apply_sidebar_command(SidebarCommand::RenameFolder(None));
        assert!(app.rename_popup.is_visible);
        assert!(app.rename_popup.is_dir);

        app.close_rename_popup();
        assert!(!app.rename_popup.is_visible);
    }

    #[test]
    fn command_palette_file_operations_trigger_explorer_actions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = VimaiApp::new(dir.path()).unwrap();

        // 1. CreateFile from palette
        app.apply_sidebar_command(SidebarCommand::CreateFile);
        assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
        assert_eq!(app.focused, "sidebar");
        let lines = app.sidebar_host.render_active_lines(40);
        assert!(lines.iter().any(|l| l.contains("new file:")));

        // Cancel create mode
        app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
        let lines = app.sidebar_host.render_active_lines(40);
        assert!(!lines.iter().any(|l| l.contains("new file:")));

        // 2. CreateFolder from palette
        app.apply_sidebar_command(SidebarCommand::CreateFolder);
        assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
        let lines = app.sidebar_host.render_active_lines(40);
        assert!(lines.iter().any(|l| l.contains("new dir:")));

        // Type folder name and confirm
        for c in "my_new_dir".chars() {
            app.handle_key_event(KeyCode::Char(c), KeyModifiers::empty());
        }
        app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
        assert!(dir.path().join("my_new_dir").is_dir());

        // 3. DeleteSelected from palette
        let sample_file = dir.path().join("sample.txt");
        fs::write(&sample_file, "content").unwrap();
        if let Some(plugin) = app.sidebar_host.get_plugin_mut("explorer") {
            let exp = plugin;
            exp.on_roots_changed(&[dir.path().to_path_buf()]);
            // Find sample_file in items and select it
            if let Some(pos) = exp.render_lines(40).iter().position(|l| l.contains("sample.txt")) {
                let _ = exp.execute_by_index(pos, &app.config);
            }
        }
        assert!(sample_file.exists());
        app.apply_sidebar_command(SidebarCommand::DeleteSelected);
        assert!(!sample_file.exists());

        // 4. RestoreDeleted from palette
        app.apply_sidebar_command(SidebarCommand::RestoreDeleted);
        assert!(sample_file.exists());
    }
}
