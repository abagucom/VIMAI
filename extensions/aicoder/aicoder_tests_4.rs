    #[test]
    fn resolve_workspace_path_rejects_relative_parent_traversal() {
        let root = create_test_dir();
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path("../secret.txt", CODER_ATTACH_ERROR)
            .expect_err("parent traversal should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_PARENT_DIR_ERROR));
    }

    #[test]
    fn resolve_workspace_path_rejects_absolute_path_outside_workspace() {
        let root = create_test_dir();
        let outside = create_test_dir();
        let outside_file = outside.join(TEST_FILE_NAME);
        fs::write(&outside_file, TEST_ATTACHMENT_TEXT).expect("outside attachment should exist");
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path(&outside_file.display().to_string(), CODER_ATTACH_ERROR)
            .expect_err("outside workspace path should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_OUTSIDE_WORKSPACE_ERROR));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_workspace_path_rejects_symlink_escape() {
        use std::os::unix::fs::symlink;

        let root = create_test_dir();
        let outside = create_test_dir();
        symlink(&outside, root.join("escape")).expect("symlink should be created");
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path("escape/new.txt", CODER_ATTACH_ERROR)
            .expect_err("symlink escape should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_OUTSIDE_WORKSPACE_ERROR));
    }
