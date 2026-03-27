use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::layout::LayoutNode;

pub const STATUS_HEIGHT: u16 = 1;
pub const STATE_FILE_NAME: &str = ".vimai-state.json";

pub type PaneId = u32;

#[allow(dead_code)]
pub type WindowId = PaneId;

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
    #[serde(
        default = "default_sidebar_view_id",
        alias = "sidebar_view",
        deserialize_with = "deserialize_sidebar_view_id"
    )]
    pub sidebar_active_view: String,
    #[serde(default)]
    pub sidebar_extension_state: std::collections::BTreeMap<String, serde_json::Value>,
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
            sidebar_active_view: default_sidebar_view_id(),
            sidebar_extension_state: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub focused: PaneId,
    pub next_pane_id: PaneId,
}

impl AppState {
    pub fn new(persisted: PersistedState, cwd: &Path) -> Self {
        let _ = cwd;
        Self {
            focused: persisted.focused,
            next_pane_id: persisted.next_pane_id.max(1),
        }
    }

    pub fn to_persisted(
        &self,
        layout: LayoutNode,
        pane_commands: std::collections::BTreeMap<PaneId, String>,
        sidebar_active_view: String,
        sidebar_extension_state: std::collections::BTreeMap<String, serde_json::Value>,
    ) -> PersistedState {
        PersistedState {
            next_pane_id: self.next_pane_id,
            explorer_root: None,
            focused: self.focused,
            layout: Some(layout),
            pane_commands,
            explorer_expanded: std::collections::BTreeSet::new(),
            sidebar_active_view,
            sidebar_extension_state,
        }
    }
}

fn default_sidebar_view_id() -> String {
    String::new()
}

fn deserialize_sidebar_view_id<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    let normalized = value.trim().to_ascii_lowercase();
    Ok(if normalized.is_empty() {
        default_sidebar_view_id()
    } else {
        normalized
    })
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
            String::new(),
            std::collections::BTreeMap::new(),
        );
        assert_eq!(persisted.focused, 9);
        assert!(persisted.layout.is_some());
    }

    #[test]
    fn default_sidebar_view_id_is_empty() {
        assert_eq!(default_sidebar_view_id(), "");
    }

    #[test]
    fn deserialize_sidebar_view_id_normalizes() {
        use serde_json::json;
        let cases = [
            (json!("AICODER"), "aicoder"),
            (json!("  "), ""),
            (json!("Explorer"), "explorer"),
        ];
        for (input, expected) in cases {
            let deserialized: String = deserialize_sidebar_view_id(input).unwrap();
            assert_eq!(deserialized, expected);
        }
    }
}
