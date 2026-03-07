use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::extensions::search::SidebarView;
use crate::layout::LayoutNode;

pub const STATUS_HEIGHT: u16 = 1;
pub const STATE_FILE_NAME: &str = ".vimai-state.json";

pub type PaneId = u32;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedState {
    #[serde(default)]
    pub next_pane_id: PaneId,
    #[serde(default)]
    pub explorer_root: Option<String>,
    #[serde(default)]
    pub focused: PaneId,
    #[serde(default)]
    pub layout: Option<LayoutNode>,
    #[serde(default)]
    pub pane_commands: std::collections::BTreeMap<PaneId, String>,
    #[serde(default)]
    pub explorer_expanded: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub sidebar_view: SidebarView,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            next_pane_id: 5,
            explorer_root: None,
            focused: 2,
            layout: None,
            pane_commands: std::collections::BTreeMap::new(),
            explorer_expanded: std::collections::BTreeSet::new(),
            sidebar_view: SidebarView::Explorer,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub focused: PaneId,
    pub explorer_root: PathBuf,
    pub next_pane_id: PaneId,
}

impl AppState {
    pub fn new(persisted: PersistedState, cwd: &Path) -> Self {
        Self {
            focused: persisted.focused,
            explorer_root: persisted
                .explorer_root
                .map(PathBuf::from)
                .filter(|path| path.is_dir())
                .unwrap_or_else(|| cwd.to_path_buf()),
            next_pane_id: persisted.next_pane_id.max(1),
        }
    }

    pub fn to_persisted(
        &self,
        layout: LayoutNode,
        pane_commands: std::collections::BTreeMap<PaneId, String>,
        explorer_expanded: std::collections::BTreeSet<String>,
        sidebar_view: SidebarView,
    ) -> PersistedState {
        PersistedState {
            next_pane_id: self.next_pane_id,
            explorer_root: Some(self.explorer_root.to_string_lossy().to_string()),
            focused: self.focused,
            layout: Some(layout),
            pane_commands,
            explorer_expanded,
            sidebar_view,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_seed_values() {
        let state = AppState::new(PersistedState::default(), Path::new("."));
        assert_eq!(state.focused, 2);
        assert_eq!(state.next_pane_id, 5);
    }

    #[test]
    fn persisted_focus_is_restored() {
        let persisted = PersistedState {
            focused: 42,
            ..PersistedState::default()
        };
        let state = AppState::new(persisted, Path::new("."));
        assert_eq!(state.focused, 42);
    }

    #[test]
    fn to_persisted_keeps_focus() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.focused = 9;
        let persisted = state.to_persisted(
            LayoutNode::TabGroup {
                active: 0,
                panes: vec![9],
            },
            std::collections::BTreeMap::new(),
            std::collections::BTreeSet::new(),
            SidebarView::Explorer,
        );
        assert_eq!(persisted.focused, 9);
        assert!(persisted.layout.is_some());
    }
}
