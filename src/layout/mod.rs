pub mod rects;
pub mod tree;
pub mod types;

pub use rects::{compute_layout_rects, find_pane_rect};
pub use tree::{
    activate_tab, add_tab, collect_leaf_ids, remove_leaf, resize_focused, split_leaf,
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
}

