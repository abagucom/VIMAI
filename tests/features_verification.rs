use std::fs;
use tempfile::tempdir;

use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::layout::{collect_leaf_ids, LayoutNode, SplitDirection};
use vimai::plugins::SidebarCommand;

#[test]
fn test_comprehensive_vimai_features() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();

    let mut app = VimaiApp::new(cwd).expect("App should initialize cleanly");

    // =========================================================================
    // 1. Verifying Layout & Panes
    // =========================================================================
    let mut leaf_ids = Vec::new();
    collect_leaf_ids(&app.layout, &mut leaf_ids);
    assert_eq!(leaf_ids.len(), 2, "Default layout contains exactly 2 panes");
    assert!(
        leaf_ids.contains(&PRIMARY_PANE_ID),
        "Layout contains PRIMARY_PANE_ID"
    );
    assert!(
        leaf_ids.contains(&SECONDARY_PANE_ID),
        "Layout contains SECONDARY_PANE_ID"
    );

    match app.layout {
        LayoutNode::Split { direction, .. } => {
            assert_eq!(
                direction,
                SplitDirection::Horizontal,
                "Default layout is split horizontally"
            );
        }
        _ => panic!("Expected Split node for root layout"),
    }

    let primary_label = VimaiApp::build_pane_label(PRIMARY_PANE_ID, false);
    let secondary_label = VimaiApp::build_pane_label(SECONDARY_PANE_ID, false);
    assert!(primary_label.contains("EDITOR"));
    assert!(secondary_label.contains("TERMINAL"));

    // =========================================================================
    // 2. Verifying Sidebar NAV & Registered Plugins
    // =========================================================================
    let all_plugins = app.sidebar_host.get_all_plugin_ids();
    assert!(!all_plugins.contains(&"output".to_string()));
    assert!(!all_plugins.contains(&"history_memory".to_string()));
    assert!(all_plugins.contains(&"explorer".to_string()));
    assert!(all_plugins.contains(&"search".to_string()));
    assert!(all_plugins.contains(&"file_search".to_string()));
    assert!(all_plugins.contains(&"git".to_string()));
    assert!(all_plugins.contains(&"aicoder".to_string()));
    assert!(all_plugins.contains(&"layout".to_string()));
    assert!(all_plugins.contains(&"command_palette".to_string()));

    let search_idx = all_plugins.iter().position(|p| p == "search").unwrap();
    let file_search_idx = all_plugins
        .iter()
        .position(|p| p == "file_search")
        .unwrap();
    assert!(
        search_idx < file_search_idx,
        "Search should be ordered above File Search"
    );

    // =========================================================================
    // 3. Verifying Focus Cycling (Tab / Shift+Tab)
    // =========================================================================
    let focus_targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    assert_eq!(
        focus_targets,
        vec![
            "sidebarNav".to_string(),
            "sidebar".to_string(),
            PRIMARY_PANE_ID.to_string(),
            SECONDARY_PANE_ID.to_string()
        ]
    );

    // Cycle forward
    app.focused = "sidebarNav".to_string();
    app.focus_next_pane();
    assert_eq!(app.focused, "sidebar");

    app.focus_next_pane();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    app.focus_next_pane();
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    app.focus_next_pane();
    assert_eq!(app.focused, "sidebarNav");

    // Cycle backward
    app.focus_previous_pane();
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    app.focus_previous_pane();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    app.focus_previous_pane();
    assert_eq!(app.focused, "sidebar");

    app.focus_previous_pane();
    assert_eq!(app.focused, "sidebarNav");

    // =========================================================================
    // 4. Verifying Multi-Root Workspaces
    // =========================================================================
    let external_dir = tempdir().unwrap();
    let ext_file = external_dir.path().join("external_sample.rs");
    fs::write(&ext_file, "fn external() {}\n").unwrap();

    let new_roots = vec![cwd.to_path_buf(), external_dir.path().to_path_buf()];
    app.workspace_roots = new_roots.clone();
    app.sidebar_host.notify_roots_changed(&new_roots);

    app.sidebar_host.activate_view("file_search");
    if let Some(fs_plugin) = app.sidebar_host.get_plugin_mut("file_search") {
        let lines = fs_plugin.render_lines(40);
        assert!(lines
            .iter()
            .any(|l| l.contains("external_sample.rs")));
    }

    // 4.1 Test Remove Folder from Workspace
    app.apply_sidebar_command(SidebarCommand::RemoveFolderFromWorkspace(Some(
        external_dir.path().to_path_buf(),
    )));
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(app.workspace_roots[0], cwd);
    assert!(app.status_message.as_ref().unwrap().contains("Removed"));

    // Attempting to remove the only remaining workspace root is prevented
    app.apply_sidebar_command(SidebarCommand::RemoveFolderFromWorkspace(None));
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app
        .status_message
        .as_ref()
        .unwrap()
        .contains("Workspace must contain at least one folder"));
}
