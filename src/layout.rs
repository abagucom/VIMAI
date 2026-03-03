use ratatui::layout::Rect;

pub const DEFAULT_LEFT_RATIO: f32 = 1.0 / 3.0;
pub const DEFAULT_TOP_RATIO: f32 = 2.0 / 3.0;
pub const MIN_RATIO: f32 = 0.15;
pub const MAX_RATIO: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneRects {
    pub left: Rect,
    pub right_top: Rect,
    pub right_bottom: Rect,
    pub status: Rect,
}

pub fn clamp_ratio(value: f32) -> f32 {
    value.clamp(MIN_RATIO, MAX_RATIO)
}

pub fn compute_pane_rects(
    area: Rect,
    left_ratio: f32,
    top_ratio: f32,
    status_height: u16,
) -> PaneRects {
    let status_height_clamped = status_height.min(area.height.saturating_sub(1));
    let content_height = area.height.saturating_sub(status_height_clamped);
    let left_width = ((area.width as f32) * clamp_ratio(left_ratio)).round() as u16;
    let right_width = area.width.saturating_sub(left_width);
    let right_top_height = ((content_height as f32) * clamp_ratio(top_ratio)).round() as u16;
    let right_bottom_height = content_height.saturating_sub(right_top_height);
    let left = Rect::new(area.x, area.y, left_width, content_height);
    let right_top = Rect::new(area.x + left_width, area.y, right_width, right_top_height);
    let right_bottom = Rect::new(
        area.x + left_width,
        area.y + right_top_height,
        right_width,
        right_bottom_height,
    );
    let status = Rect::new(
        area.x,
        area.y + content_height,
        area.width,
        status_height_clamped,
    );
    PaneRects {
        left,
        right_top,
        right_bottom,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_ratio_bounds() {
        assert_eq!(clamp_ratio(0.01), MIN_RATIO);
        assert_eq!(clamp_ratio(0.99), MAX_RATIO);
    }

    #[test]
    fn default_layout_respects_ratios() {
        let area = Rect::new(0, 0, 120, 40);
        let panes = compute_pane_rects(area, DEFAULT_LEFT_RATIO, DEFAULT_TOP_RATIO, 1);
        assert_eq!(panes.left.width, 40);
        assert_eq!(panes.right_top.height, 26);
        assert_eq!(panes.right_bottom.height, 13);
        assert_eq!(panes.status.height, 1);
    }
}
