    #[test]
    fn reveal_path_selects_correct_entry() {
        let dir = create_temp_dir("explorer-reveal");
        let sub = dir.join("sub");
        fs::create_dir(&sub).expect("create sub dir");
        let file = sub.join("file.txt");
        fs::write(&file, "").expect("write file");
        let mut sidebar = make_sidebar(&dir);
        sidebar.reveal_path(&file);
        // expanded should contain sub so it's visible
        assert!(sidebar.expanded.contains(&sub));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn reveal_path_outside_root_is_ignored() {
        let dir = create_temp_dir("explorer-reveal-outside");
        let outside = PathBuf::from("/tmp/completely-outside-path");
        let mut sidebar = make_sidebar(&dir);
        let selected_before = sidebar.selected;
        sidebar.reveal_path(&outside);
        assert_eq!(sidebar.selected, selected_before);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── open_parent_directory ────────────────────────────────────────────
    #[test]
    fn open_parent_directory_moves_root_up() {
        let dir = create_temp_dir("explorer-open-parent");
        let subdir = dir.join("level1");
        fs::create_dir(&subdir).expect("create level1");
        let mut sidebar = make_sidebar(&subdir);
        sidebar.open_parent_directory();
        assert_eq!(sidebar.roots[0], dir);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── retain_expanded_in_root ───────────────────────────────────────────
    #[test]
    fn retain_expanded_in_root_removes_paths_outside_root() {
        let dir = create_temp_dir("explorer-retain");
        let inside = dir.join("inside");
        let outside = PathBuf::from("/tmp/outside-path-9999");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(inside.clone());
        sidebar.expanded.insert(outside.clone());
        sidebar.retain_expanded_in_root();
        assert!(sidebar.expanded.contains(&inside));
        assert!(!sidebar.expanded.contains(&outside));
        let _ = fs::remove_dir_all(&dir);
    }
    // ── State persistence tests ───────────────────────────────────────────
    #[test]
    fn explorer_sidebar_state_persistence() {
        let dir = create_temp_dir("explorer-persist");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.join("a"));
        let state = sidebar.persist_state().expect("should persist");
        let mut sidebar2 = make_sidebar(&dir);
        sidebar2.restore_state(&dir, Some(&state));
        assert!(sidebar2.expanded.contains(&dir.join("a")));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn restore_state_with_none_resets_to_defaults() {
        let dir = create_temp_dir("explorer-restore-none");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 5;
        sidebar.scroll = 3;
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        sidebar.restore_state(&dir, None);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn restore_state_with_nonexistent_root_falls_back_to_cwd() {
        let dir = create_temp_dir("explorer-restore-fallback");
        let mut sidebar = make_sidebar(&dir);
        let bad_state = serde_json::json!({
            "root": "/nonexistent/path/that/does/not/exist",
            "expanded": []
        });
        sidebar.restore_state(&dir, Some(&bad_state));
        assert_eq!(sidebar.roots[0], dir);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── cursor_position ───────────────────────────────────────────────────
    #[test]
    fn cursor_position_returns_none_without_create_mode() {
        let dir = create_temp_dir("explorer-cursor-none");
        let sidebar = make_sidebar(&dir);
        let inner = Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn cursor_position_returns_some_when_in_create_mode() {
        let dir = create_temp_dir("explorer-cursor-some");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let inner = Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_some());
        let _ = fs::remove_dir_all(&dir);
    }
    // ── update_viewport ───────────────────────────────────────────────────
    #[test]
    fn update_viewport_keeps_scroll_at_zero_for_small_content() {
        let dir = create_temp_dir("explorer-viewport");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 0;
        let inner = Rect::new(0, 0, 80, 40);
        sidebar.update_viewport(inner);
        assert_eq!(sidebar.scroll, 0);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── handle_key ─────────────────────────────────────────────────────────
    #[test]
    fn handle_key_in_create_mode_types_and_cancels() {
        let dir = create_temp_dir("explorer-hk-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let config = crate::config::Config::default();
        sidebar.handle_key(KeyCode::Char('a'), KeyModifiers::NONE, &config);
        assert_eq!(sidebar.create_name, "a");
        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &config);
        assert_eq!(sidebar.create_name, "");
        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn handle_key_rejects_slash_in_create_name() {
        let dir = create_temp_dir("explorer-hk-slash");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let config = crate::config::Config::default();
        sidebar.handle_key(KeyCode::Char('/'), KeyModifiers::NONE, &config);
        assert!(sidebar.create_name.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_navigation_previews_without_focus() {
        let dir = create_temp_dir("explorer-hk-preview");
        fs::write(dir.join("test.rs"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &config);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, focus: false, add_to_open_editors: false, .. } if path.ends_with("test.rs")
        )));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_navigation_previews_open_editor_without_focus() {
        let dir = create_temp_dir("explorer-hk-open-editor-preview");
        let file = dir.join("test.rs");
        fs::write(&file, "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.open_files = vec![file.clone()];
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &config);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, focus: false, add_to_open_editors: false, .. } if path == &file
        )));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_open_shortcut_opens_file_in_background() {
        let dir = create_temp_dir("explorer-hk-open");
        fs::write(dir.join("test.rs"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.selected = 1;
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Char('l'), KeyModifiers::NONE, &config);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, focus: false, add_to_open_editors: true, .. } if path.ends_with("test.rs")
        )));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_right_opens_file_in_background() {
        let dir = create_temp_dir("explorer-hk-right-file");
        fs::write(dir.join("test.rs"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.selected = 1;
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Right, KeyModifiers::NONE, &config);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, focus: false, add_to_open_editors: true, .. } if path.ends_with("test.rs")
        )));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_enter_on_directory_sets_root() {
        let dir = create_temp_dir("explorer-hk-enter-dir");
        let sub = dir.join("subdir");
        fs::create_dir(&sub).expect("create dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.selected = 1;
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Enter, KeyModifiers::NONE, &config);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetWorkspaceRoots(roots) if roots == &vec![sub.clone()]
        )));
        assert_eq!(sidebar.roots, vec![sub.clone()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_right_on_directory_expands_without_setting_root() {
        let dir = create_temp_dir("explorer-hk-right-dir");
        let sub = dir.join("subdir");
        fs::create_dir(&sub).expect("create dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.remove(&sub);
        sidebar.selected = 1;
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Right, KeyModifiers::NONE, &config);

        assert!(sidebar.expanded.contains(&sub));
        assert_eq!(sidebar.roots, vec![dir.clone()]);
        assert!(!effects.iter().any(|effect| matches!(effect, SidebarCommand::SetWorkspaceRoots(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_open_shortcut_on_directory_expands_without_setting_root() {
        let dir = create_temp_dir("explorer-hk-open-dir");
        let sub = dir.join("subdir");
        fs::create_dir(&sub).expect("create dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.remove(&sub);
        sidebar.selected = 1;
        let config = crate::config::Config::default();

        let effects = sidebar.handle_key(KeyCode::Char('l'), KeyModifiers::NONE, &config);

        assert!(sidebar.expanded.contains(&sub));
        assert_eq!(sidebar.roots, vec![dir.clone()]);
        assert!(!effects.iter().any(|effect| matches!(effect, SidebarCommand::SetWorkspaceRoots(_))));
        let _ = fs::remove_dir_all(&dir);
    }
    // ── handle_click ──────────────────────────────────────────────────────
    #[test]
    fn handle_click_outside_bounds_returns_empty() {
        let dir = create_temp_dir("explorer-click-empty");
        let mut sidebar = make_sidebar(&dir);
        let inner = Rect::new(0, 0, 20, 10);
        let effects = sidebar.handle_click(inner, 100, 100);
        assert!(effects.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
    // ── id / label checks ─────────────────────────────────────────────────
    #[test]
    fn id_label_command_label_are_correct() {
        let dir = create_temp_dir("explorer-id");
        let sidebar = make_sidebar(&dir);
        assert_eq!(sidebar.id(), EXPLORER_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.label(), "explorer");
        assert_eq!(sidebar.command_label(), "explorer");
        let _ = fs::remove_dir_all(&dir);
    }
