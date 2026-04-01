    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::extensions::search::{SearchSidebar, SEARCH_SIDEBAR_EXTENSION_ID};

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

    fn create_test_app(root: &Path) -> App {
        let (output_tx, _) = mpsc::channel();
        let (_, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();

        let mut config = crate::config::Config::default();
        config.commands.sidebar_default.clear();
        config.commands.output_default.clear();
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

