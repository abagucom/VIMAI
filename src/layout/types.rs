use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};

pub const DEFAULT_SPLIT_RATIO: f32 = 0.60;
pub const MIN_RATIO: f32 = 0.1;
pub const MAX_RATIO: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LayoutNode {
    TabGroup {
        active: usize,
        panes: Vec<u32>,
    },
    Split {
        direction: SplitDirection,
        ratio: f32,
        first: Box<LayoutNode>,
        second: Box<LayoutNode>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitBoundary {
    pub index: usize,
    pub direction: SplitDirection,
    pub area: Rect,
    pub container: Rect,
}

pub fn clamp_ratio(value: f32) -> f32 {
    value.clamp(MIN_RATIO, MAX_RATIO)
}
