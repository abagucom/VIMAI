use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use ratatui::layout::Rect;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::plugins::SidebarCommand;

#[test]
fn test_exhaustive_ui_clicks_and_shortcuts() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();

    // Create a dummy init_script.sh
    let init_script = cwd.join("init_script.sh");
    fs::write(&init_script, "#!/bin/bash\necho init\n").unwrap();

    let mut app = VimaiApp::new(cwd).expect("App initialization should succeed");

    // =========================================================================
    // SECTION 1: VISITING THE UI & CLICKING EVERYWHERE
    // =========================================================================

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
        SidebarCommand::OpenFile { path, .. } => {
            assert!(
                path.to_string_lossy().ends_with("init_script.sh"),
                "Path should end with init_script.sh, got {:?}",
                path
            );
        }
        _ => panic!("Expected OpenFile command"),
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

    // =========================================================================
    // SECTION 2: TESTING ALL KEYBOARD SHORTCUTS IN CONFIG
    // =========================================================================

    // 2.1 Command Palette Shortcuts
    // ctrl+shift+p
    app.handle_key_event(
        KeyCode::Char('p'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");
    assert_eq!(app.focused, "sidebar");

    // alt+shift+p
    app.sidebar_host.activate_view("explorer");
    app.handle_key_event(KeyCode::Char('p'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");

    // 2.2 File Search Shortcut (ctrl+e)
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");

    // 2.3 Search Shortcut (ctrl+shift+f)
    app.handle_key_event(
        KeyCode::Char('f'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    // 2.4 Explorer Shortcut (ctrl+shift+e)
    app.handle_key_event(
        KeyCode::Char('e'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");

    // 2.5 Open Folder in New Window Shortcut (ctrl+o)
    assert!(!app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.open_folder_popup.is_visible);

    // 2.6 New File Shortcut (ctrl+n) and Save File Shortcut (ctrl+s)
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // 2.7 Help Overlay Shortcut (alt+shift+m)
    assert!(!app.help_visible);
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert!(app.help_visible);
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert!(!app.help_visible);

    // 2.8 Save Workspace Shortcut (alt+shift+s)
    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert!(cwd.join(".vimai-state.json").exists());

    // 2.9 Pane Management Shortcuts
    let initial_count = app.panes.len();
    // Split Vertical (alt+shift+v)
    app.handle_key_event(KeyCode::Char('v'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.panes.len(), initial_count + 1);

    // Split Horizontal (alt+shift+space)
    let count_after_v = app.panes.len();
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.panes.len(), count_after_v + 1);

    // New Tab (alt+shift+t)
    let count_after_h = app.panes.len();
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.panes.len(), count_after_h + 1);

    // Close Pane (ctrl+w and alt+shift+w)
    let count_before_close = app.panes.len();
    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(app.panes.len(), count_before_close - 1);

    let count_before_close2 = app.panes.len();
    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.panes.len(), count_before_close2 - 1);

    // Reset Layout (alt+shift+r)
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert!(app.panes.contains_key(&SECONDARY_PANE_ID));

    // Resize Shortcuts (dispatch without panic)
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    app.handle_key_event(KeyCode::Char('h'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::ALT | KeyModifiers::SHIFT);

    // Focus Next (alt+shift+n) and Focus Previous (alt+shift+b)
    app.focused = "sidebarNav".to_string();
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebar");

    app.handle_key_event(KeyCode::Char('b'), KeyModifiers::ALT | KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebarNav");

    // 2.10 Numeric Palette Shortcuts (alt+shift+6)
    app.handle_key_event(KeyCode::Char('6'), KeyModifiers::ALT | KeyModifiers::SHIFT);

    // =========================================================================
    // SECTION 3: DIRECTIONAL KEYBOARD NAVIGATION IN NAV SIDEBAR
    // =========================================================================

    app.sidebar_host.activate_view("command_palette");
    app.focused = "sidebar".to_string();

    let initial_idx = app
        .sidebar_host
        .get_plugin("command_palette")
        .unwrap()
        .selected_index()
        .unwrap();

    // j in NAV
    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx + 1
    );

    // k in NAV
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx
    );

    // Left arrow in NAV moves to ICONS
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // Right arrow in ICONS moves back to NAV
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Right arrow in NAV moves to Primary Pane (EDITOR)
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // In Explorer: Left moves to ICONS, Right moves to EDITOR
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();

    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Left arrow in EDITOR on start of line (cursor_x == 0) moves back to NAV
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        session.cursor_x = 0;
    }
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Left arrow in EDITOR when cursor_x > 0 stays in EDITOR
    app.focused = PRIMARY_PANE_ID.to_string();
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        session.cursor_x = 5;
    }
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Right arrow on EDITOR moves to TERMINAL when not editing a file
    app.set_editing_file(false);
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Left arrow on TERMINAL moves back to EDITOR when not editing a file
    app.set_terminal_editing_file(false);
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Right arrow on EDITOR stays in EDITOR when editing a file
    app.set_editing_file(true);
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Left arrow on TERMINAL stays in TERMINAL when editing a file
    app.focused = SECONDARY_PANE_ID.to_string();
    app.set_terminal_editing_file(true);
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // F2 triggers rename popup
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
}
