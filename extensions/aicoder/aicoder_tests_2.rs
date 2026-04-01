    #[test]
    fn text_request_sends_attachment_contents() {
        let root = create_test_dir();
        let attachment = root.join(TEST_FILE_NAME);
        fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_FILE_NAME);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_FILE_NAME))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        for _ in 0..20 {
            sidebar.commit_streaming_response();
            if sidebar
                .transcript
                .iter()
                .any(|line| line.contains(CODER_RESPONSE_PREFIX))
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(request_body.contains(TEST_REQUEST_TEXT));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
        assert!(sidebar
            .transcript
            .iter()
            .any(|line| line.contains(CODER_RESPONSE_PREFIX)));
    }

    #[test]
    fn text_request_includes_repository_copilot_instructions() {
        let root = create_test_dir();
        write_workspace_file(&root, TEST_REPO_INSTRUCTION_FILE, TEST_REPO_INSTRUCTION_BODY);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(CODER_COPILOT_INSTRUCTIONS_HEADER));
        assert!(request_body.contains(TEST_REPO_INSTRUCTION_FILE));
        assert!(request_body.contains(TEST_REPO_INSTRUCTION_BODY));
        assert!(request_body.contains(TEST_REQUEST_TEXT));
    }

    #[test]
    fn text_request_includes_matching_path_copilot_instructions_for_attachments() {
        let root = create_test_dir();
        write_workspace_file(
            &root,
            TEST_PATH_INSTRUCTION_FILE,
            &format!("{TEST_PATH_INSTRUCTION_FRONTMATTER}{TEST_PATH_INSTRUCTION_BODY}"),
        );
        write_workspace_file(&root, TEST_RS_ATTACHMENT_PATH, TEST_ATTACHMENT_TEXT);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_RS_ATTACHMENT_PATH);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RS_ATTACHMENT_PATH))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(TEST_PATH_INSTRUCTION_FILE));
        assert!(request_body.contains(TEST_PATH_INSTRUCTION_BODY));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
    }

    #[test]
    fn text_request_skips_path_copilot_instructions_excluded_for_coding_agent() {
        let root = create_test_dir();
        write_workspace_file(
            &root,
            TEST_PATH_INSTRUCTION_FILE,
            &format!(
                "{TEST_EXCLUDED_PATH_INSTRUCTION_FRONTMATTER}{TEST_EXCLUDED_PATH_INSTRUCTION_BODY}"
            ),
        );
        write_workspace_file(&root, TEST_RS_ATTACHMENT_PATH, TEST_ATTACHMENT_TEXT);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_RS_ATTACHMENT_PATH);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RS_ATTACHMENT_PATH))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(!request_body.contains(TEST_EXCLUDED_PATH_INSTRUCTION_BODY));
    }

    #[test]
    fn coder_endpoint_switches_between_generate_and_chat_urls() {
        let generate_endpoint = CoderEndpoint::from_url("http://127.0.0.1:11434/api/generate");
        assert_eq!(generate_endpoint.chat_url(), "http://127.0.0.1:11434/api/chat");

        let chat_endpoint = CoderEndpoint::from_url("http://127.0.0.1:11434/api/chat");
        assert_eq!(chat_endpoint.generate_url(), "http://127.0.0.1:11434/api/generate");
    }

    #[test]
    fn send_text_request_executes_model_tool_calls() {
        let root = create_test_dir();
        let (url, fetch_handle) = start_fetch_server();
        let first_response = serde_json::json!({
            "model": "qwen3.5:9b",
            "message": {
                "role": "assistant",
                "content": "",
                "tool_calls": [
                    {
                        "function": {
                            "name": CODER_RUN_LINUX_TOOL_NAME,
                            "arguments": {
                                "command": TEST_RUN_COMMAND
                            }
                        }
                    },
                    {
                        "function": {
                            "name": CODER_FETCH_WEBPAGE_TOOL_NAME,
                            "arguments": {
                                "url": url
                            }
                        }
                    }
                ]
            },
            "done": true
        })
        .to_string();
        let second_response = serde_json::json!({
            "model": "qwen3.5:9b",
            "message": {
                "role": "assistant",
                "content": "Command and fetch completed."
            },
            "done": true
        })
        .to_string();
        let (endpoint, rx, handle) = start_json_test_server(vec![first_response, second_response]);
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, "qwen3.5:9b".to_string(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.send_text_request("Run a command and fetch a page");
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let first_request = rx.recv().expect("first request body should be received");
        let second_request = rx.recv().expect("second request body should be received");
        handle.join().expect("server should join");
        fetch_handle.join().expect("fetch server should join");

        for _ in 0..10 {
            sidebar.commit_streaming_response();
            if sidebar.rx.is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }

        let first_json: serde_json::Value = serde_json::from_str(&first_request)
            .expect("first request should be valid JSON");
        let tools = first_json["tools"].as_array().expect("tools should be present");
        let tool_names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| {
                tool.get("function")
                    .and_then(|function| function.get("name"))
                    .and_then(|name| name.as_str())
            })
            .collect();
        assert!(tool_names.contains(&CODER_RUN_LINUX_TOOL_NAME));
        assert!(tool_names.contains(&CODER_FETCH_WEBPAGE_TOOL_NAME));
        let first_messages = first_json["messages"]
            .as_array()
            .expect("messages should be present");
        assert!(first_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("user")
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains("Run a command and fetch a page"))
        }));

        let second_json: serde_json::Value = serde_json::from_str(&second_request)
            .expect("second request should be valid JSON");
        let second_messages = second_json["messages"]
            .as_array()
            .expect("messages should be present");
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("assistant")
                && message.get("tool_calls").is_some()
        }));
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("tool")
                && message
                    .get("tool_name")
                    .and_then(|value| value.as_str())
                    == Some(CODER_RUN_LINUX_TOOL_NAME)
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains("ok"))
        }));
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("tool")
                && message
                    .get("tool_name")
                    .and_then(|value| value.as_str())
                    == Some(CODER_FETCH_WEBPAGE_TOOL_NAME)
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains(TEST_FETCH_BODY))
        }));
        assert!(sidebar
            .transcript
            .iter()
            .any(|line| line.contains("Command and fetch completed.")));
    }

    #[test]
    fn submit_input_sends_legacy_slash_text_as_prompt() {
        let root = create_test_dir();
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        sidebar.draft = "/run printf 'ok'".to_string();
        let effects = sidebar.submit_input();
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("/run printf 'ok'"));
    }

