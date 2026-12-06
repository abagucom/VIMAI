#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragState {
    None,
    Card {
        card_id: String,
        offset_x: u16,
        offset_y: u16,
    },
    Connecting {
        from_id: String,
        start: (u16, u16),
        current: (u16, u16),
    },
    VScrollbar,
    HScrollbar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLevel {
    pub percent: u16,
}

impl Default for ZoomLevel {
    fn default() -> Self {
        Self::Normal
    }
}

#[allow(non_upper_case_globals)]
impl ZoomLevel {
    pub const MIN_PERCENT: u16 = 10;
    pub const MAX_PERCENT: u16 = 200;
    pub const STEP: u16 = 10;

    pub const Compact: Self = Self { percent: 70 };
    pub const Normal: Self = Self { percent: 100 };
    pub const Detailed: Self = Self { percent: 130 };

    pub const fn new(percent: u16) -> Self {
        let clamped = if percent < Self::MIN_PERCENT {
            Self::MIN_PERCENT
        } else if percent > Self::MAX_PERCENT {
            Self::MAX_PERCENT
        } else {
            percent
        };
        Self { percent: clamped }
    }

    pub fn label(&self) -> String {
        format!("{}%", self.percent)
    }

    pub fn dimensions(&self) -> (u16, u16) {
        let width = ((30u32 * self.percent as u32) / 100).clamp(8, 60) as u16;
        let height = ((6u32 * self.percent as u32) / 100).clamp(3, 14) as u16;
        (width, height)
    }

    pub fn scale(&self) -> (f32, f32) {
        let s = self.percent as f32 / 100.0;
        (s, s)
    }

    pub fn zoom_in(&self) -> Self {
        let next = (self.percent + Self::STEP).min(Self::MAX_PERCENT);
        Self { percent: next }
    }

    pub fn zoom_out(&self) -> Self {
        let prev = self.percent.saturating_sub(Self::STEP).max(Self::MIN_PERCENT);
        Self { percent: prev }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCandidate {
    pub number: usize,
    pub card_id: String,
    pub title: String,
}

pub fn link_popup_geometry(
    max_w: usize,
    max_h: usize,
    num_candidates: usize,
) -> (usize, usize, usize, usize, usize) {
    let pw = 58.min(max_w.saturating_sub(4)).max(24);
    let visible = num_candidates.clamp(1, 8);
    let ph = (visible + 6).min(max_h.saturating_sub(2)).max(8);
    let px = (max_w.saturating_sub(pw)) / 2;
    let py = (max_h.saturating_sub(ph)) / 2;
    let list_start_y = py + 4;
    (px, py, pw, ph, list_start_y)
}

pub fn link_popup_scroll_offset(selected_idx: usize, max_visible: usize) -> usize {
    if max_visible > 0 && selected_idx >= max_visible {
        selected_idx + 1 - max_visible
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasAction {
    None,
    Close,
    StatusMessage(String),
    NewFlow,
    SwitchFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasScrollMetrics {
    pub content_top: u16,
    pub hbar_y: u16,
    pub vbar_x: u16,
    pub view_w: u16,
    pub view_bot: u16,
    pub view_h: u16,
    pub content_max_x: u16,
    pub content_max_y: u16,
    pub max_scroll_x: u16,
    pub max_scroll_y: u16,
}
