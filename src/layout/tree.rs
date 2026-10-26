use super::types::{
    clamp_ratio, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO,
};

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

pub fn find_tab_group(node: &LayoutNode, target_pane_id: u32) -> Option<(usize, Vec<u32>)> {
    match node {
        LayoutNode::TabGroup { active, panes } => {
            if panes.contains(&target_pane_id) {
                Some((*active, panes.clone()))
            } else {
                None
            }
        }
        LayoutNode::Split { first, second, .. } => {
            find_tab_group(first, target_pane_id).or_else(|| find_tab_group(second, target_pane_id))
        }
    }
}

pub fn cycle_tab(node: &mut LayoutNode, target_pane_id: u32, forward: bool) -> Option<u32> {
    match node {
        LayoutNode::TabGroup { active, panes } => {
            if panes.contains(&target_pane_id) {
                if panes.len() <= 1 {
                    return None;
                }
                if forward {
                    *active = (*active + 1) % panes.len();
                } else if *active == 0 {
                    *active = panes.len() - 1;
                } else {
                    *active -= 1;
                }
                Some(panes[*active])
            } else {
                None
            }
        }
        LayoutNode::Split { first, second, .. } => {
            cycle_tab(first, target_pane_id, forward)
                .or_else(|| cycle_tab(second, target_pane_id, forward))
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

