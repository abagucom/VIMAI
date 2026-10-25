use ratatui::layout::Rect;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::plugins::SidebarCommand;

pub fn verify_ui_clicks(app: &mut VimaiApp) {
    // 1.1 Click Primary Pane (EDITOR)
    app.focused = PRIMARY_PANE_ID.to_string();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    let label = VimaiApp::build_pane_label(PRIMARY_PANE_ID, true);
    assert!(label.contains("EDITOR"));
    assert!(label.starts_with(" *"));

    // 1.2 Click Secondary Pane (TERMINAL)
    app.focused = SECONDARY_PANE_ID.to_string();
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    let sec_label = VimaiApp::build_pane_label(SECONDARY_PANE_ID, true);
    assert!(sec_label.contains("TERMINAL"));
    assert!(sec_label.starts_with(" *"));

    // 1.3 Click ICONS sidebarNav
    app.focused = "sidebarNav".to_string();
    assert_eq!(app.focused, "sidebarNav");
    let icons_label = VimaiApp::build_sidebar_panel_label("ICONS", true);
    assert!(icons_label.contains("ICONS"));
    assert!(icons_label.starts_with(" *"));

    // 1.4 Click NAV sidebar
    app.focused = "sidebar".to_string();
    assert_eq!(app.focused, "sidebar");
    let nav_label = VimaiApp::build_sidebar_panel_label("NAV", true);
    assert!(nav_label.contains("NAV"));
    assert!(nav_label.starts_with(" *"));

    let exp_nav_label = VimaiApp::build_nav_sidebar_label("explorer", true);
    assert_eq!(exp_nav_label, " * NAV-EXPLORER ");
    let search_nav_label = VimaiApp::build_nav_sidebar_label("search", false);
    assert_eq!(search_nav_label, "   NAV-SEARCH ");
    let git_nav_label = VimaiApp::build_nav_sidebar_label("git", true);
    assert_eq!(git_nav_label, " * NAV-GIT ");

    // Verify 5% icons, 20% nav, 75% panes layout
    let (icons_box, nav_box, panes_box) = VimaiApp::compute_body_layout(Rect::new(0, 0, 100, 40));
    assert_eq!(icons_box.width, 5);
    assert_eq!(nav_box.width, 20);
    assert_eq!(panes_box.width, 75);

    // 1.5 Click each icon item in ICONS sidebar
    let all_plugin_ids = app.sidebar_host.get_all_plugin_ids();
    for id in &all_plugin_ids {
        app.sidebar_host.activate_view(id);
        assert_eq!(app.sidebar_host.get_active_view_id(), id);
        let dynamic_nav = VimaiApp::build_nav_sidebar_label(id, true);
        assert!(dynamic_nav.starts_with(" * NAV-"));
        let lines = app.sidebar_host.render_active_lines(40);
        assert!(!lines.is_empty(), "View '{}' should render lines", id);
    }

    // 1.6 Click items inside Command Palette
    app.sidebar_host.activate_view("command_palette");
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");

    let cmd_plugin = app
        .sidebar_host
        .get_plugin_mut("command_palette")
        .expect("Command palette should exist");

    // Item 5 is init_script.sh
    let init_cmds = cmd_plugin.execute_by_index(5, &app.config);
    assert_eq!(init_cmds.len(), 1);
    match &init_cmds[0] {
        SidebarCommand::ExecuteScript(path) => {
            assert!(
                path.to_string_lossy().ends_with("init_script.sh"),
                "Path should end with init_script.sh, got {:?}",
                path
            );
        }
        _ => panic!("Expected ExecuteScript command"),
    }

    // Item 6 -> OpenFolderInNewWindow(None)
    let cmds6 = cmd_plugin.execute_by_index(6, &app.config);
    assert_eq!(cmds6, vec![SidebarCommand::OpenFolderInNewWindow(None)]);

    // Item 7 -> RenameFile(None)
    let cmds7 = cmd_plugin.execute_by_index(7, &app.config);
    assert_eq!(cmds7, vec![SidebarCommand::RenameFile(None)]);

    // Item 8 -> RenameFolder(None)
    let cmds8 = cmd_plugin.execute_by_index(8, &app.config);
    assert_eq!(cmds8, vec![SidebarCommand::RenameFolder(None)]);

    // Item 9 -> CreateFile
    let cmds9 = cmd_plugin.execute_by_index(9, &app.config);
    assert_eq!(cmds9, vec![SidebarCommand::CreateFile]);

    // Item 10 -> CreateFolder
    let cmds10 = cmd_plugin.execute_by_index(10, &app.config);
    assert_eq!(cmds10, vec![SidebarCommand::CreateFolder]);

    // Item 11 -> DeleteSelected
    let cmds11 = cmd_plugin.execute_by_index(11, &app.config);
    assert_eq!(cmds11, vec![SidebarCommand::DeleteSelected]);

    // Item 12 -> RestoreDeleted
    let cmds12 = cmd_plugin.execute_by_index(12, &app.config);
    assert_eq!(cmds12, vec![SidebarCommand::RestoreDeleted]);

    // Item 0 -> OpenExternalFilePicker
    let cmds0 = cmd_plugin.execute_by_index(0, &app.config);
    assert_eq!(cmds0, vec![SidebarCommand::OpenExternalFilePicker]);

    // Item 1 -> OpenExternalFolderPicker
    let cmds1 = cmd_plugin.execute_by_index(1, &app.config);
    assert_eq!(cmds1, vec![SidebarCommand::OpenExternalFolderPicker]);

    // Item 2 -> Add Folder picker (OpenExternalFolderPicker)
    let cmds2 = cmd_plugin.execute_by_index(2, &app.config);
    assert_eq!(cmds2, vec![SidebarCommand::OpenExternalFolderPicker]);

    // Item 3 -> RemoveFolderFromWorkspace
    let cmds3 = cmd_plugin.execute_by_index(3, &app.config);
    assert_eq!(cmds3, vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);

    // Item 4 -> OpenWorkspacePicker
    let cmds4 = cmd_plugin.execute_by_index(4, &app.config);
    assert_eq!(cmds4, vec![SidebarCommand::OpenWorkspacePicker]);

    // 1.7 Click items inside Layout Plugin
    app.sidebar_host.activate_view("layout");
    let layout_plugin = app
        .sidebar_host
        .get_plugin_mut("layout")
        .expect("Layout plugin should exist");

    assert_eq!(
        layout_plugin.execute_by_index(0, &app.config),
        vec![SidebarCommand::SplitVertical]
    );
    assert_eq!(
        layout_plugin.execute_by_index(1, &app.config),
        vec![SidebarCommand::SplitHorizontal]
    );
    assert_eq!(
        layout_plugin.execute_by_index(2, &app.config),
        vec![SidebarCommand::ClosePane]
    );
    assert_eq!(
        layout_plugin.execute_by_index(3, &app.config),
        vec![SidebarCommand::NewTab]
    );
    assert_eq!(
        layout_plugin.execute_by_index(4, &app.config),
        vec![SidebarCommand::ResizeWidthIncrease]
    );
    assert_eq!(
        layout_plugin.execute_by_index(5, &app.config),
        vec![SidebarCommand::ResizeWidthDecrease]
    );
    assert_eq!(
        layout_plugin.execute_by_index(6, &app.config),
        vec![SidebarCommand::ResizeHeightIncrease]
    );
    assert_eq!(
        layout_plugin.execute_by_index(7, &app.config),
        vec![SidebarCommand::ResizeHeightDecrease]
    );
    assert_eq!(
        layout_plugin.execute_by_index(8, &app.config),
        vec![SidebarCommand::ResetLayout]
    );

    // 1.8 Explorer File Action Buttons moved to Command Palette
    app.sidebar_host.activate_view("explorer");
    let explorer_lines = app.sidebar_host.render_active_lines(40);
    assert!(!explorer_lines.iter().any(|l| l.contains("+ New File")));
    assert!(!explorer_lines.iter().any(|l| l.contains("+ New Folder")));
    assert!(!explorer_lines.iter().any(|l| l.contains("🗑 Delete")));
    assert!(!explorer_lines.iter().any(|l| l.contains("↺ Restore Deleted")));
    assert!(!explorer_lines.iter().any(|l| l.contains("📁 Open Folder")));
    assert!(!explorer_lines
        .iter()
        .any(|l| l.contains("＋ Add Folder to Workspace")));
    assert!(!explorer_lines
        .iter()
        .any(|l| l.contains("− Remove Folder from Workspace")));
    assert!(!explorer_lines
        .iter()
        .any(|l| l.contains("Remove External Folder")));
}

