use std::collections::HashMap;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use super::super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

#[test]
fn builtin_plugin_ids_list() {
    assert_eq!(
        VimaiApp::builtin_plugin_ids(),
        vec![
            "explorer",
            "search",
            "file_search",
            "git",
            "layout",
            "command_palette"
        ]
    );
}

#[test]
fn resolve_startup_commands_test() {
    let mut map = HashMap::new();
    map.insert(PRIMARY_PANE_ID, "hx".to_string());
    map.insert(SECONDARY_PANE_ID, "git status".to_string());
    let (p, s) = VimaiApp::resolve_startup_commands("nvim", "htop", &map);
    assert_eq!(p, "hx");
    assert_eq!(s, "git status");
}

#[test]
fn build_focus_targets_test() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    assert_eq!(
        targets,
        vec![
            "sidebarNav".to_string(),
            "sidebar".to_string(),
            PRIMARY_PANE_ID.to_string(),
            SECONDARY_PANE_ID.to_string()
        ]
    );
}

#[test]
fn build_sidebar_panel_label_test() {
    assert_eq!(VimaiApp::build_sidebar_panel_label("nav", true), " * NAV ");
    assert_eq!(
        VimaiApp::build_sidebar_panel_label("explorer", false),
        "   EXPLORER "
    );
    assert_eq!(
        VimaiApp::build_sidebar_panel_label("nav-explorer", true),
        " * NAV-EXPLORER "
    );
    assert_eq!(
        VimaiApp::build_sidebar_panel_label("nav-search", false),
        "   NAV-SEARCH "
    );
    assert_eq!(
        VimaiApp::build_sidebar_panel_label("nav-git", true),
        " * NAV-GIT "
    );
}

#[test]
fn build_nav_sidebar_label_test() {
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("explorer", true),
        " * NAV-EXPLORER "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("search", false),
        "   NAV-SEARCH "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("git", true),
        " * NAV-GIT "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("file_search", false),
        "   NAV-FILE-SEARCH "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("command_palette", true),
        " * NAV-COMMAND-PALETTE "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("", true),
        " * NAV "
    );
}

#[test]
fn compute_body_layout_proportions() {
    let area = Rect::new(0, 0, 100, 40);
    let (icons, nav, panes) = VimaiApp::compute_body_layout(area);
    assert_eq!(icons.width, 5);
    assert_eq!(nav.width, 20);
    assert_eq!(panes.width, 75);
}

#[test]
fn build_pane_label_test() {
    assert_eq!(
        VimaiApp::build_pane_label(PRIMARY_PANE_ID, false),
        "   EDITOR "
    );
    assert_eq!(
        VimaiApp::build_pane_label(PRIMARY_PANE_ID, true),
        " * EDITOR "
    );
    assert_eq!(
        VimaiApp::build_pane_label(SECONDARY_PANE_ID, false),
        "   TERMINAL "
    );
    assert_eq!(
        VimaiApp::build_pane_label(SECONDARY_PANE_ID, true),
        " * TERMINAL "
    );
    assert_eq!(VimaiApp::build_pane_label(5, false), "   PANE 5 ");
    assert_eq!(VimaiApp::build_pane_label(5, true), " * PANE 5 ");
}

#[test]
fn remove_folder_from_workspace_test() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.workspace_roots.len(), 1);

    // Attempting to remove single root should fail gracefully
    app.remove_folder_from_workspace(None);
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace must contain at least one folder")
    );

    // Add second root
    let dir2 = tempfile::tempdir().unwrap();
    let new_roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
    app.workspace_roots = new_roots.clone();
    app.sidebar_host.notify_roots_changed(&new_roots);
    assert_eq!(app.workspace_roots.len(), 2);

    // Remove second root by path
    app.remove_folder_from_workspace(Some(dir2.path()));
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(app.workspace_roots[0], dir.path());
    assert!(app.status_message.as_ref().unwrap().starts_with("Removed '"));
}

#[test]
fn default_focused_pane_is_nav_explorer() {
    let dir = tempfile::tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    let label = VimaiApp::build_nav_sidebar_label(
        app.sidebar_host.get_active_view_id(),
        app.focused == "sidebar",
    );
    assert_eq!(label, " * NAV-EXPLORER ");
}

#[test]
fn ctrl_w_closes_focused_pane() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.panes.len(), 2);
    // Focus pane 4
    app.focused = SECONDARY_PANE_ID.to_string();
    // Send Ctrl+W
    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(app.panes.len(), 1);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn ctrl_n_creates_new_tab_in_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn ctrl_s_initiates_save_in_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn save_file_as_in_editor_targets_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let save_target = dir.path().join("my_new_file.txt");
    app.save_file_as_in_editor(&save_target);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn right_arrow_on_editor_moves_to_terminal_when_not_editing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = PRIMARY_PANE_ID.to_string();
    assert!(!app.is_editing_file());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn right_arrow_on_editor_stays_in_editor_when_editing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = PRIMARY_PANE_ID.to_string();
    app.set_editing_file(true);
    assert!(app.is_editing_file());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn left_arrow_on_terminal_moves_to_editor_when_not_editing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    assert!(!app.is_terminal_editing_file());
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn left_arrow_on_terminal_stays_in_terminal_when_editing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.set_terminal_editing_file(true);
    assert!(app.is_terminal_editing_file());
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn open_file_updates_editing_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
    let file_path = dir.path().join("test.txt");
    app.open_file_in_editor(&file_path, None);
    assert!(app.is_editing_file());
    assert_eq!(app.active_file, Some(file_path));
}

