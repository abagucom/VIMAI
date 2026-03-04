use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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
    pub compact_mode: bool,
    #[serde(default)]
    pub focused: PaneId,
    #[serde(default)]
    pub layout: Option<LayoutNode>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            next_pane_id: 4,
            explorer_root: None,
            compact_mode: false,
            focused: 1,
            layout: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub focused: PaneId,
    pub explorer_root: PathBuf,
    pub compact_mode: bool,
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
            compact_mode: persisted.compact_mode,
            next_pane_id: persisted.next_pane_id.max(1),
        }
    }

    pub fn to_persisted(&self, layout: LayoutNode) -> PersistedState {
        PersistedState {
            next_pane_id: self.next_pane_id,
            explorer_root: Some(self.explorer_root.to_string_lossy().to_string()),
            compact_mode: self.compact_mode,
            focused: self.focused,
            layout: Some(layout),
        }
    }

    pub fn toggle_compact_mode(&mut self) {
        self.compact_mode = !self.compact_mode;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_seed_values() {
        let state = AppState::new(PersistedState::default(), Path::new("."));
        assert_eq!(state.focused, 1);
        assert_eq!(state.next_pane_id, 4);
    }

    #[test]
    fn compact_mode_toggles() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        assert!(!state.compact_mode);
        state.toggle_compact_mode();
        assert!(state.compact_mode);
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
    fn to_persisted_keeps_focus_and_compact() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.focused = 9;
        state.compact_mode = true;
        let persisted = state.to_persisted(LayoutNode::Leaf { pane_id: 9 });
        assert_eq!(persisted.focused, 9);
        assert!(persisted.compact_mode);
        assert!(persisted.layout.is_some());
    }
}
