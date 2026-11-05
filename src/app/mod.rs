pub mod commands;
pub mod editor;
pub mod key_events;
pub mod labels;
pub mod panes;
pub mod popups;
pub mod render;
pub mod types;


use anyhow::Result;
use std::{
    collections::HashMap,
    path::Path,
};

use crate::config::ConfigManager;
use crate::layout::{LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO};
use crate::plugins::SidebarHost;
use crate::session::SessionManager;
use crate::state::load_state;

pub use panes::TabClickAction;
pub use types::{
    OpenFilePopup, OpenFolderPopup, RenamePopup, VimaiApp, ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID,
    SECONDARY_PANE_ID,
};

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
            next_pane_id: 4,
            workspace_roots: if persisted.workspace_roots.is_empty() {
                vec![cwd.to_path_buf()]
            } else {
                persisted.workspace_roots
            },
            workspace_name: persisted.workspace_name.clone(),
            open_folder_popup: OpenFolderPopup::default(),
            open_file_popup: OpenFilePopup::default(),
            rename_popup: RenamePopup::default(),
            pending_chord: None,
            active_file: None,
            file_watcher: crate::watcher::FileWatcher::new(),
            pending_editor_reload: false,
            editing_file_override: None,
            terminal_editing_file: false,
            terminal_editing_override: None,
            sidebar_scroll_offset: 0,
            sidebar_scrollbar_dragging: false,
            sidebar_width_percent: persisted.sidebar_width_percent.unwrap_or(20),
        };

        // Restore saved workspace name into the explorer header
        if let Some(ref name) = persisted.workspace_name {
            app.sidebar_host.notify_workspace_name(Some(name.clone()));
        }

        app.spawn_initial_panes(&persisted.panes)?;
        Ok(app)
    }

    pub fn current_git_branch(&self) -> String {
        self.sidebar_host
            .current_branch()
            .unwrap_or_else(|| crate::plugins::git::query_current_branch(&self.cwd))
    }

    pub fn window_title(&self) -> String {
        let branch = self.current_git_branch();
        if branch.is_empty() {
            "VIMAI".to_string()
        } else {
            format!("VIMAI - {}", branch)
        }
    }
}

