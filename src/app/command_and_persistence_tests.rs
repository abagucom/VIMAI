    #[test]
    fn parse_direct_command_line_splits_program_and_args() {
        let (program, args) = parse_direct_command_line("git commit -m 'hello world'")
            .expect("command line should parse");

        assert_eq!(program, "git");
        assert_eq!(args, vec!["commit", "-m", "hello world"]);
    }

    #[test]
    fn parse_direct_command_line_skips_leading_env_assignments() {
        let (program, args) =
            parse_direct_command_line("NVIM_APPNAME=vimai DEBUG=1 nvim -p 'hello world.ts'")
                .expect("env-prefixed command line should parse");

        assert_eq!(program, "nvim");
        assert_eq!(args, vec!["-p", "hello world.ts"]);
    }

    #[test]
    fn parse_direct_command_line_rejects_blank_input() {
        let error = parse_direct_command_line("   ").expect_err("blank command should fail");
        assert!(error.to_string().contains(EMPTY_COMMAND_LINE_ERROR));
    }

    #[test]
    fn key_to_pty_bytes_maps_enter_and_arrows() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Enter, KeyModifiers::NONE),
            Some(vec![b'\n'])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Up, KeyModifiers::NONE),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Left, KeyModifiers::NONE),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn key_to_pty_bytes_maps_ctrl_and_alt_chars() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(vec![3])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('x'), KeyModifiers::ALT),
            Some(vec![0x1b, b'x'])
        );
    }

    #[test]
    fn read_persisted_state_returns_none_for_invalid_json() {
        let root = create_test_dir("persisted-invalid");
        let state_path = root.join("state.json");
        fs::write(&state_path, "{invalid-json").expect("invalid json fixture should be written");
        assert!(read_persisted_state(&state_path).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn persisted_state_roundtrip_helpers_work() {
        let root = create_test_dir("persisted-state");
        let state_path = root.join("state.json");
        let state = PersistedState::default();

        write_persisted_state(&state_path, &state).expect("state should be written");
        let loaded = read_persisted_state(&state_path).expect("state should load");
        assert_eq!(loaded.next_pane_id, state.next_pane_id);
        assert_eq!(loaded.focused, state.focused);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_persisted_state_for_config_skips_files_when_disabled() {
        let root = create_test_dir("persisted-disabled-write");
        let state_path = root.join("state.json");

        write_persisted_state_for_config(&state_path, &PersistedState::default(), false)
            .expect("disabled state writing should succeed");

        assert!(!state_path.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn self_heal_state_resets_focus_and_next_id() {
        let persisted = PersistedState {
            focused: 9,
            next_pane_id: 1,
            ..PersistedState::default()
        };
        let mut state = AppState::new(
            persisted,
            std::env::current_dir().expect("cwd should exist").as_path(),
        );
        let mut next_id = 1;
        self_heal_state_for_default_layout(&mut state, &mut next_id);
        assert_eq!(state.focused, SIDEBAR_PANE_ID);
        assert_eq!(state.next_pane_id, 6);
        assert_eq!(next_id, 6);
    }

    #[test]
    fn parse_key_combo_parses_modifiers_and_char() {
        let (code, mods) = parse_key_combo("ctrl+a");
        assert_eq!(code, KeyCode::Char('a'));
        assert!(mods.contains(KeyModifiers::CONTROL));

        let (code2, mods2) = parse_key_combo("shift+?");
        assert_eq!(code2, KeyCode::Char('?'));
        assert!(mods2.contains(KeyModifiers::SHIFT));
    }

    #[test]
    fn parse_shortcut_sequence_splits_steps() {
        let steps = parse_shortcut_sequence("ctrl+x  y");
        assert_eq!(steps, vec!["ctrl+x", "y"]);
    }

    #[test]
    fn shortcut_sequence_matching_and_prefix() {
        let seq = [
            KeyComboEvent {
                code: KeyCode::Char('x'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char('y'),
                modifiers: KeyModifiers::NONE,
            },
        ];
        assert!(shortcut_sequence_matches_binding(&seq, "ctrl+x y"));

        let prefix = [KeyComboEvent {
            code: KeyCode::Char('x'),
            modifiers: KeyModifiers::CONTROL,
        }];
        assert!(shortcut_sequence_prefix_matches_binding(
            &prefix, "ctrl+x y"
        ));
    }

    #[test]
    fn matches_shortcut_sequence_and_bindings_prefix_helpers() {
        let bindings = crate::config::ShortcutBindings::new(&["ctrl+x y", "a"]);
        let seq = [
            KeyComboEvent {
                code: KeyCode::Char('x'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char('y'),
                modifiers: KeyModifiers::NONE,
            },
        ];
        assert!(matches_shortcut_sequence(&seq, &bindings));

        let prefix = [KeyComboEvent {
            code: KeyCode::Char('x'),
            modifiers: KeyModifiers::CONTROL,
        }];
        assert!(shortcut_bindings_have_prefix(&prefix, &bindings));
    }

    #[test]
    fn is_plain_text_input_behaviour() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }

    #[test]
    fn cursor_position_in_area_basic_cases() {
        let area = Rect::new(10, 5, 4, 3);

        assert!(cursor_position_in_area(area, 0, 0, 1).is_none());

        assert!(cursor_position_in_area(area, 0, 3, 0).is_none());

        let pos = cursor_position_in_area(area, 1, 1, 0).expect("should have position");
        assert_eq!(pos, Position::new(area.x + 1, area.y + 1));
    }

    #[test]
    fn layout_contains_pane_checks_recursive() {
        let tab = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1, 2],
        };
        assert!(layout_contains_pane(&tab, 1));
        assert!(!layout_contains_pane(&tab, 3));

        let split = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(tab),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![3],
            }),
        };
        assert!(layout_contains_pane(&split, 3));
        assert!(layout_contains_pane(&split, 2));
    }

    #[test]
    fn wrap_text_to_lines_basic_behaviour() {
        let text = "hello world this is a test";
        let lines = wrap_text_to_lines(text, 10);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "hello ");
        assert_eq!(lines[1], "world ");
        assert_eq!(lines[2], "this is a ");
        assert_eq!(lines[3], "test");
    }

    #[test]
    fn vt100_color_to_ratatui_maps_named_and_indexed_colors() {
        assert_eq!(App::vt100_color_to_ratatui(vt100::Color::Default), None);
        assert_eq!(
            App::vt100_color_to_ratatui(vt100::Color::Idx(1)),
            Some(Color::Red)
        );
        assert_eq!(
            App::vt100_color_to_ratatui(vt100::Color::Idx(12)),
            Some(Color::LightBlue)
        );
        assert_eq!(
            App::vt100_color_to_ratatui(vt100::Color::Idx(200)),
            Some(Color::Indexed(200))
        );
        assert_eq!(
            App::vt100_color_to_ratatui(vt100::Color::Rgb(1, 2, 3)),
            Some(Color::Rgb(1, 2, 3))
        );
    }

    #[test]
    fn terminal_rows_styled_preserves_vt100_colors() {
        let mut terminal = vt100::Parser::new(4, 20, 0);
        terminal.process(b"plain \x1b[31mred\x1b[0m");

        let rows = App::terminal_rows_styled_from_screen(terminal.screen());
        let first_row = rows.first().expect("first row should exist");
        let rendered = first_row.spans.iter().map(|span| span.content.as_ref()).collect::<String>();

        assert!(rendered.starts_with("plain red"));
        assert!(first_row.spans.iter().any(|span| span.style.fg == Some(Color::Red)));
    }

    #[test]
    fn read_last_n_lines_from_file_basics() {
        let path = Path::new("temp").join("test_read.log");
        let _ = fs::write(&path, "1\n2\n3\n4\n5\n");
        let lines = read_last_n_lines_from_file(&path, 3);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "3");
        assert_eq!(lines[1], "4");
        assert_eq!(lines[2], "5");
        let _ = fs::remove_file(&path);
    }
