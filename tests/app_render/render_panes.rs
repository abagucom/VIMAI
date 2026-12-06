use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;
use vimai::app::VimaiApp;

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

fn make_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(width, height)).expect("TestBackend should succeed")
}

#[test]
fn render_does_not_panic_with_default_app() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_does_not_panic_with_small_terminal() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(30, 10);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_with_help_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.help_visible = true;
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_with_open_folder_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_open_folder_popup();
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_with_open_file_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_open_file_popup();
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_with_rename_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_rename_popup(None, None);
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_after_split_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.split_active_pane(vimai::layout::SplitDirection::Vertical);
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_called_multiple_times_does_not_panic() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(120, 40);
    for _ in 0..3 {
        terminal.draw(|f| app.render(f)).expect("draw should succeed");
    }
}

#[test]
fn render_with_sidebar_nav_focused_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).expect("draw should succeed");
}

#[test]
fn render_focused_pane_sets_cursor_position() {
    let (mut app, _dir) = make_app();
    app.focused = vimai::app::PRIMARY_PANE_ID.to_string();
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).unwrap();
    let pos = terminal.get_cursor_position().unwrap();
    assert!(pos.x > 0 && pos.y > 0);
}

#[test]
fn editor_insert_mode_and_cursor_style_detection() {
    let (mut app, _dir) = make_app();
    app.focused = vimai::app::PRIMARY_PANE_ID.to_string();

    if let Some(session) = app.panes.get_mut(&vimai::app::PRIMARY_PANE_ID) {
        let rows = session.terminal.screen().size().0;
        let msg = format!("\x1b[{};1H-- INSERT --\x1b[5;10H", rows);
        session.process_output(msg.as_bytes());
        assert!(VimaiApp::is_editor_insert_mode(session));
        assert!(!VimaiApp::is_editor_normal_mode(session));
    }

    assert_eq!(
        app.desired_cursor_style(),
        Some(crossterm::cursor::SetCursorStyle::BlinkingBar)
    );
}

#[test]
fn render_browser_tabs_displays_all_open_tabs_and_plus_button() {
    let (mut app, _dir) = make_app();
    app.focused = vimai::app::SECONDARY_PANE_ID.to_string();
    app.add_new_tab();

    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).unwrap();

    let buffer = terminal.backend().buffer();
    let mut rendered_text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            rendered_text.push_str(buffer[(x, y)].symbol());
        }
        rendered_text.push('\n');
    }

    assert!(rendered_text.contains("1: TERMINAL"));
    assert!(rendered_text.contains("2: PANE 4"));
    assert!(rendered_text.contains("[+]"));
}

#[test]
fn render_horizontal_icons_above_nav_explorer() {
    let (mut app, _dir) = make_app();
    app.sidebar_host.activate_view("explorer");
    let mut terminal = make_terminal(120, 40);
    terminal.draw(|f| app.render(f)).unwrap();

    let buffer = terminal.backend().buffer();
    let mut rendered_text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            rendered_text.push_str(buffer[(x, y)].symbol());
        }
        rendered_text.push('\n');
    }

    assert!(rendered_text.contains("NAVIGATION") || rendered_text.contains("ICONS"));
    assert!(rendered_text.contains("NAV-EXPLORER"));
    assert!(rendered_text.contains("▣"));
    assert!(rendered_text.contains("⌕"));
}

#[test]
fn test_ui_arrow_keys_navigate_icons_and_do_not_change_pane() {
    let (mut app, _dir) = make_app();
    app.sidebar_host.activate_view("explorer");
    let mut terminal = make_terminal(100, 30);

    assert_eq!(app.focused, "sidebar");

    for k in [
        crossterm::event::KeyCode::Left,
        crossterm::event::KeyCode::Right,
        crossterm::event::KeyCode::Up,
        crossterm::event::KeyCode::Down,
    ] {
        app.handle_key_event(k, crossterm::event::KeyModifiers::empty());
        assert_eq!(app.focused, "sidebar");
    }

    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::SECONDARY_PANE_ID.to_string());
    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");

    app.handle_key_event(crossterm::event::KeyCode::Right, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    app.handle_key_event(crossterm::event::KeyCode::Right, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");

    app.handle_key_event(crossterm::event::KeyCode::Left, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    app.handle_key_event(crossterm::event::KeyCode::Down, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    terminal.draw(|f| app.render(f)).unwrap();
}

#[test]
fn test_add_flow_card_creation_and_realtime_typing() {
    let (mut app, _dir) = make_app();
    app.sidebar_width_percent = 35;
    let mut terminal = make_terminal(120, 45);
    app.sidebar_host.activate_view("aicoder");
    app.handle_key_event(crossterm::event::KeyCode::Char('1'), crossterm::event::KeyModifiers::empty());
    app.handle_key_event(crossterm::event::KeyCode::Char('n'), crossterm::event::KeyModifiers::empty());
    app.handle_key_event(crossterm::event::KeyCode::Char('e'), crossterm::event::KeyModifiers::empty());

    for ch in "build user auth".chars() {
        app.handle_key_event(crossterm::event::KeyCode::Char(ch), crossterm::event::KeyModifiers::empty());
    }

    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut rendered = String::new();
    for y in 0..45 {
        for x in 0..42 {
            rendered.push_str(buffer[(x, y)].symbol());
        }
        rendered.push('\n');
    }
    assert!(rendered.contains("build user auth"));

    app.handle_key_event(crossterm::event::KeyCode::Enter, crossterm::event::KeyModifiers::empty());
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer2 = terminal.backend().buffer();
    let mut rendered2 = String::new();
    for y in 0..45 {
        for x in 0..42 {
            rendered2.push_str(buffer2[(x, y)].symbol());
        }
        rendered2.push('\n');
    }
    assert!(rendered2.contains("build user auth") || rendered2.contains("Cards (1)"));
}
