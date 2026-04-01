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

    // ── State tests ───────────────────────────────────────────────────────────

