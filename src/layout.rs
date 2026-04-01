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
        } => match direction {
            SplitDirection::Vertical => {
                let left_width = ((area.width as f32) * clamp_ratio(*ratio)).round() as u16;
                let right_width = area.width.saturating_sub(left_width);
                let left = Rect::new(area.x, area.y, left_width, area.height);
                let right = Rect::new(area.x + left_width, area.y, right_width, area.height);
                compute_layout_rects(first, left, output);
                compute_layout_rects(second, right, output);
            }
            SplitDirection::Horizontal => {
                let top_height = ((area.height as f32) * clamp_ratio(*ratio)).round() as u16;
                let bottom_height = area.height.saturating_sub(top_height);
                let top = Rect::new(area.x, area.y, area.width, top_height);
                let bottom = Rect::new(area.x, area.y + top_height, area.width, bottom_height);
                compute_layout_rects(first, top, output);
                compute_layout_rects(second, bottom, output);
            }
        },
    }
}

pub fn collect_split_boundaries(node: &LayoutNode, area: Rect, output: &mut Vec<SplitBoundary>) {
    let mut index = 0usize;
    collect_split_boundaries_inner(node, area, output, &mut index);
}

pub fn set_split_ratio_by_index(node: &mut LayoutNode, target_index: usize, ratio: f32) -> bool {
    let mut index = 0usize;
    set_split_ratio_inner(node, target_index, clamp_ratio(ratio), &mut index)
}

fn collect_split_boundaries_inner(
    node: &LayoutNode,
    area: Rect,
    output: &mut Vec<SplitBoundary>,
    index: &mut usize,
) {
    match node {
        LayoutNode::TabGroup { .. } => {}
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let current_index = *index;
            *index = index.saturating_add(1);
            match direction {
                SplitDirection::Vertical => {
                    let left_width = ((area.width as f32) * clamp_ratio(*ratio)).round() as u16;
                    let right_width = area.width.saturating_sub(left_width);
                    let split_x = area.x.saturating_add(left_width);
                    output.push(SplitBoundary {
                        index: current_index,
                        direction: *direction,
                        area: Rect::new(split_x.saturating_sub(1), area.y, 3, area.height),
                        container: area,
                    });
                    let left = Rect::new(area.x, area.y, left_width, area.height);
                    let right = Rect::new(area.x + left_width, area.y, right_width, area.height);
                    collect_split_boundaries_inner(first, left, output, index);
                    collect_split_boundaries_inner(second, right, output, index);
                }
                SplitDirection::Horizontal => {
                    let top_height = ((area.height as f32) * clamp_ratio(*ratio)).round() as u16;
                    let bottom_height = area.height.saturating_sub(top_height);
                    let split_y = area.y.saturating_add(top_height);
                    output.push(SplitBoundary {
                        index: current_index,
                        direction: *direction,
                        area: Rect::new(area.x, split_y.saturating_sub(1), area.width, 3),
                        container: area,
                    });
                    let top = Rect::new(area.x, area.y, area.width, top_height);
                    let bottom = Rect::new(area.x, area.y + top_height, area.width, bottom_height);
                    collect_split_boundaries_inner(first, top, output, index);
                    collect_split_boundaries_inner(second, bottom, output, index);
                }
            }
        }
    }
}

fn set_split_ratio_inner(
    node: &mut LayoutNode,
    target_index: usize,
    ratio: f32,
    index: &mut usize,
) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            first,
            second,
            ratio: current_ratio,
            ..
        } => {
            let current_index = *index;
            *index = index.saturating_add(1);
            if current_index == target_index {
                *current_ratio = ratio;
                return true;
            }
            set_split_ratio_inner(first, target_index, ratio, index)
                || set_split_ratio_inner(second, target_index, ratio, index)
        }
    }
}

pub fn add_tab(node: &mut LayoutNode, target_pane_id: u32, new_pane_id: u32) -> bool {
    match node {
        LayoutNode::TabGroup { active, panes } if panes.contains(&target_pane_id) => {
            panes.push(new_pane_id);
            *active = panes.len() - 1;
            true
        }
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split { first, second, .. } => {
            add_tab(first, target_pane_id, new_pane_id)
                || add_tab(second, target_pane_id, new_pane_id)
        }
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
    fn split_leaf_creates_split_node() {
        let mut root = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        let changed = split_leaf(&mut root, 1, 2, SplitDirection::Vertical);
        assert!(changed);
        let mut ids = Vec::new();
        collect_leaf_ids(&root, &mut ids);
        assert_eq!(ids, vec![1, 2]);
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
        assert!(matches!(root, LayoutNode::TabGroup { panes, .. } if panes == vec![1]));
    }

    #[test]
    fn remove_leaf_keeps_remaining_active_tab_selected() {
        let mut root = LayoutNode::TabGroup {
            active: 2,
            panes: vec![10, 11, 12],
        };

        let removed = remove_leaf(&mut root, 10);

        assert!(removed);
        assert!(matches!(root, LayoutNode::TabGroup { active: 1, panes } if panes == vec![11, 12]));
    }

    #[test]
    fn collect_split_boundaries_returns_one_for_simple_split() {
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
        let mut boundaries = Vec::new();
        collect_split_boundaries(&root, Rect::new(0, 0, 100, 20), &mut boundaries);
        assert_eq!(boundaries.len(), 1);
        assert_eq!(boundaries[0].index, 0);
        assert_eq!(boundaries[0].direction, SplitDirection::Vertical);
    }

    #[test]
    fn set_split_ratio_by_index_updates_target() {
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
        let updated = set_split_ratio_by_index(&mut root, 0, 0.3);
        assert!(updated);
        match root {
            LayoutNode::Split { ratio, .. } => assert!((ratio - 0.3).abs() < 0.0001),
            _ => panic!("Expected split node"),
        }
    }

    #[test]
    fn add_tab_adds_to_correct_group() {
        let mut root = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        assert!(add_tab(&mut root, 1, 3));
        match root {
            LayoutNode::TabGroup { active, panes } => {
                assert_eq!(panes, vec![1, 3]);
                assert_eq!(active, 1);
            }
            _ => panic!("Expected tab group"),
        }
    }

    #[test]
    fn get_tab_group_finds_panes() {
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
        assert_eq!(get_tab_group(&root, 1), Some(&vec![1, 2]));
        assert_eq!(get_tab_group(&root, 3), Some(&vec![3]));
        assert_eq!(get_tab_group(&root, 4), None);
    }

    #[test]
    fn activate_tab_updates_active_index() {
        let mut root = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1, 2],
        };
        assert!(activate_tab(&mut root, 2));
        match root {
            LayoutNode::TabGroup { active, .. } => assert_eq!(active, 1),
            _ => panic!("Expected tab group"),
        }
    }
}

pub fn get_tab_group(node: &LayoutNode, target_pane_id: u32) -> Option<&Vec<u32>> {
    match node {
        LayoutNode::TabGroup { panes, .. } if panes.contains(&target_pane_id) => Some(panes),
        LayoutNode::TabGroup { .. } => None,
        LayoutNode::Split { first, second, .. } => {
            get_tab_group(first, target_pane_id).or_else(|| get_tab_group(second, target_pane_id))
        }
    }
}

pub fn activate_tab(node: &mut LayoutNode, target_pane_id: u32) -> bool {
    match node {
        LayoutNode::TabGroup { active, panes } => {
            if let Some(index) = panes.iter().position(|&id| id == target_pane_id) {
                *active = index;
                return true;
            }
            false
        }
        LayoutNode::Split { first, second, .. } => {
            activate_tab(first, target_pane_id) || activate_tab(second, target_pane_id)
        }
    }
}
