    #[test]
    fn render_lines_keeps_prompt_directly_after_transcript() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("response> ok".to_string());

        let lines = sidebar.render_lines(80);
        let response_index = lines
            .iter()
            .position(|line| line.to_string() == "response> ok")
            .expect("response line should exist");
        let prompt_index = lines
            .iter()
            .position(|line| line.to_string().contains("aicoder>"))
            .expect("prompt line should exist");

        assert!(response_index < prompt_index);
    }

    #[test]
    fn test_estimate_tokens() {
        assert_eq!(crate::extensions::history_memory::estimate_tokens(""), 0);
        assert_eq!(crate::extensions::history_memory::estimate_tokens("abcd"), 1);
        assert_eq!(crate::extensions::history_memory::estimate_tokens("abcde"), 2);
        assert_eq!(
            crate::extensions::history_memory::estimate_tokens(&"a".repeat(400)),
            100
        );
    }

    #[test]
    fn test_trigger_logic_calculation() {
        let num_ctx: usize = 2048;
        let output_buffer = (num_ctx as f64 * 0.5) as usize; 
        let max_input = num_ctx.saturating_sub(output_buffer); 
        let trigger = (num_ctx as f64 * 0.8) as usize; 
        let summary_size = (num_ctx as f64 * 0.2) as usize; 
        
        assert_eq!(output_buffer, 1024);
        assert_eq!(max_input, 1024);
        assert_eq!(trigger, 1638);
        assert_eq!(summary_size, 409);

    }

    // ── format_think_tags ────────────────────────────────────────────────

    #[test]
    fn format_think_tags_wraps_complete_block() {
        let input = "<think>some thought</think>response";
        let result = format_think_tags(input);
        assert!(result.contains("> **AI Thinking:**"));
        assert!(result.contains("some thought"));
        assert!(result.contains("response"));
    }

    #[test]
    fn format_think_tags_passthrough_without_tags() {
        let plain = "just normal text";
        assert_eq!(format_think_tags(plain), plain);
    }

    #[test]
    fn format_think_tags_handles_unclosed_tag() {
        let input = "<think>partial thought without closing";
        let result = format_think_tags(input);
        assert!(result.contains("> **AI Thinking:**"));
        assert!(result.contains("partial thought"));
    }

    // ── is_plain_text_input ──────────────────────────────────────────────

    #[test]
    fn is_plain_text_input_returns_true_for_empty_modifiers() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
        assert!(!is_plain_text_input(KeyModifiers::ALT));
    }

    // ── normalize_endpoint_path ──────────────────────────────────────────

    #[test]
    fn normalize_endpoint_path_adds_leading_slash() {
        assert_eq!(normalize_endpoint_path("api/v1"), "/api/v1");
        assert_eq!(normalize_endpoint_path("/api/v1"), "/api/v1");
        assert_eq!(normalize_endpoint_path(""), CODER_ENDPOINT_PATH);
        assert_eq!(normalize_endpoint_path("   "), CODER_ENDPOINT_PATH);
    }

    // ── CoderEndpoint ────────────────────────────────────────────────────

    #[test]
    fn coder_endpoint_from_url_parses_all_parts() {
        let ep = CoderEndpoint::from_url("http://localhost:11434/api/generate");
        assert_eq!(ep.host, "localhost");
        assert_eq!(ep.port, 11434);
        assert_eq!(ep.path, "/api/generate");
    }

    #[test]
    fn coder_endpoint_url_method_builds_correct_url() {
        let ep = CoderEndpoint {
            host: "127.0.0.1".to_string(),
            port: 8080,
            path: "/ai".to_string(),
        };
        assert_eq!(ep.url(), "http://127.0.0.1:8080/ai");
    }

    // ── CoderSidebar state ───────────────────────────────────────────────

    #[test]
    fn on_activated_returns_ready_status() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let effects = sidebar.on_activated();
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetStatus(s) if s.contains(CODER_READY_STATUS))));
    }

    #[test]
    fn command_label_returns_label_string() {
        let root = create_test_dir();
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let label = sidebar.command_label();
        assert!(!label.is_empty());
    }

    #[test]
    fn persist_state_serializes_draft_and_attachments() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.draft = "my draft text".to_string();
        let state = sidebar.persist_state();
        assert!(state.is_some());
        let val = state.unwrap();
        let obj = val.as_object().unwrap();
        let draft = obj["draft"].as_str().unwrap();
        assert_eq!(draft, "my draft text");
    }

    #[test]
    fn restore_state_clears_transcript_and_sets_cwd() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("old transcript".to_string());
        sidebar.draft = "old draft".to_string();
        sidebar.restore_state(&root, None);
        assert!(sidebar.transcript.is_empty());
        assert!(sidebar.draft.is_empty());
        assert_eq!(sidebar.cwd, root);
    }

    #[test]
    fn restore_state_deserializes_draft_from_persisted() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let persisted = serde_json::json!({
            "draft": "restored draft",
            "attachments": [],
            "options": {}
        });
        sidebar.restore_state(&root, Some(&persisted));
        assert_eq!(sidebar.draft, "restored draft");
    }

    #[test]
    fn move_cursor_horizontal_increments_column() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("response> ok".to_string());
        let lines = sidebar.render_lines(80);
        sidebar.cursor_line = lines
            .iter()
            .position(|line| line.to_string() == "response> ok")
            .expect("response line should exist");
        sidebar.cursor_col = 0;
        sidebar.move_cursor_horizontal(1);
        assert_eq!(sidebar.cursor_col, 1);
        // Moving left from 0 stays at 0 (saturating)
        sidebar.cursor_col = 0;
        sidebar.move_cursor_horizontal(-1);
        assert_eq!(sidebar.cursor_col, 0);
    }

    #[test]
    fn move_cursor_vertical_changes_line() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("line 1".to_string());
        sidebar.transcript.push_back("line 2".to_string());
        // Moving cursor back from bottom (usize::MAX = sticky bottom)
        let h = 10usize;
        sidebar.cursor_line = usize::MAX;
        sidebar.move_cursor_vertical(-1, h);
        // After moving up from sticky bottom, should now have a concrete line index
        assert!(sidebar.cursor_line != usize::MAX || sidebar.cursor_line == 0);
    }

    // ── handle_key: ESC, Backspace, Enter ────────────────────────────────

    #[test]
    fn handle_key_esc_clears_draft() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.draft = "some text".to_string();
        let config = crate::config::Config::default();
        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(sidebar.draft.is_empty());
    }

    #[test]
    fn handle_key_backspace_removes_last_char() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.draft = "abc".to_string();
        let config = crate::config::Config::default();
        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &config);
        assert_eq!(sidebar.draft, "ab");
    }

    #[test]
    fn handle_key_char_appends_to_draft() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let config = crate::config::Config::default();
        sidebar.handle_key(KeyCode::Char('h'), KeyModifiers::NONE, &config);
        sidebar.handle_key(KeyCode::Char('i'), KeyModifiers::NONE, &config);
        assert_eq!(sidebar.draft, "hi");
    }

    #[test]
    fn handle_key_enter_with_empty_draft_returns_no_request() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let config = crate::config::Config::default();
        let effects = sidebar.handle_key(KeyCode::Enter, KeyModifiers::NONE, &config);
        // Empty draft shouldn't trigger network requests - returns empty or only status commands
        assert!(!effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));
    }

    // ── update_model_specific_options ─────────────────────────────────────

    #[test]
    fn update_model_specific_options_does_not_panic() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.model = "qwen3:0.6b".to_string();
        sidebar.update_model_specific_options();
        sidebar.model = "deepseek-r1:7b".to_string();
        sidebar.update_model_specific_options();
        sidebar.model = "gpt-4o".to_string();
        sidebar.update_model_specific_options();
        // Just ensuring no panics
    }

    // ── display_path ──────────────────────────────────────────────────────

    #[test]
    fn display_path_returns_relative_when_inside_cwd() {
        let root = create_test_dir();
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let file = root.join("src").join("main.rs");
        let displayed = sidebar.display_path(&file);
        assert_eq!(displayed, Path::new("src").join("main.rs").display().to_string());
    }

    #[test]
    fn resolve_workspace_path_accepts_existing_file_inside_workspace() {
        let root = create_test_dir();
        let attachment = root.join(TEST_FILE_NAME);
        fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let resolved = sidebar
            .resolve_workspace_path(TEST_FILE_NAME, CODER_ATTACH_ERROR)
            .expect("workspace file should resolve");

        assert_eq!(resolved, attachment);
    }

