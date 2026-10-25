use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::layout::LayoutNode;

pub const STATE_FILE_NAME: &str = ".vimai-state.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PersistedState {
    #[serde(default)]
    pub layout: Option<LayoutNode>,
    #[serde(default)]
    pub panes: HashMap<u32, String>,
    #[serde(default)]
    pub focused: Option<u32>,
    #[serde(default)]
    pub active_view: Option<String>,
    #[serde(default)]
    pub workspace_roots: Vec<PathBuf>,
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default)]
    pub sidebar_width_percent: Option<u16>,
}

pub fn state_file_path(cwd: &Path) -> PathBuf {
    cwd.join(STATE_FILE_NAME)
}

pub fn save_state(cwd: &Path, state: &PersistedState) -> Result<()> {
    let path = state_file_path(cwd);
    let json = serde_json::to_string_pretty(state)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn load_state(cwd: &Path) -> Result<PersistedState> {
    let path = state_file_path(cwd);
    if !path.exists() {
        return Ok(PersistedState::default());
    }
    let content = fs::read_to_string(path)?;
    let state = serde_json::from_str(&content)?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn save_and_load_state() {
        let dir = tempdir().unwrap();
        let path = dir.path();
        let mut state = PersistedState::default();
        state.panes.insert(3, "vim".to_string());
        state.focused = Some(3);
        state.active_view = Some("explorer".to_string());

        save_state(path, &state).unwrap();
        let loaded = load_state(path).unwrap();

        assert_eq!(loaded.panes.get(&3).map(|s| s.as_str()), Some("vim"));
        assert_eq!(loaded.focused, Some(3));
        assert_eq!(loaded.active_view.as_deref(), Some("explorer"));
    }
}

