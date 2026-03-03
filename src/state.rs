use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::layout::{clamp_ratio, DEFAULT_LEFT_RATIO, DEFAULT_TOP_RATIO};

pub const SPLIT_STEP: f32 = 0.02;
pub const STATUS_HEIGHT: u16 = 1;
pub const STATE_FILE_NAME: &str = ".vimai-state.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedPane {
    Left,
    RightTop,
    RightBottom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedState {
    pub left_ratio: f32,
    pub top_ratio: f32,
    #[serde(default)]
    pub explorer_root: Option<String>,
    #[serde(default = "default_true")]
    pub show_left: bool,
    #[serde(default = "default_true")]
    pub show_right_top: bool,
    #[serde(default = "default_true")]
    pub show_right_bottom: bool,
    #[serde(default)]
    pub left_tabs: Option<PersistedPaneTabs>,
    #[serde(default)]
    pub right_top_tabs: Option<PersistedPaneTabs>,
    #[serde(default)]
    pub right_bottom_tabs: Option<PersistedPaneTabs>,
    #[serde(default)]
    pub compact_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedPaneTabs {
    pub active: usize,
    pub commands: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            left_ratio: DEFAULT_LEFT_RATIO,
            top_ratio: DEFAULT_TOP_RATIO,
            explorer_root: None,
            show_left: true,
            show_right_top: true,
            show_right_bottom: true,
            left_tabs: None,
            right_top_tabs: None,
            right_bottom_tabs: None,
            compact_mode: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub left_ratio: f32,
    pub top_ratio: f32,
    pub focused: FocusedPane,
    pub explorer_root: PathBuf,
    pub show_left: bool,
    pub show_right_top: bool,
    pub show_right_bottom: bool,
    pub compact_mode: bool,
}

impl AppState {
    pub fn new(persisted: PersistedState, cwd: &Path) -> Self {
        Self {
            left_ratio: clamp_ratio(persisted.left_ratio),
            top_ratio: clamp_ratio(persisted.top_ratio),
            focused: FocusedPane::Left,
            explorer_root: persisted
                .explorer_root
                .map(PathBuf::from)
                .filter(|path| path.is_dir())
                .unwrap_or_else(|| cwd.to_path_buf()),
            show_left: persisted.show_left,
            show_right_top: persisted.show_right_top,
            show_right_bottom: persisted.show_right_bottom,
            compact_mode: persisted.compact_mode,
        }
    }

    pub fn cycle_focus(&mut self) {
        self.focused = match self.focused {
            FocusedPane::Left => FocusedPane::RightTop,
            FocusedPane::RightTop => FocusedPane::RightBottom,
            FocusedPane::RightBottom => FocusedPane::Left,
        };
    }

    pub fn adjust_left_ratio(&mut self, delta: f32) {
        self.left_ratio = clamp_ratio(self.left_ratio + delta);
    }

    pub fn adjust_top_ratio(&mut self, delta: f32) {
        self.top_ratio = clamp_ratio(self.top_ratio + delta);
    }

    pub fn reset_layout(&mut self) {
        self.left_ratio = DEFAULT_LEFT_RATIO;
        self.top_ratio = DEFAULT_TOP_RATIO;
    }

    pub fn to_persisted(&self) -> PersistedState {
        PersistedState {
            left_ratio: self.left_ratio,
            top_ratio: self.top_ratio,
            explorer_root: Some(self.explorer_root.to_string_lossy().to_string()),
            show_left: self.show_left,
            show_right_top: self.show_right_top,
            show_right_bottom: self.show_right_bottom,
            left_tabs: None,
            right_top_tabs: None,
            right_bottom_tabs: None,
            compact_mode: self.compact_mode,
        }
    }

    pub fn toggle_compact_mode(&mut self) {
        self.compact_mode = !self.compact_mode;
    }

    pub fn is_visible(&self, pane: FocusedPane) -> bool {
        match pane {
            FocusedPane::Left => self.show_left,
            FocusedPane::RightTop => self.show_right_top,
            FocusedPane::RightBottom => self.show_right_bottom,
        }
    }

    pub fn set_visible(&mut self, pane: FocusedPane, visible: bool) {
        match pane {
            FocusedPane::Left => self.show_left = visible,
            FocusedPane::RightTop => self.show_right_top = visible,
            FocusedPane::RightBottom => self.show_right_bottom = visible,
        }
        self.ensure_focus_visible();
    }

    pub fn ensure_focus_visible(&mut self) {
        if self.is_visible(self.focused) {
            return;
        }
        self.focused = self
            .all_panes()
            .into_iter()
            .find(|pane| self.is_visible(*pane))
            .unwrap_or(FocusedPane::Left);
    }

    pub fn all_panes(&self) -> [FocusedPane; 3] {
        [
            FocusedPane::Left,
            FocusedPane::RightTop,
            FocusedPane::RightBottom,
        ]
    }

    pub fn first_hidden_pane(&self) -> Option<FocusedPane> {
        self.all_panes()
            .into_iter()
            .find(|pane| !self.is_visible(*pane))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_cycles_all_panes() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        assert_eq!(state.focused, FocusedPane::Left);
        state.cycle_focus();
        assert_eq!(state.focused, FocusedPane::RightTop);
        state.cycle_focus();
        assert_eq!(state.focused, FocusedPane::RightBottom);
        state.cycle_focus();
        assert_eq!(state.focused, FocusedPane::Left);
    }

    #[test]
    fn split_adjustments_clamp() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.adjust_left_ratio(-10.0);
        state.adjust_top_ratio(10.0);
        assert!(state.left_ratio >= 0.15);
        assert!(state.top_ratio <= 0.85);
    }

    #[test]
    fn reset_layout_restores_defaults() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.adjust_left_ratio(0.2);
        state.adjust_top_ratio(-0.2);
        state.reset_layout();
        assert_eq!(state.left_ratio, DEFAULT_LEFT_RATIO);
        assert_eq!(state.top_ratio, DEFAULT_TOP_RATIO);
    }

    #[test]
    fn hiding_focused_pane_moves_focus() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.focused = FocusedPane::Left;
        state.set_visible(FocusedPane::Left, false);
        assert_ne!(state.focused, FocusedPane::Left);
    }

    #[test]
    fn compact_mode_toggles() {
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        assert!(!state.compact_mode);
        state.toggle_compact_mode();
        assert!(state.compact_mode);
    }
}
