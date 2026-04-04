    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    const GIT_CONFIG_ARG: &str = "config";
    const GIT_INIT_ARG: &str = "init";
    const GIT_LOG_ARG: &str = "log";
    const GIT_LOG_ONELINE_ARG: &str = "--oneline";
    const GIT_LOG_LIMIT_ARG: &str = "-1";
    const GIT_ADD_ARG: &str = "add";
    const GIT_ALL_ARG: &str = "-A";
    const GIT_COMMIT_ARG: &str = "commit";
    const GIT_MESSAGE_ARG: &str = "-m";
    const GIT_REV_PARSE_ARG: &str = "rev-parse";
    const GIT_REV_PARSE_HEAD_ARG: &str = "--abbrev-ref";
    const GIT_HEAD_ARG: &str = "HEAD";
    const GIT_USER_EMAIL_KEY: &str = "user.email";
    const GIT_USER_NAME_KEY: &str = "user.name";
    const TEST_EMAIL: &str = "vimai@example.com";
    const TEST_MESSAGE: &str = "initial commit";
    const TEST_NAME: &str = "VIMAI";

    fn create_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let dir = std::env::current_dir()
            .expect("current dir should be available")
            .join("target")
            .join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    fn create_non_repo_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let current_dir = std::env::current_dir().expect("current dir should be available");
        let base_dir = current_dir
            .parent()
            .expect("workspace parent should exist")
            .join("vimai-test-scratch");
        let dir = base_dir.join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("external test dir should be created");
        dir
    }

    fn create_test_repo(prefix: &str) -> PathBuf {
        let dir = create_test_dir(prefix);
        run_git_capture(&dir, [GIT_INIT_ARG]).expect("git init should succeed");
        run_git_capture(&dir, [GIT_CONFIG_ARG, GIT_USER_EMAIL_KEY, TEST_EMAIL])
            .expect("git user.email should be configured");
        run_git_capture(&dir, [GIT_CONFIG_ARG, GIT_USER_NAME_KEY, TEST_NAME])
            .expect("git user.name should be configured");
        dir
    }

    fn repo_state<'a>(sidebar: &'a GitSidebar, root: &Path) -> Option<&'a GitRepositoryState> {
        sidebar.repos.get(root).and_then(|repo| repo.as_ref())
    }

    fn set_repo_state(sidebar: &mut GitSidebar, repo: GitRepositoryState) {
        sidebar.repos.insert(repo.repo_root.clone(), Some(repo));
    }

    // ── Parser tests ─────────────────────────────────────────────────────────

    #[test]
    fn parse_git_status_collects_branch_and_changes() {
        let repo_root = Path::new("/tmp/repo");
        let parsed = parse_git_status(
            repo_root,
            "## main...origin/main [ahead 2, behind 1]\nM  src/app.rs\n M README.md\n?? extensions/git.rs\n",
            "main\nfeature\n",
        );
        assert_eq!(parsed.branch, "main");
        assert_eq!(parsed.ahead, 2);
        assert_eq!(parsed.behind, 1);
        assert_eq!(
            parsed.branches,
            vec!["main".to_string(), "feature".to_string()]
        );
        assert_eq!(parsed.staged.len(), 1);
        assert_eq!(parsed.unstaged.len(), 2);
        assert_eq!(parsed.staged[0].relative_path, "src/app.rs");
        assert_eq!(parsed.unstaged[1].relative_path, "extensions/git.rs");
    }

    #[test]
    fn parse_branches_filters_empty_lines() {
        let result = parse_branches("main\n  dev  \n\nfeature");
        assert_eq!(result, vec!["main", "dev", "feature"]);
    }

    #[test]
    fn parse_branch_name_strips_various_formats() {
        assert_eq!(parse_branch_name("main"), "main");
        assert_eq!(parse_branch_name("main...origin/main [ahead 1]"), "main");
        assert_eq!(parse_branch_name("main [ahead 1]"), "main");
        assert_eq!(parse_branch_name("No commits yet on main"), "main");
        assert_eq!(parse_branch_name("detached"), "detached");
    }

    #[test]
    fn parse_branch_tracking_returns_ahead_behind() {
        assert_eq!(parse_branch_tracking("main...origin/main [ahead 3, behind 2]"), (3, 2));
        assert_eq!(parse_branch_tracking("main...origin/main [ahead 5]"), (5, 0));
        assert_eq!(parse_branch_tracking("main...origin/main [behind 1]"), (0, 1));
        assert_eq!(parse_branch_tracking("main...origin/main"), (0, 0));
    }

    #[test]
    fn parse_status_path_strips_rename_arrow_and_quotes() {
        assert_eq!(parse_status_path("old.txt -> new.txt"), "new.txt");
        assert_eq!(parse_status_path("src/app.rs"), "src/app.rs");
        assert_eq!(parse_status_path("\"quoted.rs\""), "quoted.rs");
    }

    #[test]
    fn parse_clone_request_parses_url_and_optional_dir() {
        let result = parse_clone_request("https://example.com/repo.git").expect("should parse");
        assert_eq!(result.0, "https://example.com/repo.git");
        assert!(result.1.is_none());

        let result2 = parse_clone_request("https://example.com/repo.git my-dir").expect("should parse");
        assert_eq!(result2.0, "https://example.com/repo.git");
        assert_eq!(result2.1, Some("my-dir".to_string()));

        assert!(parse_clone_request("").is_err());
        assert!(parse_clone_request("   ").is_err());
    }

    // ── Helper function tests ─────────────────────────────────────────────────

    #[test]
    fn build_remote_summary_formats_correctly() {
        assert_eq!(build_remote_summary(0, 0), "");
        assert_eq!(build_remote_summary(1, 0), " | ahead 1");
        assert_eq!(build_remote_summary(0, 2), " | behind 2");
        assert_eq!(build_remote_summary(1, 2), " | ahead 1 behind 2");
    }

    #[test]
    fn display_repo_name_returns_last_path_component() {
        let path = PathBuf::from("/projects/myrepo");
        assert_eq!(display_repo_name(&path), "myrepo");
    }

    #[test]
    fn success_message_uses_first_non_empty_line() {
        let msg = success_message("  some git output  ", "fallback");
        assert!(msg.starts_with(GIT_STATUS_SUCCESS_PREFIX));
        assert!(msg.contains("some git output"));

        let empty_msg = success_message("", "fallback");
        assert!(empty_msg.contains("fallback"));
    }

    #[test]
    fn prompt_prefix_returns_correct_prefix() {
        assert_eq!(prompt_prefix(&GitPromptKind::CommitMessage), GIT_COMMIT_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::BranchName), GIT_BRANCH_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::Clone { recursive: false }), GIT_CLONE_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::Clone { recursive: true }), GIT_CLONE_PROMPT_PREFIX);
    }

    #[test]
    fn build_prompt_line_includes_value_and_hint() {
        let prompt = GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: "my commit".to_string(),
            repo_path: PathBuf::from("/tmp/repo"),
        };
        let line = build_prompt_line(&prompt);
        assert!(line.contains("my commit"));
        assert!(line.contains(GIT_PROMPT_HINT));
        assert!(line.starts_with(GIT_COMMIT_PROMPT_PREFIX));
    }

    #[test]
    fn action_label_maps_all_actions() {
        assert_eq!(action_label(GitAction::Refresh), GIT_REFRESH_LABEL);
        assert_eq!(action_label(GitAction::Fetch), GIT_FETCH_LABEL);
        assert_eq!(action_label(GitAction::Pull), GIT_PULL_LABEL);
        assert_eq!(action_label(GitAction::Push), GIT_PUSH_LABEL);
        assert_eq!(
            action_label(GitAction::FetchAndMergeMainOrMaster),
            GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL,
        );
        assert_eq!(action_label(GitAction::StageAll), GIT_STAGE_ALL_LABEL);
        assert_eq!(action_label(GitAction::UnstageAll), GIT_UNSTAGE_ALL_LABEL);
        assert_eq!(action_label(GitAction::Commit), GIT_COMMIT_LABEL);
        assert_eq!(action_label(GitAction::StageAllAndCommit), GIT_STAGE_ALL_AND_COMMIT_LABEL);
        assert_eq!(action_label(GitAction::UndoLastCommit), GIT_UNDO_LAST_COMMIT_LABEL);
        assert_eq!(
            action_label(GitAction::UndoLastCommitAndUnstageAll),
            GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL,
        );
        assert_eq!(
            action_label(GitAction::UndoLastCommitHard),
            GIT_UNDO_LAST_COMMIT_HARD_LABEL,
        );
        assert_eq!(
            action_label(GitAction::RevertToLastCommit),
            GIT_REVERT_TO_LAST_COMMIT_LABEL,
        );
        assert_eq!(action_label(GitAction::NewBranch), GIT_NEW_BRANCH_LABEL);
        assert_eq!(action_label(GitAction::SearchBranches), GIT_SEARCH_BRANCHES_LABEL);
        assert_eq!(action_label(GitAction::Clone), GIT_CLONE_LABEL);
        assert_eq!(action_label(GitAction::CloneRecursive), GIT_CLONE_RECURSIVE_LABEL);
    }

    #[test]
    fn resolve_git_ai_commit_config_prefers_explorer_model_and_aicoder_endpoint() {
        let git_ai_commit = GitAiCommitConfig::default();
        let explorer_ai_commit = GitAiCommitConfig {
            endpoint: String::new(),
            model: "qwen3.5:0.8b".to_string(),
            use_thinking_model: false,
            timeout_secs: GIT_AI_COMMIT_TIMEOUT_SECS,
        };
        let aicoder = crate::config::AicoderConfig {
            endpoint: "http://127.0.0.1:11434/api/generate".to_string(),
            ..Default::default()
        };

        let resolved = resolve_git_ai_commit_config(&git_ai_commit, &explorer_ai_commit, &aicoder);

        assert_eq!(resolved.endpoint, aicoder.endpoint);
        assert_eq!(resolved.model, "qwen3.5:0.8b");
        assert!(!resolved.use_thinking_model);
        assert_eq!(resolved.timeout_secs, GIT_AI_COMMIT_TIMEOUT_SECS);
    }

    #[test]
    fn is_plain_text_input_behaviour() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }

    // ── GitSidebar navigation tests ───────────────────────────────────────────

