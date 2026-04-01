    #[test]
    fn git_sidebar_default_status_message_basics() {
        let root = PathBuf::from("/tmp/dummy-git-default-status");
        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(sidebar.default_status_message(), GIT_REPOSITORY_MISSING_STATUS);

        set_repo_state(&mut sidebar, GitRepositoryState {
            repo_root: root.clone(),
            branch: "main".to_string(),
            ahead: 0,
            behind: 0,
            branches: vec!["main".to_string()],
            staged: vec![],
            unstaged: vec![],
        });
        assert!(sidebar.default_status_message().contains("main"));
    }

    #[test]
    fn restore_state_resets_all_sidebar_fields() {
        let root = PathBuf::from("/tmp/dummy-restore-git");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        sidebar.selected = 5;
        sidebar.scroll = 3;
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::BranchName,
            value: "test".to_string(),
            repo_path: root.clone(),
        });
        sidebar.restore_state(&root, None);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.prompt.is_none());
        assert!(sidebar.diff_preview.is_none());
    }

    // ── Cursor and click tests ───────────────────────────────────────────────

    #[test]
    fn cursor_position_returns_none_without_prompt() {
        let root = PathBuf::from("/tmp/dummy-cursor-none");
        let sidebar = GitSidebar::new(&root, None);
        let inner = ratatui::layout::Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_none());
    }

    #[test]
    fn cursor_position_returns_some_with_active_prompt() {
        let root = PathBuf::from("/tmp/dummy-cursor-some");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: String::new(),
            repo_path: root.clone(),
        });
        let inner = ratatui::layout::Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_some());
    }

    #[test]
    fn handle_click_outside_area_returns_empty() {
        let root = PathBuf::from("/tmp/dummy-click-outside");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        let inner = ratatui::layout::Rect::new(0, 0, 20, 10);
        let effects = sidebar.handle_click(inner, 100, 100);
        assert!(effects.is_empty());
    }

    // ── handle_key tests ──────────────────────────────────────────────────────

    #[test]
    fn handle_key_moves_selection_with_j_and_k() {
        let root = create_non_repo_test_dir("git-handle-key-jk");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        let config = crate::config::Config::default();
        sidebar.selected = 0;

        sidebar.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &config);
        let after_j = sidebar.selected;
        sidebar.handle_key(KeyCode::Char('k'), KeyModifiers::NONE, &config);
        let after_k = sidebar.selected;

        let item_count = sidebar.build_view().items.len();
        if item_count > 1 {
            assert_eq!(after_j, 1);
            assert_eq!(after_k, 0);
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handle_key_in_prompt_mode_types_and_cancels() {
        let root = PathBuf::from("/tmp/dummy-hk-prompt");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: String::new(),
            repo_path: root.clone(),
        });
        let config = crate::config::Config::default();

        sidebar.handle_key(KeyCode::Char('a'), KeyModifiers::NONE, &config);
        assert_eq!(sidebar.prompt.as_ref().map(|p| p.value.as_str()), Some("a"));

        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &config);
        assert_eq!(sidebar.prompt.as_ref().map(|p| p.value.as_str()), Some(""));

        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(sidebar.prompt.is_none());
    }

    // ── Label / ID tests ──────────────────────────────────────────────────────

    #[test]
    fn command_label_includes_branch_when_repo_is_present() {
        let root = PathBuf::from("/tmp/dummy-label-git");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        assert_eq!(sidebar.command_label(), GIT_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.id(), GIT_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.label(), GIT_SIDEBAR_EXTENSION_ID);

        set_repo_state(&mut sidebar, GitRepositoryState {
            repo_root: root.clone(),
            branch: "main".to_string(),
            ahead: 0,
            behind: 0,
            branches: vec![],
            staged: vec![],
            unstaged: vec![],
        });
        assert!(sidebar.command_label().contains("main"));
    }

    #[test]
    fn git_view_selected_line_index_returns_correct_position() {
        let root = create_non_repo_test_dir("git-view-line-idx");
        let sidebar = GitSidebar::new(&root, None);
        let view = sidebar.build_view();
        assert!(!view.items.is_empty());
        let idx = view.selected_line_index(0);
        assert!(idx.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn on_activated_returns_non_empty_commands() {
        let root = create_non_repo_test_dir("git-on-activated");
        let mut sidebar = GitSidebar::new_with_config(&root, None, GitConfig::default());
        let effects = sidebar.on_activated();
        assert!(!effects.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn run_git_capture_fails_on_invalid_subcommand() {
        let dir = create_test_dir("git-capture-fail");
        let result = run_git_capture(&dir, ["invalid-subcommand-xyz"]);
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
