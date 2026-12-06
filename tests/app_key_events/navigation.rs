use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

#[test]
fn navigation_sidebar_nav_right_advances_active_plugin_without_changing_pane() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_left_cycles_active_plugin_backward() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_tab_moves_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn navigation_sidebar_nav_enter_does_not_move_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
}

#[test]
fn navigation_sidebar_nav_down_moves_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_j_does_not_advance_active_plugin() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::empty());
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_up_stays_in_sidebar_nav() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_k_does_not_cycle_active_plugin_backward() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_left_then_right_returns_to_original_plugin() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_ne!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_arrow_keys_do_not_navigate_panes() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn navigation_sidebar_tab_moves_to_primary_pane() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn navigation_editor_arrow_keys_do_not_navigate_panes() {
    let (mut app, _dir) = make_app();
    app.focused = PRIMARY_PANE_ID.to_string();
    app.set_editing_file(true);

    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let rows = session.terminal.screen().size().0;
        let msg = format!(
            "\x1b[{};1H:setlocal swapfile                                        71,1 Bot\x1b[{};1H",
            rows,
            rows - 1
        );
        session.process_output(msg.as_bytes());
    }

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn navigation_tab_cycles_panes() {
    let (mut app, _dir) = make_app();
    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_ne!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn explorer_file_navigation_previews_without_focusing_editor() {
    let dir = tempdir().unwrap();
    let file1 = dir.path().join("a_first.txt");
    let file2 = dir.path().join("b_second.txt");
    std::fs::write(&file1, "First file content").unwrap();
    std::fs::write(&file2, "Second file content").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file1.as_path()));

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file2.as_path()));

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file1.as_path()));

    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}
