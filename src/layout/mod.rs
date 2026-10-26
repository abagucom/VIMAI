pub mod rects;
pub mod tree;
pub mod types;

pub use rects::{compute_layout_rects, find_pane_rect};
pub use tree::{
    activate_tab, add_tab, collect_leaf_ids, cycle_tab, find_tab_group, remove_leaf,
    resize_focused, split_leaf,
};
pub use types::{
    clamp_ratio, LayoutNode, SplitBoundary, SplitDirection, DEFAULT_SPLIT_RATIO,
    MAX_RATIO, MIN_RATIO,
};

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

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

    #[test]
    fn find_tab_group_locates_group_and_active_index() {
        let root = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 1,
                panes: vec![1, 2],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![3],
            }),
        };
        assert_eq!(find_tab_group(&root, 2), Some((1, vec![1, 2])));
        assert_eq!(find_tab_group(&root, 3), Some((0, vec![3])));
        assert_eq!(find_tab_group(&root, 99), None);
    }

    #[test]
    fn cycle_tab_cycles_forward_and_backward() {
        let mut root = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1, 2, 3],
        };
        // Forward
        assert_eq!(cycle_tab(&mut root, 1, true), Some(2));
        assert_eq!(cycle_tab(&mut root, 2, true), Some(3));
        assert_eq!(cycle_tab(&mut root, 3, true), Some(1));
        // Backward
        assert_eq!(cycle_tab(&mut root, 1, false), Some(3));
        assert_eq!(cycle_tab(&mut root, 3, false), Some(2));
    }
}

