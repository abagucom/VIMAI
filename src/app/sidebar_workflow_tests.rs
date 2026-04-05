    use super::*;
    use std::{
        fs,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    #[cfg(unix)]
    use std::os::unix::fs::{symlink, PermissionsExt};

    use crate::extensions::search::SEARCH_SIDEBAR_EXTENSION_ID;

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

    #[cfg(unix)]
    fn write_executable_script(path: &Path, content: &str) {
        fs::write(path, content).expect("script should be written");
        let mut permissions = fs::metadata(path)
            .expect("script metadata should be available")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("script should be executable");
    }

    #[cfg(unix)]
    fn wait_for_pane_output(app: &mut App, pane_id: PaneId, needle: &str) -> String {
        for _ in 0..120 {
            app.drain_output();
            if let Some(session) = app.panes.get(&pane_id) {
                let output = session.lines.iter().cloned().collect::<Vec<String>>().join("\n");
                if output.contains(needle) {
                    return output;
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }

        app.panes
            .get(&pane_id)
            .map(|session| session.lines.iter().cloned().collect::<Vec<String>>().join("\n"))
            .unwrap_or_default()
    }

    fn create_test_app(root: &Path) -> App {
        let (output_tx, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();

        let mut config = crate::config::Config::default();
        config.commands.sidebar_default.clear();
        config.commands.output_default.clear();
        config.commands.expand_placeholders(
            &config.neovim.build_launch_command(),
            &config.neovim.base_command,
        );
        config.finalize_for_workspace(root);
        config.shortcuts.base_shortcut = "alt".to_string();
        config.shortcuts.nav_up = crate::config::ShortcutBindings::new(&["k", "up"]);
        config.shortcuts.nav_down = crate::config::ShortcutBindings::new(&["j", "down"]);
        config.shortcuts.nav_open = crate::config::ShortcutBindings::new(&["enter", "right"]);
        config.shortcuts.expand_placeholders();

        let mut app = App {
            config: config.clone(),
            state: AppState::new(persisted.clone(), root),
            state_path: PathBuf::new(),
            cwd: root.to_path_buf(),
            shell: String::new(),
            layout: default_layout_tree(),
            panes: BTreeMap::new(),
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 100, 40),
            status_message: String::new(),
            show_shortcuts_help: false,
            shortcuts_help_selected: 0,
            sidebar: crate::extensions::SidebarHost::new(root, &persisted, &config),
            output_sidebar: crate::extensions::OutputSidebar::new_with_view_order(&[], None),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
            last_output_selected: None,
            file_search_popup: crate::extensions::file_search::FileSearchPopup::new(
                root.to_path_buf(),
            ),
            last_log_poll: Instant::now(),
        };
        app.state.focused = SIDEBAR_PANE_ID;
        app
    }

    fn select_sidebar_view(app: &mut App, target_view_id: &str) {
        app.state.focused = NAV_PANE_ID;
        let view_ids = app.sidebar.view_ids();
        let target_index = view_ids
            .iter()
            .position(|view_id| view_id == target_view_id)
            .expect("target sidebar view should exist");

        loop {
            let selected_view_id = app.sidebar.nav_selected_view_id().to_string();
            if selected_view_id == target_view_id {
                break;
            }

            let current_index = view_ids
                .iter()
                .position(|view_id| view_id == &selected_view_id)
                .expect("selected sidebar view should exist");
            let key = if current_index < target_index {
                KeyCode::Char('j')
            } else {
                KeyCode::Char('k')
            };
            assert!(!app.handle_normal_key(key, KeyModifiers::NONE));
        }
    }

    fn focus_search_sidebar(app: &mut App) {
        select_sidebar_view(app, SEARCH_SIDEBAR_EXTENSION_ID);
        assert!(!app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.sidebar.active_view_id(), SEARCH_SIDEBAR_EXTENSION_ID);
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn sidebar_host_starts_on_first_available_view() {
        let app = create_test_app(Path::new("/"));
        let expected_view_id = app
            .sidebar
            .view_ids()
            .first()
            .cloned()
            .expect("sidebar host should expose at least one view");
        assert_eq!(app.sidebar.active_view_id(), expected_view_id);
        assert_eq!(app.sidebar.nav_selected_view_id(), expected_view_id);
    }

    #[test]
    fn nav_panel_jk_and_enter_activate_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));

        focus_search_sidebar(&mut app);
    }

    #[test]
    fn output_navigation_does_not_change_nav_selection() {
        let mut app = create_test_app(Path::new("/"));

        let before = app.sidebar.nav_selected_view_id().to_string();

        app.state.focused = OUTPUT_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE));
        assert!(!app.handle_normal_key(KeyCode::Char('k'), KeyModifiers::NONE));

        let after = app.sidebar.nav_selected_view_id().to_string();
        assert_eq!(before, after);
    }

    #[test]
    fn nav_panel_click_switches_to_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;
        let (column, row) = nav_click_position_for_view(&app, SEARCH_SIDEBAR_EXTENSION_ID);

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });

        assert_eq!(app.sidebar.active_view_id(), SEARCH_SIDEBAR_EXTENSION_ID);
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn search_sidebar_typing_populates_results() {
        let root = create_test_dir("search-sidebar-typing");
        fs::write(root.join("main.rs"), "fn app_main() {}\n").expect("fixture should exist");
        let mut app = create_test_app(&root);

        focus_search_sidebar(&mut app);

        assert!(!app.handle_normal_key(KeyCode::Char('a'), KeyModifiers::NONE));
        let lines = app
            .sidebar
            .active_lines(80)
            .into_iter()
            .map(|line| line.to_string())
            .collect::<Vec<String>>();
        assert!(lines.iter().any(|line| line.contains("search: a_")));
        assert!(lines.iter().any(|line| line.contains("main.rs")));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_persisted_state_uses_generic_sidebar_fields() {
        let mut app = create_test_app(Path::new("/"));
        let initial_view_id = app.sidebar.active_view_id().to_string();

        focus_search_sidebar(&mut app);

        let persisted = app.build_persisted_state();
        assert_eq!(persisted.sidebar_active_view, SEARCH_SIDEBAR_EXTENSION_ID);
        assert!(persisted
            .sidebar_extension_state
            .contains_key(&initial_view_id));
        assert!(persisted
            .sidebar_extension_state
            .contains_key(SEARCH_SIDEBAR_EXTENSION_ID));
    }

    #[test]
    fn focused_command_label_uses_sidebar_host_labels() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;
        assert_eq!(app.focused_command_label(), app.sidebar.nav_command_label());

        focus_search_sidebar(&mut app);
        assert_eq!(
            app.focused_command_label(),
            app.sidebar.active_command_label()
        );
    }

    #[test]
    fn handle_mouse_event_focuses_pane_on_left_click() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 75,
            row: 10,
            modifiers: KeyModifiers::NONE,
        });

        assert_eq!(app.state.focused, FILE_OPEN_TARGET_PANE_ID);
    }

    #[test]
    fn handle_mouse_event_drags_split_to_resize() {
        let mut app = create_test_app(Path::new("/"));
        let boundary_column = (0..app.last_area.width)
            .find(|column| app.find_split_boundary_index(*column, 15).is_some())
            .expect("default layout should expose a draggable split boundary");

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: boundary_column,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_some());

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Drag(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_none());
    }

    #[test]
    fn handle_mouse_event_ignores_right_click() {
        let mut app = create_test_app(Path::new("/"));
        app.drag_split_index = Some(5);

        let handled = app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: 10,
            row: 10,
            modifiers: KeyModifiers::NONE,
        });

        assert!(!handled);
        assert_eq!(app.drag_split_index, Some(5));
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(
            crate::neovim::build_open_command("nvim", Path::new("")),
            "nvim ''"
        );
        assert_eq!(
            crate::neovim::build_open_command("nvim", Path::new("plain")),
            "nvim 'plain'"
        );
        assert_eq!(
            crate::neovim::build_open_command("nvim", Path::new("a'b")),
            "nvim 'a'\\''b'"
        );
    }

    #[test]
    fn build_nvim_open_command_quotes_paths() {
        let command = build_nvim_open_command(Path::new("dir with space/it's.rs"));
        assert_eq!(command, "NVIM_APPNAME=vimai nvim -p 'dir with space/it'\\''s.rs'");
    }

    #[test]
    fn command_program_name_skips_env_assignments() {
        assert_eq!(
            command_program_name("NVIM_APPNAME=vimai /usr/bin/nvim -p"),
            Some("nvim".to_string())
        );
        assert_eq!(command_program_name("-bash"), Some("bash".to_string()));
        assert_eq!(
            command_program_name("/bin/bash -lc ls"),
            Some("bash".to_string())
        );
    }

    #[test]
    fn command_matches_shell_accepts_interpreter_wrapped_shell_script() {
        assert!(command_matches_shell(
            "/bin/sh /tmp/vimai-test/bash",
            "/tmp/vimai-test/bash"
        ));
        assert!(!command_matches_shell(
            "nvim /tmp/vimai-test/bash",
            "/tmp/vimai-test/bash"
        ));
    }

    #[test]
    fn build_nvim_pane_open_command_escapes_vimscript_paths() {
        let preview = build_nvim_pane_open_command(Path::new("dir with space/it's.rs"), false);
        let open_editor = build_nvim_pane_open_command(Path::new("dir with space/it's.rs"), true);

        assert_eq!(
            preview,
            "\u{1b}:execute 'hide edit ' . fnameescape('dir with space/it''s.rs')"
        );
        assert_eq!(
            open_editor,
            "\u{1b}:execute 'tab drop ' . fnameescape('dir with space/it''s.rs')"
        );
    }

    #[test]
    fn open_file_in_target_pane_reuses_existing_nvim_like_process() {
        let root = create_test_dir("reuse-existing-nvim-like-process");
        let fake_nvim = root.join("nvim");
        let path = root.join("preview.rs");

        symlink("/bin/cat", &fake_nvim).expect("fake nvim symlink should be created");
        fs::write(&path, "fn main() {}\n").expect("preview file should be written");

        let mut app = create_test_app(&root);
        let session = create_pane_session_direct(
            FILE_OPEN_TARGET_PANE_ID,
            fake_nvim.to_string_lossy().as_ref(),
            &root,
            app.output_tx.clone(),
        )
        .expect("pane session should be created");
        let original_pid = session
            .child
            .process_id()
            .expect("fake nvim pid should be available");
        app.panes.insert(FILE_OPEN_TARGET_PANE_ID, session);

        app.open_file_in_target_pane(&path, false, false);

        let updated_pid = app
            .panes
            .get(&FILE_OPEN_TARGET_PANE_ID)
            .and_then(|session| session.child.process_id())
            .expect("fake nvim pid should still be available");
        assert_eq!(updated_pid, original_pid);

        app.shutdown_panes();
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn run_command_in_pane_supports_env_prefixed_direct_command() {
        let root = create_test_dir("env-prefixed-direct-command");
        let fake_nvim = root.join("nvim");
        let path = root.join("direct.rs");

        fs::write(&path, "fn main() {}\n").expect("direct file should be written");
        write_executable_script(
            &fake_nvim,
            "#!/bin/sh\nprintf 'FAKE_NVIM:%s:%s\\n' \"$NVIM_APPNAME\" \"$*\"\n",
        );

        let mut app = create_test_app(&root);
        let command = format!(
            "NVIM_APPNAME=vimai {} -p {}",
            fake_nvim.to_string_lossy(),
            path.to_string_lossy()
        );

        app.run_command_in_pane(FILE_OPEN_TARGET_PANE_ID, &command, false);

        let output = wait_for_pane_output(
            &mut app,
            FILE_OPEN_TARGET_PANE_ID,
            &format!("FAKE_NVIM:vimai:-p {}", path.to_string_lossy()),
        );

        assert!(output.contains(&format!(
            "FAKE_NVIM:vimai:-p {}",
            path.to_string_lossy()
        )));

        app.shutdown_panes();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_active_pane_command_prefers_live_shell_over_stale_nvim_label() {
        let root = create_test_dir("stale-nvim-label");
        let shell = resolve_shell();
        let (output_tx, _) = mpsc::channel();
        let stale_path = root.join("stale.rs");
        let mut session = create_pane_session(
            FILE_OPEN_TARGET_PANE_ID,
            &shell,
            "",
            &root,
            output_tx,
        )
        .expect("shell pane session should be created");
        session.last_command = build_nvim_open_command(&stale_path);

        let active_command =
            resolve_active_pane_command(&session).expect("active command should resolve");

        assert!(command_matches_shell(&active_command, &shell));

        let _ = session.child.kill();
        let _ = session.child.wait();
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn open_file_in_target_pane_ignores_stale_nvim_label_after_quit() {
        let root = create_test_dir("stale-nvim-label-open");
        let fake_shell = root.join("bash");
        let fake_nvim = root.join("nvim");
        let stale_path = root.join("stale.rs");
        let path = root.join("fresh.rs");

        fs::write(&stale_path, "stale\n").expect("stale file should be written");
        fs::write(&path, "fresh\n").expect("fresh file should be written");

        write_executable_script(
            &fake_shell,
            &format!(
                "#!/bin/sh\nPATH='{}':$PATH\nexport PATH\nexec /bin/bash \"$@\"\n",
                root.to_string_lossy()
            ),
        );
        write_executable_script(
            &fake_nvim,
            "#!/bin/sh\nprintf 'FAKE_NVIM:%s\\n' \"$*\"\n",
        );

        let mut app = create_test_app(&root);
        app.shell = fake_shell.to_string_lossy().to_string();
        let mut session = create_pane_session(
            FILE_OPEN_TARGET_PANE_ID,
            &app.shell,
            "",
            &root,
            app.output_tx.clone(),
        )
        .expect("shell pane session should be created");
        session.last_command = build_nvim_open_command(&stale_path);
        app.panes.insert(FILE_OPEN_TARGET_PANE_ID, session);

        app.open_file_in_target_pane(&path, false, false);

        let output = wait_for_pane_output(
            &mut app,
            FILE_OPEN_TARGET_PANE_ID,
            &format!("FAKE_NVIM:-p {}", path.to_string_lossy()),
        );

        assert!(output.contains(&format!("FAKE_NVIM:-p {}", path.to_string_lossy())));
        assert!(!output.contains("syntax error near unexpected token"));

        app.shutdown_panes();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_sidebar_open_does_not_track_open_file() {
        let root = create_test_dir("preview-sidebar-open");
        let path = root.join("preview.rs");
        fs::write(&path, "fn main() {}\n").expect("preview file should be written");

        let mut app = create_test_app(&root);
        app.apply_sidebar_effects(vec![crate::extensions::SidebarEffect::OpenFile {
            path: path.clone(),
            line_number: None,
            focus: false,
            add_to_open_editors: false,
        }]);

        assert!(!app.sidebar.has_open_file(&path));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn focused_sidebar_open_tracks_open_file() {
        let root = create_test_dir("focused-sidebar-open");
        let path = root.join("focused.rs");
        fs::write(&path, "fn main() {}\n").expect("focused file should be written");

        let mut app = create_test_app(&root);
        app.apply_sidebar_effects(vec![crate::extensions::SidebarEffect::OpenFile {
            path: path.clone(),
            line_number: None,
            focus: true,
            add_to_open_editors: true,
        }]);

        assert!(app.sidebar.has_open_file(&path));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn background_sidebar_open_tracks_open_file_without_focusing_target() {
        let root = create_test_dir("background-sidebar-open");
        let path = root.join("background.rs");
        fs::write(&path, "fn main() {}\n").expect("background file should be written");

        let mut app = create_test_app(&root);
        app.state.focused = SIDEBAR_PANE_ID;
        app.apply_sidebar_effects(vec![crate::extensions::SidebarEffect::OpenFile {
            path: path.clone(),
            line_number: None,
            focus: false,
            add_to_open_editors: true,
        }]);

        assert!(app.sidebar.has_open_file(&path));
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
        let _ = fs::remove_dir_all(&root);
    }

