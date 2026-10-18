use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};

pub const DEFAULT_SPLIT_RATIO: f32 = 0.5;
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

pub fn split_leaf(
    node: &mut LayoutNode,
    target_pane_id: u32,
    new_pane_id: u32,
    direction: SplitDirection,
) -> bool {
    match node {
        LayoutNode::TabGroup { active, panes } if panes.contains(&target_pane_id) => {
            *node = LayoutNode::Split {
                direction,
                ratio: DEFAULT_SPLIT_RATIO,
                first: Box::new(LayoutNode::TabGroup {
                    active: *active,
                    panes: panes.clone(),
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![new_pane_id],
                }),
            };
            true
        }
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split { first, second, .. } => {
            split_leaf(first, target_pane_id, new_pane_id, direction)
                || split_leaf(second, target_pane_id, new_pane_id, direction)
        }
    }
}

pub fn remove_leaf(node: &mut LayoutNode, target_pane_id: u32) -> bool {
    let mut found = false;
    remove_leaf_inner(node, target_pane_id, &mut found);
    found
}

fn remove_leaf_inner(node: &mut LayoutNode, target_pane_id: u32, found: &mut bool) -> bool {
    match node {
        LayoutNode::TabGroup { panes, active } => {
            if let Some(pos) = panes.iter().position(|&p| p == target_pane_id) {
                panes.remove(pos);
                *found = true;
                if pos < *active {
                    *active -= 1;
                } else if *active >= panes.len() && !panes.is_empty() {
                    *active = panes.len() - 1;
                }
                return panes.is_empty();
            }
            false
        }
        LayoutNode::Split { first, second, .. } => {
            if remove_leaf_inner(first, target_pane_id, found) {
                *node = (**second).clone();
                return false;
            }
            if remove_leaf_inner(second, target_pane_id, found) {
                *node = (**first).clone();
                return false;
            }
            false
        }
    }
}

pub fn collect_leaf_ids(node: &LayoutNode, ids: &mut Vec<u32>) {
    match node {
        LayoutNode::TabGroup { panes, .. } => {
            ids.extend(panes.clone());
        }
        LayoutNode::Split { first, second, .. } => {
            collect_leaf_ids(first, ids);
            collect_leaf_ids(second, ids);
        }
    }
}

pub fn add_tab(node: &mut LayoutNode, target_pane_id: u32, new_pane_id: u32) -> bool {
    match node {
        LayoutNode::TabGroup { panes, active } => {
            if panes.contains(&target_pane_id) {
                panes.push(new_pane_id);
                *active = panes.len() - 1;
                true
            } else {
                false
            }
        }
        LayoutNode::Split { first, second, .. } => {
            add_tab(first, target_pane_id, new_pane_id)
                || add_tab(second, target_pane_id, new_pane_id)
        }
    }
}

pub fn activate_tab(node: &mut LayoutNode, pane_id: u32) -> bool {
    match node {
        LayoutNode::TabGroup { panes, active } => {
            if let Some(pos) = panes.iter().position(|&p| p == pane_id) {
                *active = pos;
                true
            } else {
                false
            }
        }
        LayoutNode::Split { first, second, .. } => {
            activate_tab(first, pane_id) || activate_tab(second, pane_id)
        }
    }
}

pub fn resize_focused(
    node: &mut LayoutNode,
    pane_id: u32,
    delta: f32,
    direction: SplitDirection,
) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            direction: split_dir,
            ratio,
            first,
            second,
        } => {
            let mut first_ids = Vec::new();
            collect_leaf_ids(first, &mut first_ids);
            if first_ids.contains(&pane_id) {
                if *split_dir == direction {
                    *ratio = clamp_ratio(*ratio + delta);
                    return true;
                }
                return resize_focused(first, pane_id, delta, direction);
            }

            let mut second_ids = Vec::new();
            collect_leaf_ids(second, &mut second_ids);
            if second_ids.contains(&pane_id) {
                if *split_dir == direction {
                    *ratio = clamp_ratio(*ratio - delta);
                    return true;
                }
                return resize_focused(second, pane_id, delta, direction);
            }

            false
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_ratio_bounds() {
        assert_eq!(clamp_ratio(0.01), 0.1);
        assert_eq!(clamp_ratio(0.99), 0.85);
        assert_eq!(clamp_ratio(0.5), 0.5);
    }

    #[test]
    fn split_leaf_creates_split_node() {
        let mut root = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        let success = split_leaf(&mut root, 1, 2, SplitDirection::Vertical);
        assert!(success);
        match root {
            LayoutNode::Split {
                direction,
                first,
                second,
                ..
            } => {
                assert_eq!(direction, SplitDirection::Vertical);
                assert!(matches!(*first, LayoutNode::TabGroup { .. }));
                assert!(matches!(*second, LayoutNode::TabGroup { .. }));
            }
            _ => panic!("Expected Split node"),
        }
    }

    #[test]
    fn compute_layout_rects_returns_active_leaves() {
        let root = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };
        let mut rects = Vec::new();
        compute_layout_rects(&root, Rect::new(0, 0, 100, 20), &mut rects);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].0, 1);
        assert_eq!(rects[1].0, 2);
    }

    #[test]
    fn remove_leaf_collapses_parent_split() {
        let mut root = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };
        let removed = remove_leaf(&mut root, 2);
        assert!(removed);
        match root {
            LayoutNode::TabGroup { panes, .. } => {
                assert_eq!(panes, vec![1]);
            }
            _ => panic!("Expected collapsed TabGroup"),
        }
    }

    #[test]
    fn collect_leaf_ids_includes_all_tabs() {
        let root = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1, 2],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![3],
            }),
        };
        let mut ids = Vec::new();
        collect_leaf_ids(&root, &mut ids);
        assert_eq!(ids, vec![1, 2, 3]);
    }
}
