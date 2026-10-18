use ratatui::layout::Rect;
use vimai::layout::{LayoutNode, SplitDirection};
use vimai::layout::tree::{
    activate_tab, add_tab, collect_leaf_ids, remove_leaf, resize_focused, split_leaf,
};
use vimai::layout::rects::{compute_layout_rects, find_pane_rect};
use vimai::layout::types::clamp_ratio;

// ──── clamp_ratio ────────────────────────────────────────────────────────────

#[test]
fn clamp_ratio_clamps_too_small() {
    assert_eq!(clamp_ratio(0.01), 0.1);
}

#[test]
fn clamp_ratio_clamps_too_large() {
    assert_eq!(clamp_ratio(0.99), 0.85);
}

#[test]
fn clamp_ratio_passes_through_valid() {
    assert_eq!(clamp_ratio(0.5), 0.5);
}

// ──── split_leaf ─────────────────────────────────────────────────────────────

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
fn split_leaf_returns_false_for_unknown_pane() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    let success = split_leaf(&mut root, 99, 2, SplitDirection::Horizontal);
    assert!(!success);
}

// ──── remove_leaf ────────────────────────────────────────────────────────────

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
fn remove_leaf_returns_false_for_unknown_pane() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    assert!(!remove_leaf(&mut root, 99));
}

// ──── collect_leaf_ids ───────────────────────────────────────────────────────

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
fn collect_leaf_ids_single_node() {
    let root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![5],
    };
    let mut ids = Vec::new();
    collect_leaf_ids(&root, &mut ids);
    assert_eq!(ids, vec![5]);
}

// ──── add_tab ────────────────────────────────────────────────────────────────

#[test]
fn add_tab_to_existing_tab_group() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    let added = add_tab(&mut root, 1, 2);
    assert!(added);
    match root {
        LayoutNode::TabGroup { panes, .. } => {
            assert!(panes.contains(&2));
        }
        _ => panic!("Expected TabGroup"),
    }
}

#[test]
fn add_tab_returns_false_for_unknown_pane() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    assert!(!add_tab(&mut root, 99, 2));
}

// ──── activate_tab ───────────────────────────────────────────────────────────

#[test]
fn activate_tab_sets_active_index() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1, 2, 3],
    };
    let activated = activate_tab(&mut root, 2);
    assert!(activated);
    match root {
        LayoutNode::TabGroup { active, .. } => {
            assert_eq!(active, 1); // index of pane 2
        }
        _ => panic!("Expected TabGroup"),
    }
}

#[test]
fn activate_tab_returns_false_for_missing_pane() {
    let mut root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    assert!(!activate_tab(&mut root, 99));
}

// ──── resize_focused ─────────────────────────────────────────────────────────

#[test]
fn resize_focused_increases_ratio() {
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
    resize_focused(&mut root, 1, SplitDirection::Vertical, 0.05);
    match &root {
        LayoutNode::Split { ratio, .. } => {
            assert!(*ratio > 0.5);
        }
        _ => panic!("Expected Split"),
    }
}

// ──── compute_layout_rects ───────────────────────────────────────────────────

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
fn compute_layout_rects_single_pane() {
    let root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    let mut rects = Vec::new();
    compute_layout_rects(&root, Rect::new(0, 0, 80, 24), &mut rects);
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].0, 1);
}

// ──── find_pane_rect ─────────────────────────────────────────────────────────

#[test]
fn find_pane_rect_locates_pane() {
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
    let result = find_pane_rect(&root, Rect::new(0, 0, 100, 20), 2);
    assert!(result.is_some());
}

#[test]
fn find_pane_rect_returns_none_for_missing_pane() {
    let root = LayoutNode::TabGroup {
        active: 0,
        panes: vec![1],
    };
    let result = find_pane_rect(&root, Rect::new(0, 0, 80, 24), 99);
    assert!(result.is_none());
}

