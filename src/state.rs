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
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            left_ratio: DEFAULT_LEFT_RATIO,
            top_ratio: DEFAULT_TOP_RATIO,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub left_ratio: f32,
    pub top_ratio: f32,
    pub focused: FocusedPane,
}

impl AppState {
    pub fn new(persisted: PersistedState) -> Self {
        Self {
            left_ratio: clamp_ratio(persisted.left_ratio),
            top_ratio: clamp_ratio(persisted.top_ratio),
            focused: FocusedPane::Left,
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

    pub fn to_persisted(&self) -> PersistedState {
        PersistedState {
            left_ratio: self.left_ratio,
            top_ratio: self.top_ratio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_cycles_all_panes() {
        let mut state = AppState::new(PersistedState::default());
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
        let mut state = AppState::new(PersistedState::default());
        state.adjust_left_ratio(-10.0);
        state.adjust_top_ratio(10.0);
        assert!(state.left_ratio >= 0.15);
        assert!(state.top_ratio <= 0.85);
    }
}
