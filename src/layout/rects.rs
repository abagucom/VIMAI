use ratatui::layout::Rect;

use super::types::{LayoutNode, SplitDirection};

pub fn compute_layout_rects(node: &LayoutNode, area: Rect, output: &mut Vec<(u32, Rect)>) {
    match node {
        LayoutNode::TabGroup { active, panes } => {
            if let Some(&pane_id) = panes.get(*active) {
                output.push((pane_id, area));
            }
        }
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let (first_area, second_area) = match direction {
                SplitDirection::Horizontal => {
                    let first_height = ((area.height as f32) * ratio).round() as u16;
                    let first_height = first_height.clamp(1, area.height.saturating_sub(1));
                    let second_height = area.height.saturating_sub(first_height);
                    (
                        Rect::new(area.x, area.y, area.width, first_height),
                        Rect::new(area.x, area.y + first_height, area.width, second_height),
                    )
                }
                SplitDirection::Vertical => {
                    let first_width = ((area.width as f32) * ratio).round() as u16;
                    let first_width = first_width.clamp(1, area.width.saturating_sub(1));
                    let second_width = area.width.saturating_sub(first_width);
                    (
                        Rect::new(area.x, area.y, first_width, area.height),
                        Rect::new(area.x + first_width, area.y, second_width, area.height),
                    )
                }
            };
            compute_layout_rects(first, first_area, output);
            compute_layout_rects(second, second_area, output);
        }
    }
}

pub fn find_pane_rect(node: &LayoutNode, area: Rect, target_pane_id: u32) -> Option<Rect> {
    let mut rects = Vec::new();
    compute_layout_rects(node, area, &mut rects);
    rects
        .into_iter()
        .find(|(id, _)| *id == target_pane_id)
        .map(|(_, rect)| rect)
}

