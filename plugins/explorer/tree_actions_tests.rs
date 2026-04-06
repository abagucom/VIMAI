    use super::*;
    use std::{
        collections::BTreeSet,
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::PathBuf,
        sync::mpsc,
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::layout::Rect;
    fn create_temp_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time error")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{now}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }
    fn make_sidebar(dir: &PathBuf) -> ExplorerSidebar {
        ExplorerSidebar::new(dir, None, ExplorerConfig::default())
    }
    fn make_sidebar_with_ai_commit(dir: &PathBuf, endpoint: String, model: &str) -> ExplorerSidebar {
        let mut config = ExplorerConfig::default();
        config.ai_commit.endpoint = endpoint;
        config.ai_commit.model = model.to_string();
        ExplorerSidebar::new(dir, None, config)
    }
    fn expand_git_actions(sidebar: &mut ExplorerSidebar, root_index: usize) {
        sidebar.expanded_git_actions.insert(root_index);
    }
    #[test]
    fn explorer_ai_commit_defaults_include_configurable_timeout() {
        let mut explorer = ExplorerConfig::default();
        let mut aicoder = crate::config::AicoderConfig::default();
        aicoder.endpoint = "http://127.0.0.1:11434/api/generate".to_string();
        aicoder.model = "qwen3.5:9b".to_string();

        explorer.apply_ai_commit_defaults(&aicoder);

        assert_eq!(explorer.ai_commit.endpoint, aicoder.endpoint);
        assert!(explorer.ai_commit.model.is_empty());
        assert!(!explorer.ai_commit.use_thinking_model);
        assert_eq!(explorer.ai_commit.timeout_secs, EXPLORER_AI_COMMIT_TIMEOUT_SECS);
    }
    #[test]
    fn explorer_ai_commit_defaults_preserve_explicit_model() {
        let mut explorer = ExplorerConfig::default();
        let mut aicoder = crate::config::AicoderConfig::default();
        aicoder.endpoint = "http://127.0.0.1:11434/api/generate".to_string();
        aicoder.model = "qwen3.5:9b".to_string();
        explorer.ai_commit.model = "qwen3.5:0.8b".to_string();

        explorer.apply_ai_commit_defaults(&aicoder);

        assert_eq!(explorer.ai_commit.endpoint, aicoder.endpoint);
        assert_eq!(explorer.ai_commit.model, "qwen3.5:0.8b");
    }
    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new(EXPLORER_GIT_BINARY)
            .current_dir(dir)
            .args(args)
            .status()
            .expect("git command should run");
        assert!(status.success(), "git command should succeed: {:?}", args);
    }
    fn run_git_output(dir: &Path, args: &[&str]) -> String {
        let output = Command::new(EXPLORER_GIT_BINARY)
            .current_dir(dir)
            .args(args)
            .output()
            .expect("git command should run");
        assert!(output.status.success(), "git command should succeed: {:?}", args);
        String::from_utf8_lossy(&output.stdout).to_string()
    }
    fn init_git_repo(dir: &Path) {
        run_git(dir, &["init"]);
        run_git(dir, &["config", "user.email", "tests@example.com"]);
        run_git(dir, &["config", "user.name", "Explorer Tests"]);
    }
    fn init_git_repo_with_branch(dir: &Path, branch: &str) {
        run_git(dir, &["init", "-b", branch]);
        run_git(dir, &["config", "user.email", "tests@example.com"]);
        run_git(dir, &["config", "user.name", "Explorer Tests"]);
    }
    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect::<String>()
    }
    fn find_line<'a>(lines: &'a [Line<'a>], needle: &str) -> &'a Line<'a> {
        lines.iter()
            .find(|line| line_text(line).contains(needle))
            .expect("expected explorer line")
    }
    fn find_marker<'a>(line: &'a Line<'a>, marker: &str) -> &'a Span<'a> {
        line.spans
            .iter()
            .find(|span| span.content.as_ref() == marker)
            .expect("expected explorer marker")
    }
    fn sidebar_log_text(sidebar: &ExplorerSidebar) -> String {
        sidebar
            .ai_commit_logs
            .iter()
            .map(|log| format!("{}{}", explorer_ai_commit_log_prefix(log.kind), log.message))
            .collect::<Vec<String>>()
            .join("\n")
    }
    fn explorer_output_log_text() -> String {
        let path = Path::new("temp").join(format!("{}.log", EXPLORER_SIDEBAR_EXTENSION_ID));
        fs::read_to_string(path).unwrap_or_default()
    }
    fn start_explorer_ollama_test_server(
        response_body: String,
        delay: Duration,
    ) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let request_body = read_http_request_body(&mut stream);
            tx.send(request_body).expect("request body should be captured");
            thread::sleep(delay);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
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
    fn wait_for_ai_commit_completion(sidebar: &mut ExplorerSidebar) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while sidebar.ai_commit_in_progress && Instant::now() < deadline {
            sidebar.update_viewport(Rect::new(0, 0, 80, 24));
            thread::sleep(Duration::from_millis(10));
        }
        sidebar.update_viewport(Rect::new(0, 0, 80, 24));
        assert!(!sidebar.ai_commit_in_progress, "AI commit should finish");
    }
    // ── Helper function tests ──────────────────────────────────────────────
    #[test]
    fn is_valid_new_entry_char_behavior() {
        assert!(is_valid_new_entry_char('a'));
        assert!(is_valid_new_entry_char('0'));
        assert!(is_valid_new_entry_char('-'));
        assert!(!is_valid_new_entry_char('/'));
        assert!(!is_valid_new_entry_char('\n'));
        assert!(!is_valid_new_entry_char('\t'));
    }
    #[test]
    fn build_explorer_create_prompt_behaviour() {
        assert_eq!(
            build_explorer_create_prompt(true, None, "name"),
            Some("new> d:directory | f:file | Esc:cancel".to_string())
        );
        assert!(build_explorer_create_prompt(false, Some(ExplorerCreateMode::File), "abc").is_some());
        assert!(build_explorer_create_prompt(false, Some(ExplorerCreateMode::Directory), "").is_some());
        assert_eq!(build_explorer_create_prompt(false, None, ""), None);
    }
    #[test]
    fn explorer_create_mode_label_returns_correct_strings() {
        assert_eq!(explorer_create_mode_label(ExplorerCreateMode::Directory), "directory");
        assert_eq!(explorer_create_mode_label(ExplorerCreateMode::File), "file");
    }

    #[test]
    fn explorer_shortcuts_default_open_with_l_and_right() {
        let shortcuts = ExplorerShortcutsConfig::default();
        assert_eq!(shortcuts.tree_open, ShortcutBindings::new(&["l"]));
    }
    #[test]
    fn explorer_selection_at_position_outside_returns_none() {
        let inner = ratatui::layout::Rect::new(0, 0, 10, 4);
        let empty = BTreeSet::new();
        let config = ExplorerConfig::default();
        assert_eq!(
            explorer_selection_at_position(inner, &[PathBuf::from(".")], &[], MAX_EXPLORER_ITEMS, &empty, 0, 100, 100, &config),
            None
        );
    }
    // ── build_explorer_lines ──────────────────────────────────────────────
    #[test]
    fn build_explorer_lines_empty_dir() {
        let dir = create_temp_dir("explorer-empty");
        let expanded = BTreeSet::new();
        let config = ExplorerConfig::default();
        let lines = build_explorer_lines(&[dir.clone()], &[], 10, 0, &expanded, &config);
        assert!(lines.len() >= 2); // Root + AddRoot button
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn build_explorer_lines_with_files() {
        let dir = create_temp_dir("explorer-lines");
        fs::write(dir.join("foo.txt"), "").expect("write file");
        let expanded = BTreeSet::from([dir.clone()]);
        let config = ExplorerConfig::default();
        let lines = build_explorer_lines(&[dir.clone()], &[], 10, 0, &expanded, &config);
        // First line is root, latest is entries
        assert!(lines.iter().any(|l| l.contains("foo.txt")));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_shows_trees_section_after_open_editors_with_blank_line() {
        let dir = create_temp_dir("explorer-tree-section");
        let file = dir.join("open.rs");
        fs::write(&file, "fn main() {}\n").expect("write file");

        let mut sidebar = make_sidebar(&dir);
        sidebar.open_files = vec![file];
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let lines = sidebar.render_lines(80);
        let texts = lines.iter().map(line_text).collect::<Vec<String>>();
        let open_editors_index = texts
            .iter()
            .position(|line| line.contains(EXPLORER_OPEN_EDITORS_SECTION_LABEL))
            .expect("open editors section should exist");
        let tree_index = texts
            .iter()
            .position(|line| line.contains(EXPLORER_TREE_SECTION_LABEL))
            .expect("tree section should exist");

        assert!(tree_index > open_editors_index);
        assert!(texts[tree_index - 1].is_empty());
        assert!(texts[tree_index + 1].contains(&format!("{}/", dir.file_name().expect("root name").to_string_lossy())));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_shows_git_button_above_add_tree_and_reveals_repo_actions_inline() {
        let dir = create_temp_dir("explorer-stage-button");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());

        let lines = sidebar.render_lines(80);
        let texts = lines.iter().map(line_text).collect::<Vec<String>>();
        let git_index = texts
            .iter()
            .position(|line| line.contains(EXPLORER_GIT_ACTIONS_TOGGLE_LABEL))
            .expect("git button should be visible");
        let add_tree_index = texts
            .iter()
            .position(|line| line.contains("+ (Add Tree)"))
            .expect("add tree should be visible");
        let remove_tree_index = texts
            .iter()
            .position(|line| line.contains("- (Remove Tree)"))
            .expect("remove tree should be visible");

        assert!(git_index < add_tree_index);
        assert_eq!(git_index + 1, add_tree_index);
        assert!(add_tree_index < remove_tree_index);
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_STAGE_ALL_AND_COMMIT_LABEL)));

        sidebar.selected = sidebar
            .build_entries()
            .iter()
            .position(|entry| matches!(entry.kind, ExplorerEntryKind::GitActionsToggle { root_index } if root_index == 0))
            .expect("git toggle should exist for the first root");
        sidebar.update_action_root_index();
        let toggle_effects = sidebar.open_selected_item();
        assert!(toggle_effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearStatus)));

        let texts = sidebar.render_lines(80).iter().map(line_text).collect::<Vec<String>>();
        let scope_root = sidebar.current_action_scope_root();
        let stage_all_and_commit_label = build_explorer_scoped_git_action_label(
            EXPLORER_STAGE_ALL_AND_COMMIT_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let undo_last_commit_label = build_explorer_scoped_git_action_label(
            EXPLORER_UNDO_LAST_COMMIT_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let undo_last_commit_and_unstage_all_label = build_explorer_scoped_git_action_label(
            EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let undo_last_commit_hard_label = build_explorer_scoped_git_action_label(
            EXPLORER_UNDO_LAST_COMMIT_HARD_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let revert_to_last_commit_label = build_explorer_scoped_git_action_label(
            EXPLORER_REVERT_TO_LAST_COMMIT_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let fetch_and_merge_main_or_master_label = build_explorer_scoped_git_action_label(
            EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL,
            scope_root.as_deref(),
            &sidebar.roots,
        );
        let add_tree_index = texts
            .iter()
            .position(|line| line.contains("+ (Add Tree)"))
            .expect("add tree should still be visible");
        let stage_index = texts
            .iter()
            .position(|line| line.contains(&stage_all_and_commit_label))
            .expect("git actions should be visible inline");

        assert!(texts.iter().any(|line| line.contains(&stage_all_and_commit_label)));
        assert!(texts.iter().any(|line| line.contains(&undo_last_commit_label)));
        assert!(texts.iter().any(|line| line.contains(&undo_last_commit_and_unstage_all_label)));
        assert!(texts.iter().any(|line| line.contains(&undo_last_commit_hard_label)));
        assert!(texts.iter().any(|line| line.contains(&revert_to_last_commit_label)));
        assert!(texts.iter().any(|line| line.contains(&fetch_and_merge_main_or_master_label)));
        assert!(stage_index < add_tree_index);

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_keeps_background_logs_out_of_explorer_and_in_output_log() {
        let dir = create_temp_dir("explorer-ai-processing");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");

        let response_body = serde_json::json!({
            EXPLORER_OLLAMA_RESPONSE_KEY: "fix: refresh explorer async commit logs"
        })
        .to_string();
        let (endpoint, _rx, handle) =
            start_explorer_ollama_test_server(response_body, Duration::from_millis(120));

        let mut sidebar = make_sidebar_with_ai_commit(&dir, endpoint, "test-model");
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.stage_all_and_commit();

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_AI_COMMIT_STARTED_STATUS
        )));
        assert!(sidebar.ai_commit_in_progress);
        assert_eq!(run_git_output(&dir, &["log", "-1", "--pretty=%s"]).trim(), "init");

        sidebar.update_viewport(Rect::new(0, 0, 80, 24));
        let texts = sidebar.render_lines(80).iter().map(line_text).collect::<Vec<String>>();
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_PROCESSING_LABEL)));
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_REQUEST_PREFIX)));
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_RESPONSE_PREFIX)));

        wait_for_ai_commit_completion(&mut sidebar);
        handle.join().expect("server thread should finish");

        let texts = sidebar.render_lines(80).iter().map(line_text).collect::<Vec<String>>();
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_PROCESSING_LABEL)));
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_REQUEST_PREFIX)));
        assert!(!texts.iter().any(|line| line.contains(EXPLORER_AI_RESPONSE_PREFIX)));

        let output_log_text = explorer_output_log_text();
        assert!(output_log_text.contains(EXPLORER_AI_REQUEST_PREFIX));
        assert!(output_log_text.contains(EXPLORER_AI_RESPONSE_PREFIX));
        assert!(output_log_text.contains(&format!("repo={}", dir.display())));
        assert!(output_log_text.contains("fix: refresh explorer async commit logs"));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_marks_modified_files_with_red_asterisk() {
        let dir = create_temp_dir("explorer-modified-marker");
        init_git_repo(&dir);
        let file = dir.join("tracked.txt");
        fs::write(&file, "one\n").expect("write file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&file, "two\n").expect("rewrite file");

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let lines = sidebar.render_lines(80);
        let line = find_line(&lines, "tracked.txt");

        assert!(line_text(line).contains("* tracked.txt"));
        let marker = find_marker(line, EXPLORER_GIT_MODIFIED_MARKER);
        assert_eq!(marker.style.fg, Some(Color::Red));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_marks_staged_files_with_green_a() {
        let dir = create_temp_dir("explorer-staged-marker");
        init_git_repo(&dir);
        let file = dir.join("tracked.txt");
        fs::write(&file, "one\n").expect("write file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&file, "two\n").expect("rewrite file");
        run_git(&dir, &["add", "tracked.txt"]);

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let lines = sidebar.render_lines(80);
        let line = find_line(&lines, "tracked.txt");

        assert!(line_text(line).contains("A tracked.txt"));
        let marker = find_marker(line, EXPLORER_GIT_STAGED_MARKER);
        assert_eq!(marker.style.fg, Some(Color::Green));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_marks_parent_directories_for_nested_changes() {
        let dir = create_temp_dir("explorer-recursive-marker");
        init_git_repo(&dir);
        let nested_dir = dir.join("src").join("nested");
        fs::create_dir_all(&nested_dir).expect("create nested dir");
        let file = nested_dir.join("tracked.txt");
        fs::write(&file, "one\n").expect("write file");
        run_git(&dir, &["add", "src/nested/tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&file, "two\n").expect("rewrite file");

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.expanded.insert(dir.join("src"));
        sidebar.expanded.insert(nested_dir.clone());
        sidebar.refresh_git_statuses();

        let root_name = format!("{}/", dir.file_name().expect("root name").to_string_lossy());
        let lines = sidebar.render_lines(80);
        for needle in [root_name.as_str(), "src/", "nested/", "tracked.txt"] {
            let line = find_line(&lines, needle);
            let marker = find_marker(line, EXPLORER_GIT_MODIFIED_MARKER);
            assert_eq!(marker.style.fg, Some(Color::Red));
        }

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn render_lines_marks_untracked_files_and_ancestors_with_red_u() {
        let dir = create_temp_dir("explorer-untracked-marker");
        init_git_repo(&dir);
        let nested_dir = dir.join("notes");
        fs::create_dir_all(&nested_dir).expect("create nested dir");
        let file = nested_dir.join("draft.txt");
        fs::write(&file, "draft\n").expect("write file");

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.expanded.insert(nested_dir.clone());
        sidebar.refresh_git_statuses();

        let root_name = format!("{}/", dir.file_name().expect("root name").to_string_lossy());
        let lines = sidebar.render_lines(80);
        for needle in [root_name.as_str(), "notes/", "draft.txt"] {
            let line = find_line(&lines, needle);
            let marker = find_marker(line, EXPLORER_GIT_UNTRACKED_MARKER);
            assert_eq!(marker.style.fg, Some(Color::Red));
            assert!(line.spans.iter().all(|span| span.content.as_ref() != EXPLORER_GIT_MODIFIED_MARKER));
        }
        assert!(line_text(find_line(&lines, "draft.txt")).contains("U draft.txt"));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn stage_all_and_commit_generates_message_with_ollama_and_commits_repo() {
        let dir = create_temp_dir("explorer-stage-commit");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");
        fs::write(dir.join("draft.txt"), "draft\n").expect("write untracked file");

        let response_body = serde_json::json!({
            EXPLORER_OLLAMA_RESPONSE_KEY: "feat: summarize explorer changes"
        })
        .to_string();
        let (endpoint, rx, handle) =
            start_explorer_ollama_test_server(response_body, Duration::from_millis(0));

        let mut sidebar = make_sidebar_with_ai_commit(&dir, endpoint, "test-model");
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.stage_all_and_commit();
        let request_body = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("request body should be received");
        wait_for_ai_commit_completion(&mut sidebar);
        handle.join().expect("server thread should finish");

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_AI_COMMIT_STARTED_STATUS
        )));

        let request_json: Value =
            serde_json::from_str(&request_body).expect("request body should be valid json");
        assert_eq!(request_json[EXPLORER_OLLAMA_MODEL_KEY], "test-model");
        assert_eq!(request_json[EXPLORER_OLLAMA_THINK_KEY], false);
        let prompt = request_json[EXPLORER_OLLAMA_PROMPT_KEY]
            .as_str()
            .expect("prompt should be present");
        assert!(prompt.contains("tracked.txt"));
        assert!(prompt.contains("draft.txt"));

        assert_eq!(
            run_git_output(&dir, &["log", "-1", "--pretty=%s"]).trim(),
            "feat: summarize explorer changes"
        );
        assert!(run_git_output(&dir, &["status", "--porcelain"]).trim().is_empty());
        let texts = sidebar.render_lines(80).iter().map(line_text).collect::<Vec<String>>();
        assert!(!texts.iter().any(|line| line.contains("feat: summarize explorer changes")));
        let output_log_text = explorer_output_log_text();
        assert!(output_log_text.contains("feat: summarize explorer changes"));

        let log_text = sidebar_log_text(&sidebar);
        assert!(log_text.contains("POST http://127.0.0.1:"));
        assert!(log_text.contains(EXPLORER_AI_REQUEST_HEADERS_LABEL));
        assert!(log_text.contains(EXPLORER_AI_REQUEST_PROMPT_LABEL));
        assert!(log_text.contains(&format!("Repository: {}", dir.display())));
        assert!(log_text.contains(EXPLORER_AI_RESPONSE_BODY_LABEL));
        assert!(log_text.contains(EXPLORER_AI_RESPONSE_MESSAGE_LABEL));
        assert!(log_text.contains(EXPLORER_AI_COMMIT_HASH_LABEL));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn undo_last_commit_moves_head_back_and_keeps_changes_staged() {
        let dir = create_temp_dir("explorer-undo-last-commit");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");
        fs::write(dir.join("new.txt"), "new\n").expect("write new file");
        run_git(&dir, &["add", "tracked.txt", "new.txt"]);
        run_git(&dir, &["commit", "-m", "second"]);

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.undo_last_commit();
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        assert!(sidebar.confirmation.is_some());

        let effects = sidebar.confirm_pending_action();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_UNDO_LAST_COMMIT_STARTED_STATUS
        )));

        wait_for_ai_commit_completion(&mut sidebar);

        assert_eq!(run_git_output(&dir, &["log", "-1", "--pretty=%s"]).trim(), "init");
        let status = run_git_output(&dir, &["status", "--porcelain"]);
        assert!(status.contains("M  tracked.txt"));
        assert!(status.contains("A  new.txt"));
        assert!(sidebar_log_text(&sidebar).contains("HEAD"));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn undo_last_commit_and_unstage_all_keeps_changes_unstaged() {
        let dir = create_temp_dir("explorer-undo-last-commit-unstage");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");
        fs::write(dir.join("new.txt"), "new\n").expect("write new file");
        run_git(&dir, &["add", "tracked.txt", "new.txt"]);
        run_git(&dir, &["commit", "-m", "second"]);

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.undo_last_commit_and_unstage_all();
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        assert!(sidebar.confirmation.is_some());

        let effects = sidebar.confirm_pending_action();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_STARTED_STATUS
        )));

        wait_for_ai_commit_completion(&mut sidebar);

        assert_eq!(run_git_output(&dir, &["log", "-1", "--pretty=%s"]).trim(), "init");
        let status = run_git_output(&dir, &["status", "--porcelain"]);
        assert!(status.contains(" M tracked.txt"));
        assert!(status.contains("?? new.txt"));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn undo_last_commit_hard_discards_last_commit_changes() {
        let dir = create_temp_dir("explorer-undo-last-commit-hard");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");
        fs::write(dir.join("new.txt"), "new\n").expect("write new file");
        run_git(&dir, &["add", "tracked.txt", "new.txt"]);
        run_git(&dir, &["commit", "-m", "second"]);

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.undo_last_commit_hard();
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        assert!(sidebar.confirmation.is_some());

        let effects = sidebar.confirm_pending_action();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_UNDO_LAST_COMMIT_HARD_STARTED_STATUS
        )));

        wait_for_ai_commit_completion(&mut sidebar);

        assert_eq!(run_git_output(&dir, &["log", "-1", "--pretty=%s"]).trim(), "init");
        assert_eq!(fs::read_to_string(&tracked).expect("tracked file should exist"), "one\n");
        assert!(!dir.join("new.txt").exists());
        assert!(run_git_output(&dir, &["status", "--porcelain"]).trim().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn revert_to_last_commit_discards_tracked_and_untracked_changes() {
        let dir = create_temp_dir("explorer-revert-last-commit");
        init_git_repo(&dir);
        let tracked = dir.join("tracked.txt");
        fs::write(&tracked, "one\n").expect("write tracked file");
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        fs::write(&tracked, "two\n").expect("rewrite tracked file");
        fs::write(dir.join("draft.txt"), "draft\n").expect("write draft file");
        run_git(&dir, &["add", "tracked.txt"]);

        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.revert_to_last_commit();
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        assert!(sidebar.confirmation.is_some());

        let effects = sidebar.confirm_pending_action();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_REVERT_TO_LAST_COMMIT_STARTED_STATUS
        )));

        wait_for_ai_commit_completion(&mut sidebar);

        assert_eq!(fs::read_to_string(&tracked).expect("tracked file should exist"), "one\n");
        assert!(!dir.join("draft.txt").exists());
        assert!(run_git_output(&dir, &["status", "--porcelain"]).trim().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn fetch_and_merge_main_or_master_falls_back_to_master() {
        let remote = create_temp_dir("explorer-remote-bare");
        run_git(&remote, &["init", "--bare"]);

        let source = create_temp_dir("explorer-remote-source");
        init_git_repo_with_branch(&source, EXPLORER_GIT_MASTER_BRANCH);
        fs::write(source.join("base.txt"), "base\n").expect("write base file");
        run_git(&source, &["add", "base.txt"]);
        run_git(&source, &["commit", "-m", "base"]);
        run_git(&source, &["remote", "add", "origin", remote.to_string_lossy().as_ref()]);
        run_git(&source, &["push", "-u", "origin", EXPLORER_GIT_MASTER_BRANCH]);

        let clone_parent = create_temp_dir("explorer-fetch-merge-clone");
        run_git(
            &clone_parent,
            &["clone", remote.to_string_lossy().as_ref(), "work"],
        );
        let work = clone_parent.join("work");
        run_git(&work, &["config", "user.email", "tests@example.com"]);
        run_git(&work, &["config", "user.name", "Explorer Tests"]);
        run_git(&work, &["switch", "-c", "feature"]);
        fs::write(work.join("feature.txt"), "feature\n").expect("write feature file");
        run_git(&work, &["add", "feature.txt"]);
        run_git(&work, &["commit", "-m", "feature"]);

        fs::write(source.join("upstream.txt"), "upstream\n").expect("write upstream file");
        run_git(&source, &["add", "upstream.txt"]);
        run_git(&source, &["commit", "-m", "upstream"]);
        run_git(&source, &["push", "origin", EXPLORER_GIT_MASTER_BRANCH]);

        let mut sidebar = make_sidebar(&work);
        sidebar.expanded.insert(work.clone());
        sidebar.refresh_git_statuses();

        let effects = sidebar.fetch_and_merge_main_or_master();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_STARTED_STATUS
        )));

        wait_for_ai_commit_completion(&mut sidebar);

        assert!(work.join("upstream.txt").exists());
        let log_text = sidebar_log_text(&sidebar);
        assert!(log_text.contains("git fetch origin main"));
        assert!(log_text.contains("git fetch origin master"));
        assert!(log_text.contains("explorer: merged origin/master into current branch"));

        let _ = fs::remove_dir_all(&work);
        let _ = fs::remove_dir_all(&clone_parent);
        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&remote);
    }
    #[test]
    fn stage_all_and_commit_applies_only_to_selected_tree() {
        let repo_one = create_temp_dir("explorer-scope-repo-one");
        init_git_repo(&repo_one);
        let repo_one_file = repo_one.join("one.txt");
        fs::write(&repo_one_file, "one\n").expect("write repo one file");
        run_git(&repo_one, &["add", "one.txt"]);
        run_git(&repo_one, &["commit", "-m", "init one"]);
        fs::write(&repo_one_file, "one changed\n").expect("rewrite repo one file");

        let repo_two = create_temp_dir("explorer-scope-repo-two");
        init_git_repo(&repo_two);
        let repo_two_file = repo_two.join("two.txt");
        fs::write(&repo_two_file, "two\n").expect("write repo two file");
        run_git(&repo_two, &["add", "two.txt"]);
        run_git(&repo_two, &["commit", "-m", "init two"]);
        fs::write(&repo_two_file, "two changed\n").expect("rewrite repo two file");

        let response_body = serde_json::json!({
            EXPLORER_OLLAMA_RESPONSE_KEY: "chore: commit selected tree"
        })
        .to_string();
        let (endpoint, rx, handle) =
            start_explorer_ollama_test_server(response_body, Duration::from_millis(0));

        let mut config = ExplorerConfig::default();
        config.ai_commit.endpoint = endpoint;
        config.ai_commit.model = "test-model".to_string();
        let mut sidebar = ExplorerSidebar::new(&repo_one, None, config);
        sidebar.roots = vec![repo_one.clone(), repo_two.clone()];
        sidebar.expanded.insert(repo_one.clone());
        sidebar.expanded.insert(repo_two.clone());
        sidebar.schedule_refresh();
        sidebar.drain_refresh_events();

        let second_root_index = sidebar
            .build_entries()
            .iter()
            .position(|entry| matches!(&entry.kind,
                ExplorerEntryKind::Directory { item, root_index, .. } if *root_index == 1 && item.path == repo_two
            ))
            .expect("second tree should be present");
        sidebar.selected = second_root_index;
        sidebar.update_action_root_index();

        let repo_two_git_index = sidebar
            .build_entries()
            .iter()
            .position(|entry| matches!(entry.kind, ExplorerEntryKind::GitActionsToggle { root_index } if root_index == 1))
            .expect("git toggle should exist for repo two");
        sidebar.selected = repo_two_git_index;
        sidebar.update_action_root_index();
        let toggle_effects = sidebar.open_selected_item();
        assert!(toggle_effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearStatus)));

        let texts = sidebar.render_lines(120).iter().map(line_text).collect::<Vec<String>>();
        let repo_two_stage_action_label = build_explorer_scoped_git_action_label(
            EXPLORER_STAGE_ALL_AND_COMMIT_LABEL,
            Some(repo_two.as_path()),
            &sidebar.roots,
        );
        let repo_one_stage_action_label = build_explorer_scoped_git_action_label(
            EXPLORER_STAGE_ALL_AND_COMMIT_LABEL,
            Some(repo_one.as_path()),
            &sidebar.roots,
        );
        assert!(texts.iter().any(|line| line.contains(&repo_two_stage_action_label)));
        assert!(!texts.iter().any(|line| line.contains(&repo_one_stage_action_label)));

        let repo_two_stage_index = sidebar
            .build_entries()
            .iter()
            .position(|entry| matches!(entry.kind, ExplorerEntryKind::StageAllAndCommit { root_index } if root_index == 1))
            .expect("stage action should exist for repo two");
        sidebar.selected = repo_two_stage_index;
        sidebar.update_action_root_index();

        let effects = sidebar.open_selected_item();
        let request_body = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("request body should be received");
        wait_for_ai_commit_completion(&mut sidebar);
        handle.join().expect("server thread should finish");

        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(status) if status == EXPLORER_AI_COMMIT_STARTED_STATUS
        )));
        let request_json: Value =
            serde_json::from_str(&request_body).expect("request body should be valid json");
        let prompt = request_json[EXPLORER_OLLAMA_PROMPT_KEY]
            .as_str()
            .expect("prompt should be present");
        assert!(prompt.contains(&repo_two.display().to_string()));
        assert!(prompt.contains("two.txt"));
        assert!(!prompt.contains("one.txt"));

        assert_eq!(
            run_git_output(&repo_one, &["log", "-1", "--pretty=%s"]).trim(),
            "init one"
        );
        assert_eq!(
            run_git_output(&repo_two, &["log", "-1", "--pretty=%s"]).trim(),
            "chore: commit selected tree"
        );
        assert!(run_git_output(&repo_one, &["status", "--porcelain"]).contains(" M one.txt"));
        assert!(run_git_output(&repo_two, &["status", "--porcelain"]).trim().is_empty());

        let _ = fs::remove_dir_all(&repo_one);
        let _ = fs::remove_dir_all(&repo_two);
    }
    // ── ExplorerSidebar::new ──────────────────────────────────────────────
    #[test]
    fn explorer_sidebar_new_has_defaults() {
        let dir = create_temp_dir("explorer-new");
        let sidebar = make_sidebar(&dir);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.create_mode.is_none());
        assert!(sidebar.create_name.is_empty());
        assert!(!sidebar.new_prefix_pending);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── move_selection ────────────────────────────────────────────────────
    #[test]
    fn explorer_sidebar_navigation_basics() {
        let dir = create_temp_dir("explorer-nav");
        let mut sidebar = make_sidebar(&dir);
        // Selected should be 0 (the root folder itself)
        assert_eq!(sidebar.selected, 0);
        let _ = fs::create_dir(dir.join("a"));
        let _ = fs::create_dir(dir.join("b"));
        sidebar.move_selection(1);
        // Should be 1 (first folder 'a' if root is expanded)
        assert_eq!(sidebar.selected, 1);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn move_selection_negative_clamps_to_zero() {
        let dir = create_temp_dir("explorer-nav-neg");
        fs::write(dir.join("f1.txt"), "").expect("write");
        fs::write(dir.join("f2.txt"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 1;
        sidebar.move_selection(-10);
        assert_eq!(sidebar.selected, 0);
        let _ = fs::remove_dir_all(&dir);
    }
    // ── start_create / cancel_create ─────────────────────────────────────
    #[test]
    fn start_create_sets_mode_and_clears_name() {
        let dir = create_temp_dir("explorer-start-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_name = "old".to_string();
        let effects = sidebar.start_create(ExplorerCreateMode::File);
        assert_eq!(sidebar.create_mode, Some(ExplorerCreateMode::File));
        assert!(sidebar.create_name.is_empty());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn cancel_create_clears_mode_and_name() {
        let dir = create_temp_dir("explorer-cancel-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::Directory);
        sidebar.create_name = "test".to_string();
        let effects = sidebar.cancel_create();
        assert!(sidebar.create_mode.is_none());
        assert!(sidebar.create_name.is_empty());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        let _ = fs::remove_dir_all(&dir);
    }
    // ── submit_create ─────────────────────────────────────────────────────
    #[test]
    fn submit_create_creates_file() {
        let dir = create_temp_dir("explorer-submit-file");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        sidebar.create_name = "new_file.txt".to_string();
        let effects = sidebar.submit_create();
        assert!(dir.join("new_file.txt").exists());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn submit_create_creates_directory() {
        let dir = create_temp_dir("explorer-submit-dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::Directory);
        sidebar.create_name = "new_dir".to_string();
        let _ = sidebar.submit_create();
        assert!(dir.join("new_dir").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn submit_create_without_mode_returns_empty() {
        let dir = create_temp_dir("explorer-submit-nomode");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = None;
        let effects = sidebar.submit_create();
        assert!(effects.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
    // ── create_explorer_entry ─────────────────────────────────────────────
    #[test]
    fn explorer_create_entry_works() {
        let dir = create_temp_dir("explorer-create");
        let config = ExplorerConfig::default();
        let res = create_explorer_entry(&dir, ExplorerCreateMode::Directory, "new_dir", &config);
        assert!(res.is_ok());
        assert!(dir.join("new_dir").is_dir());
        let res2 = create_explorer_entry(&dir, ExplorerCreateMode::File, "new_file", &config);
        assert!(res2.is_ok());
        assert!(dir.join("new_file").is_file());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn create_explorer_entry_rejects_slash_in_name() {
        let dir = create_temp_dir("explorer-create-reject");
        let res = create_explorer_entry(
            &dir,
            ExplorerCreateMode::File,
            "a/b",
            &ExplorerConfig::default(),
        );
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn create_explorer_entry_rejects_empty_name() {
        let dir = create_temp_dir("explorer-create-empty");
        let res = create_explorer_entry(
            &dir,
            ExplorerCreateMode::File,
            "",
            &ExplorerConfig::default(),
        );
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }
    // ── open_selected_item ────────────────────────────────────────────────
    #[test]
    fn open_selected_item_returns_open_file_for_file() {
        let dir = create_temp_dir("explorer-open-file");
        fs::write(dir.join("test.rs"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        // Expand root
        sidebar.expanded.insert(dir.clone());
        // Select the file: 0: root, 1: test.rs
        sidebar.selected = 1;
        let effects = sidebar.open_selected_item();
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, focus: true, add_to_open_editors: true, .. } if path.ends_with("test.rs")
        )));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn open_selected_item_enters_directory_root() {
        let dir = create_temp_dir("explorer-open-dir");
        let sub = dir.join("subdir");
        fs::create_dir(&sub).expect("create dir");
        let mut sidebar = make_sidebar(&dir);
        // Expand root
        sidebar.expanded.insert(dir.clone());
        // Select subdir: 0: root, 1: subdir
        sidebar.selected = 1;
        let effects = sidebar.open_selected_item();
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::SetWorkspaceRoots(roots) if roots == &vec![sub.clone()])));
        assert_eq!(sidebar.roots, vec![sub.clone()]);
        assert!(sidebar.expanded.contains(&sub));
        let _ = fs::remove_dir_all(&dir);
    }
    // ── reveal_path ───────────────────────────────────────────────────────
