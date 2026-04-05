    fn nav_click_position_for_view(app: &App, target_view_id: &str) -> (u16, u16) {
        let inner = app
            .pane_inner_area(NAV_PANE_ID)
            .expect("nav pane inner area should exist");
        let index = app
            .sidebar
            .view_ids()
            .iter()
            .position(|view_id| view_id == target_view_id)
            .expect("target sidebar view should exist");
        (inner.x, inner.y + index as u16)
    }

    #[test]
    fn command_preview_uses_first_word() {
        assert_eq!(command_preview("nvim main.rs"), "nvim");
        assert_eq!(command_preview("python app.py"), "pyth");
        assert_eq!(command_preview("NVIM_APPNAME=vimai nvim -p"), "nvim");
    }

    #[test]
    fn command_preview_defaults_to_idle() {
        assert_eq!(command_preview(""), "idle");
    }

    #[test]
    fn append_output_splits_lines() {
        let mut lines = VecDeque::new();
        let mut partial_line = String::new();
        append_output(&mut lines, &mut partial_line, "abc\ndef");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "abc");
        assert_eq!(partial_line, "def");
    }

    #[test]
    fn default_layout_contains_four_panes() {
        let mut ids = Vec::new();
        let layout = default_layout_tree();
        collect_leaf_ids(&layout, &mut ids);

        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn matches_legacy_default_layout_recognizes_three_pane_state_layout() {
        let layout = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: DEFAULT_LEFT_SIDEBAR_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![NAV_PANE_ID],
            }),
            second: Box::new(LayoutNode::Split {
                direction: SplitDirection::Horizontal,
                ratio: 2.0 / 3.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![SIDEBAR_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![FILE_OPEN_TARGET_PANE_ID],
                }),
            }),
        };

        assert!(matches_legacy_default_layout(&layout));
    }

    #[test]
    fn resize_focused_height_in_layout_only_resizes_first_child() {
        let mut layout = LayoutNode::Split {
            direction: SplitDirection::Horizontal,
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

        assert!(resize_focused_height_in_layout(
            &mut layout,
            1,
            PANE_HEIGHT_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio > 0.5);
        } else {
            panic!("Expected split");
        }
    }

    #[test]
    fn resize_focused_height_in_layout_resizes_second_child() {
        let mut layout = LayoutNode::Split {
            direction: SplitDirection::Horizontal,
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

        assert!(resize_focused_height_in_layout(
            &mut layout,
            2,
            PANE_HEIGHT_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio < 0.5);
        } else {
            panic!("Expected split");
        }
    }

    #[test]
    fn contains_point_observes_edges() {
        let area = Rect::new(10, 5, 4, 3);
        assert!(contains_point(area, 10, 5));
        assert!(contains_point(area, 13, 7));
        assert!(!contains_point(area, 14, 7));
        assert!(!contains_point(area, 13, 8));
    }

    #[test]
    fn pane_id_at_position_maps_default_layout() {
        let layout = default_layout_tree();
        let area = Rect::new(0, 0, 120, 40);
        let mut rects = Vec::new();
        compute_layout_rects(&layout, area, &mut rects);

        for (pane_id, rect) in rects {
            let cx = rect.x + rect.width / 2;
            let cy = rect.y + rect.height / 2;
            assert_eq!(pane_id_at_position(&layout, area, cx, cy), Some(pane_id));
        }
    }

    #[test]
    fn content_area_reserves_status_line() {
        let area = Rect::new(0, 0, 100, 20);
        assert_eq!(content_area(area), Rect::new(0, 0, 100, 19));
    }

    #[test]
    fn centered_rect_keeps_requested_size_when_possible() {
        let centered = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
        assert_eq!(centered.width, 20);
        assert_eq!(centered.height, 10);
        assert_eq!(centered.x, 40);
        assert_eq!(centered.y, 15);
    }

    #[test]
    fn ctrl_backslash_matches_expected_modifiers() {
        let modifiers = KeyModifiers::CONTROL;
        assert!(matches_key_combo(KeyCode::Char('\\'), modifiers, "ctrl+\\"));
        assert!(!matches_key_combo(KeyCode::Char('x'), modifiers, "ctrl+\\"));
        assert!(!matches_key_combo(
            KeyCode::Char('\\'),
            KeyModifiers::ALT,
            "ctrl+\\"
        ));
    }

    #[test]
    fn resize_focused_width_in_layout_returns_false_without_vertical_split() {
        let mut layout = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        assert!(!resize_focused_width_in_layout(
            &mut layout,
            1,
            PANE_WIDTH_RESIZE_STEP
        ));
    }

    #[test]
    fn resize_focused_width_in_layout_resizes_both_children() {
        let mut layout = LayoutNode::Split {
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

        assert!(resize_focused_width_in_layout(
            &mut layout,
            1,
            PANE_WIDTH_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio > 0.5);
        } else {
            panic!("Expected split");
        }

        let mut layout2 = LayoutNode::Split {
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
        assert!(resize_focused_width_in_layout(
            &mut layout2,
            2,
            PANE_WIDTH_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout2 {
            assert!(ratio < 0.5);
        }
    }

