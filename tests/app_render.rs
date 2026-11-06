/// Integration tests for src/app/render.rs
/// Covers: VimaiApp::poll_sessions, VimaiApp::render.
use tempfile::tempdir;
use vimai::app::VimaiApp;

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

// ═════════════════════════════════════════════════════════════════════════════
// VimaiApp::poll_sessions  (src/app/render.rs)
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn poll_sessions_does_not_panic_when_channel_is_empty() {
    let (mut app, _dir) = make_app();
    // No output has been sent; poll should drain nothing and not panic.
    app.poll_sessions();
}

#[test]
fn poll_sessions_processes_output_for_known_pane() {
    use vimai::session::PaneOutput;
    let (mut app, _dir) = make_app();

    // Grab a known pane id from the open panes.
    let pane_id = *app.panes.keys().next().expect("app should have at least one pane");

    // Drain any initial shell startup output
    while app.session_manager.output_rx.try_recv().is_ok() {}

    // Send some raw bytes via the session manager's sender.
    app.session_manager
        .output_tx
        .send(PaneOutput {
            pane_id,
            bytes: b"hello\n".to_vec(),
        })
        .expect("send should succeed");

    // poll_sessions should receive the bytes and call session.process_output.
    let processed = app.poll_sessions();
    assert!(processed);
}

#[test]
fn poll_sessions_ignores_output_for_unknown_pane() {
    use vimai::session::PaneOutput;
    let (mut app, _dir) = make_app();

    // Send for a pane_id that doesn't exist – should not panic.
    app.session_manager
        .output_tx
        .send(PaneOutput {
            pane_id: 9999,
            bytes: b"ghost\n".to_vec(),
        })
        .unwrap();

    app.poll_sessions(); // must not panic
}

#[test]
fn poll_sessions_drains_multiple_messages() {
    use vimai::session::PaneOutput;
    let (mut app, _dir) = make_app();

    let pane_id = *app.panes.keys().next().unwrap();

    // Drain any initial shell startup output
    while app.session_manager.output_rx.try_recv().is_ok() {}

    for i in 0..5u8 {
        app.session_manager
            .output_tx
            .send(PaneOutput {
                pane_id,
                bytes: vec![b'a' + i],
            })
            .unwrap();
    }

    let had_output = app.poll_sessions();
    assert!(had_output);
}

#[test]
fn poll_sessions_called_multiple_times_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.poll_sessions();
    app.poll_sessions();
    app.poll_sessions();
}

// ═════════════════════════════════════════════════════════════════════════════
// VimaiApp::render  (src/app/render.rs)
// ═════════════════════════════════════════════════════════════════════════════

/// A minimal in-memory ratatui backend for exercising `render` without a real
/// terminal.
use ratatui::{backend::TestBackend, Terminal};

fn make_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(width, height)).expect("TestBackend should succeed")
}

#[test]
fn render_does_not_panic_with_default_app() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_does_not_panic_with_small_terminal() {
    let (mut app, _dir) = make_app();
    // Very small terminal (edge case for layout math).
    let mut terminal = make_terminal(30, 10);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_with_help_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.help_visible = true;
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_with_open_folder_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_open_folder_popup();
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_with_open_file_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_open_file_popup();
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_with_rename_popup_visible_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.show_rename_popup(None, None);
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_after_split_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.split_active_pane(vimai::layout::SplitDirection::Vertical);
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
}

#[test]
fn render_called_multiple_times_does_not_panic() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(120, 40);
    for _ in 0..3 {
        terminal
            .draw(|f| {
                app.render(f);
            })
            .expect("draw should succeed");
    }
}

#[test]
fn render_with_sidebar_nav_focused_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let mut terminal = make_terminal(120, 40);
    terminal
        .draw(|f| {
            app.render(f);
        })
        .expect("draw should succeed");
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

    assert!(rendered_text.contains("1: TERMINAL"), "Buffer should contain tab 1");
    assert!(rendered_text.contains("2: PANE 4"), "Buffer should contain tab 2");
    assert!(rendered_text.contains("[+]"), "Buffer should contain plus button");
}

#[test]
fn render_horizontal_icons_above_nav_explorer() {
    let (mut app, _dir) = make_app();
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

    assert!(
        rendered_text.contains("NAVIGATION") || rendered_text.contains("ICONS"),
        "Buffer should contain NAVIGATION panel title"
    );
    assert!(rendered_text.contains("NAV-EXPLORER"), "Buffer should contain NAV-EXPLORER");
    assert!(rendered_text.contains("📁"), "Buffer should contain folder icon");
    assert!(rendered_text.contains("🔍"), "Buffer should contain search icon");
}

#[test]
fn test_ui_arrow_keys_navigate_icons_and_do_not_change_pane() {
    let (mut app, _dir) = make_app();
    let mut terminal = make_terminal(100, 30);

    // Initial state: app is focused on sidebar ("sidebar")
    assert_eq!(app.focused, "sidebar");

    // Pressing arrow keys in sidebar does NOT change pane
    app.handle_key_event(crossterm::event::KeyCode::Left, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(crossterm::event::KeyCode::Right, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(crossterm::event::KeyCode::Up, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(crossterm::event::KeyCode::Down, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Cycle focus with Tab to primary pane, then secondary pane, then sidebarNav
    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());

    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::SECONDARY_PANE_ID.to_string());

    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // Now in sidebarNav (icons toolbar)!
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    assert_eq!(initial_view, "explorer");

    // Press Right arrow: navigates to next icon (search), pane does NOT change!
    app.handle_key_event(crossterm::event::KeyCode::Right, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    // Press Right arrow again: navigates to next icon (file_search), pane does NOT change!
    app.handle_key_event(crossterm::event::KeyCode::Right, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");

    // Press Left arrow: navigates to previous icon (search), pane does NOT change!
    app.handle_key_event(crossterm::event::KeyCode::Left, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    // Press Down arrow: navigates to next icon (file_search), pane does NOT change!
    app.handle_key_event(crossterm::event::KeyCode::Down, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");

    // Press Up arrow: navigates to previous icon (search), pane does NOT change!
    app.handle_key_event(crossterm::event::KeyCode::Up, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    // Press Tab: moves focus to sidebar (active view panel)
    app.handle_key_event(crossterm::event::KeyCode::Tab, crossterm::event::KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Render to inspect output
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut rendered = String::new();
    for y in 0..12 {
        for x in 0..buffer.area.width {
            rendered.push_str(buffer[(x, y)].symbol());
        }
        rendered.push('\n');
    }
    println!("RENDERED UI OUTPUT:\n{}", rendered);
}

#[test]
fn test_add_feature_consecutive_requests_input_box_visible_at_bottom_and_realtime_typing() {
    let (mut app, _dir) = make_app();
    app.sidebar_width_percent = 35;
    let mut terminal = make_terminal(120, 45);
    app.sidebar_host.activate_view("aicoder");
    app.handle_key_event(crossterm::event::KeyCode::Char('5'), crossterm::event::KeyModifiers::empty());
    for ch in "hi".chars() {
        app.handle_key_event(crossterm::event::KeyCode::Char(ch), crossterm::event::KeyModifiers::empty());
    }
    app.handle_key_event(crossterm::event::KeyCode::Enter, crossterm::event::KeyModifiers::empty());
    for ch in "hello".chars() {
        app.handle_key_event(crossterm::event::KeyCode::Char(ch), crossterm::event::KeyModifiers::empty());
    }
    app.handle_key_event(crossterm::event::KeyCode::Enter, crossterm::event::KeyModifiers::empty());

    // Type 3rd request without hitting Enter yet:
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
    // Verify that the user's typed input is visible in the UI at the bottom of the sidebar!
    assert!(rendered.contains("> build user auth_"), "Rendered UI must show current typed request in real time. Rendered:\n{}", rendered);

    // Hit Enter to submit 3rd request:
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
    // After submit, input field is cleared and waiting with cursor ready for next input at bottom!
    assert!(rendered2.contains("> _"), "Rendered UI must have input place ready for subsequent requests. Rendered:\n{}", rendered2);
}

