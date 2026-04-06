    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        sync::mpsc,
        thread,
        time::Duration,
    };

    fn make_sidebar_with_ai_commit(dir: &PathBuf, endpoint: String, model: &str) -> GitSidebar {
        let mut config = GitConfig::default();
        config.ai_commit.endpoint = endpoint;
        config.ai_commit.model = model.to_string();
        GitSidebar::new_with_config(dir, None, config)
    }

    fn git_output_log_text() -> String {
        let path = Path::new("temp").join(format!("{}.log", GIT_SIDEBAR_EXTENSION_ID));
        fs::read_to_string(path).unwrap_or_default()
    }

    fn start_git_ollama_test_server(
        response_body: String,
    ) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let request_body = read_http_request_body(&mut stream);
            tx.send(request_body).expect("request body should be captured");
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body,
            );
            stream
                .write_all(response.as_bytes())
                .expect("response should be written");
        });
        (format!("http://127.0.0.1:{port}/api/generate"), rx, handle)
    }

    fn read_http_request_body(stream: &mut TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        let separator = b"\r\n\r\n";
        let mut header_end = None;
        let mut content_length = None;

        loop {
            let bytes_read = stream.read(&mut chunk).expect("request should be readable");
            if bytes_read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..bytes_read]);

            if header_end.is_none() {
                header_end = request
                    .windows(separator.len())
                    .position(|window| window == separator)
                    .map(|index| index + separator.len());

                if let Some(end_index) = header_end {
                    let headers = String::from_utf8_lossy(&request[..end_index - separator.len()]);
                    content_length = headers.lines().find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    });
                }
            }

            if let (Some(end_index), Some(expected_length)) = (header_end, content_length) {
                if request.len() >= end_index + expected_length {
                    return String::from_utf8_lossy(&request[end_index..end_index + expected_length])
                        .to_string();
                }
            }
        }

        String::new()
    }

    #[test]
    fn move_selection_clamps_to_valid_bounds() {
        let root = create_non_repo_test_dir("git-move-selection");
        let mut sidebar = GitSidebar::new(&root, None);

        let item_count = sidebar.build_view().items.len();
        assert!(item_count > 0);

        sidebar.move_selection(-10);
        assert_eq!(sidebar.selected, 0);

        sidebar.move_selection(100);
        assert_eq!(sidebar.selected, item_count - 1);

        sidebar.move_selection(-1);
        assert_eq!(sidebar.selected, item_count - 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clamp_selection_resets_when_out_of_bounds() {
        let root = PathBuf::from("/tmp/dummy-clamp");
        let mut sidebar = GitSidebar::new(&root, None);
        sidebar.selected = 999;
        sidebar.clamp_selection();
        let count = sidebar.build_view().items.len();
        if count == 0 {
            assert_eq!(sidebar.selected, 0);
        } else {
            assert!(sidebar.selected < count);
        }
    }

    // ── Prompt tests ──────────────────────────────────────────────────────────

    #[test]
    fn cancel_prompt_clears_prompt_state() {
        let root = PathBuf::from("/tmp/dummy-cancel");
        let mut sidebar = GitSidebar::new(&root, None);
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: "wip".to_string(),
            repo_path: root.clone(),
        });
        let effects = sidebar.cancel_prompt();
        assert!(sidebar.prompt.is_none());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
    }

    #[test]
    fn start_clone_prompt_initialises_prompt_with_correct_kind() {
        let root = PathBuf::from("/tmp/dummy-clone-prompt");
        let mut sidebar = GitSidebar::new(&root, None);

        let _ = sidebar.start_clone_prompt(false, &root);
        assert!(matches!(
            sidebar.prompt.as_ref().map(|p| &p.kind),
            Some(GitPromptKind::Clone { recursive: false })
        ));

        let _ = sidebar.start_clone_prompt(true, &root);
        assert!(matches!(
            sidebar.prompt.as_ref().map(|p| &p.kind),
            Some(GitPromptKind::Clone { recursive: true })
        ));
    }

    #[test]
    fn commit_changes_requires_non_empty_message() {
        let root = create_test_repo("git-empty-commit-msg");
        fs::write(root.join("f.rs"), "fn f() {}").expect("file write");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("add all");
        let mut sidebar = GitSidebar::new(&root, None);
        let _ = sidebar.refresh_repository(None);
        let pipeline = sidebar.config.commands.commit.clone();

        let effects = sidebar.commit_changes("", &root, &pipeline);
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_branch_requires_non_empty_name() {
        let root = create_test_repo("git-empty-branch-name");
        let mut sidebar = GitSidebar::new(&root, None);
        let effects = sidebar.create_branch("   ", &root);
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));
        assert!(sidebar.prompt.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn checkout_branch_returns_already_on_message() {
        let root = create_test_repo("git-checkout-same-branch");
        fs::write(root.join("f.rs"), "").expect("file write");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("add");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, "init"]).expect("commit");
        let mut sidebar = GitSidebar::new(&root, None);
        let branch = repo_state(&sidebar, &root)
            .map(|repo| repo.branch.clone())
            .unwrap_or_default();
        let effects = sidebar.checkout_branch(&branch, &root);
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetStatus(m) if m.contains("already on"))));
        let _ = fs::remove_dir_all(&root);
    }

    // ── View and rendering tests ──────────────────────────────────────────────

    #[test]
    fn git_sidebar_opens_file_and_toggles_diff_preview() {
        let root = create_test_repo("git-open-diff");
        fs::write(
            root.join("main.rs"),
            "fn main() {\n    println!(\"hi\");\n}\n",
        )
        .expect("fixture should be written");

        let mut sidebar = GitSidebar::new(&root, None);
        let unstaged_index = sidebar
            .build_view()
            .items
            .iter()
            .position(
                |item| matches!(item, GitSelectableItem::UnstagedFile(path, _) if path == "main.rs"),
            )
            .expect("unstaged file should exist");
        sidebar.selected = unstaged_index;

        let open_effects = sidebar.open_selected_file();
        assert!(open_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, line_number: None, focus: true, add_to_open_editors: true } if path.ends_with("main.rs")
        )));

        let preview_effects = sidebar.toggle_selected_diff_preview();
        assert!(preview_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(message) if message.contains("diff preview ready")
        )));
        assert!(sidebar.diff_preview.is_some());

        let hide_effects = sidebar.toggle_selected_diff_preview();
        assert!(hide_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(message) if message.contains("diff preview hidden")
        )));
        assert!(sidebar.diff_preview.is_none());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_view_shows_clone_actions_outside_repository() {
        let root = create_non_repo_test_dir("git-view-outside-repo");
        let sidebar = GitSidebar::new(&root, None);
        let lines = sidebar.render_lines(80);

        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_NO_REPOSITORY_LINE)));
        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_CLONE_LABEL)));
        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_CLONE_RECURSIVE_LABEL)));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_view_shows_shared_automation_actions_inside_repository() {
        let root = create_test_repo("git-shared-actions-view");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("git commit should succeed");

        let sidebar = GitSidebar::new(&root, None);
        let texts = sidebar
            .render_lines(80)
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<String>>();

        assert!(texts.iter().any(|line| line.contains(GIT_STAGE_ALL_AND_COMMIT_LABEL)));
        assert!(texts.iter().any(|line| line.contains(GIT_UNDO_LAST_COMMIT_LABEL)));
        assert!(texts
            .iter()
            .any(|line| line.contains(GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL)));

        let _ = fs::remove_dir_all(&root);
    }

    // ── Full integration tests ────────────────────────────────────────────────

    #[test]
    fn git_sidebar_stages_and_commits_changes() {
        let root = create_test_repo("git-stage-commit");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");

        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(repo_state(&sidebar, &root).map(|repo| repo.unstaged.len()), Some(1));

        let stage_effects = sidebar.execute_action(GitAction::StageAll, &root);
        assert!(stage_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(m) if m.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert_eq!(repo_state(&sidebar, &root).map(|repo| repo.staged.len()), Some(1));

        let commit_effects = sidebar.execute_action(GitAction::Commit, &root);
        assert!(commit_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearStatus)));
        if let Some(prompt) = &mut sidebar.prompt {
            prompt.value = TEST_MESSAGE.to_string();
        }
        let _ = sidebar.submit_prompt();

        assert_eq!(repo_state(&sidebar, &root).map(|repo| repo.staged.len()), Some(0));
        assert_eq!(repo_state(&sidebar, &root).map(|repo| repo.unstaged.len()), Some(0));

        let log = run_git_capture(&root, [GIT_LOG_ARG, GIT_LOG_ONELINE_ARG, GIT_LOG_LIMIT_ARG])
            .expect("git log should succeed");
        assert!(log.contains(TEST_MESSAGE));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_creates_and_switches_branches() {
        let root = create_test_repo("git-branch-actions");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("git commit should succeed");

        let mut sidebar = GitSidebar::new(&root, None);
        let original_branch = repo_state(&sidebar, &root)
            .as_ref()
            .map(|repo| repo.branch.clone())
            .expect("branch should exist");

        let _ = sidebar.execute_action(GitAction::NewBranch, &root);
        if let Some(p) = &mut sidebar.prompt {
            p.value = "feature/test".to_string();
        }
        let _ = sidebar.submit_prompt();
        assert_eq!(repo_state(&sidebar, &root).map(|repo| repo.branch.as_str()), Some("feature/test"));

        let _ = sidebar.checkout_branch(&original_branch, &root);

        let head = run_git_capture(&root, [GIT_REV_PARSE_ARG, GIT_REV_PARSE_HEAD_ARG, GIT_HEAD_ARG])
            .expect("git rev-parse should succeed");
        assert_eq!(head.trim(), original_branch);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_clone_recursive_clones_local_repository() {
        let source = create_test_repo("git-clone-source");
        fs::write(source.join("README.md"), "hello\n").expect("source fixture");
        run_git_capture(&source, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("source add");
        run_git_capture(&source, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("source commit");

        let workspace = create_test_dir("git-clone-workspace");
        let mut sidebar = GitSidebar::new(&workspace, None);
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::Clone { recursive: true },
            value: format!("{} cloned-repo", source.display()),
            repo_path: workspace.clone(),
        });

        let effects = sidebar.submit_prompt();
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(m) if m.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert!(workspace.join("cloned-repo").join(".git").is_dir());

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&workspace);
    }

    #[test]
    fn git_sidebar_stage_all_and_commit_uses_shared_ai_commit_flow() {
        let root = create_test_repo("git-stage-all-and-ai-commit");
        fs::write(root.join("tracked.txt"), "one\n").expect("fixture should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, "init"]) 
            .expect("git commit should succeed");
        fs::write(root.join("tracked.txt"), "two\n").expect("tracked file should update");
        fs::write(root.join("draft.txt"), "draft\n").expect("draft file should be written");

        let response_body = serde_json::json!({
            "response": "feat: summarize git sidebar changes"
        })
        .to_string();
        let (endpoint, rx, handle) = start_git_ollama_test_server(response_body);

        let mut sidebar = make_sidebar_with_ai_commit(&root, endpoint, "test-model");
        let effects = sidebar.execute_action(GitAction::StageAllAndCommit, &root);
        let request_body = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("request body should be received");
        handle.join().expect("server thread should finish");

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status.contains("committed")
        )));

        let request_json: Value =
            serde_json::from_str(&request_body).expect("request body should be valid json");
        assert_eq!(request_json["model"], "test-model");
        assert_eq!(request_json["think"], false);
        let prompt = request_json["prompt"]
            .as_str()
            .expect("prompt should be present");
        assert!(prompt.contains("tracked.txt"));
        assert!(prompt.contains("draft.txt"));

        let log = run_git_capture(&root, [GIT_LOG_ARG, GIT_LOG_ONELINE_ARG, GIT_LOG_LIMIT_ARG])
            .expect("git log should succeed");
        assert!(log.contains("feat: summarize git sidebar changes"));
        assert!(run_git_capture(&root, ["status", "--porcelain"])
            .expect("git status should succeed")
            .trim()
            .is_empty());

        let output_log_text = git_output_log_text();
        assert!(output_log_text.contains(GIT_AI_REQUEST_HEADERS_LABEL));
        assert!(output_log_text.contains(GIT_AI_REQUEST_PROMPT_LABEL));
        assert!(output_log_text.contains(GIT_AI_RESPONSE_BODY_LABEL));
        assert!(output_log_text.contains(GIT_AI_RESPONSE_MESSAGE_LABEL));
        assert!(output_log_text.contains(GIT_AI_COMMIT_HASH_LABEL));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_undo_last_commit_hard_uses_shared_reset_flow() {
        let root = create_test_repo("git-undo-last-commit-hard");
        fs::write(root.join("tracked.txt"), "one\n").expect("fixture should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, "init"]) 
            .expect("git commit should succeed");
        fs::write(root.join("tracked.txt"), "two\n").expect("tracked file should update");
        fs::write(root.join("new.txt"), "new\n").expect("new file should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, "second"]) 
            .expect("git commit should succeed");

        let mut sidebar = GitSidebar::new(&root, None);
        let effects = sidebar.execute_action(GitAction::UndoLastCommitHard, &root);

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status.contains("discarded changes")
        )));
        let log = run_git_capture(&root, [GIT_LOG_ARG, GIT_LOG_ONELINE_ARG, GIT_LOG_LIMIT_ARG])
            .expect("git log should succeed");
        assert!(log.contains("init"));
        assert!(!log.contains("second"));
        assert_eq!(
            fs::read_to_string(root.join("tracked.txt")).expect("tracked file should exist"),
            "one\n"
        );
        assert!(!root.join("new.txt").exists());

        let _ = fs::remove_dir_all(&root);
    }

    // ── State tests ───────────────────────────────────────────────────────────

