use crossterm::event::{KeyCode, KeyModifiers};

use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

pub fn verify_navigation(app: &mut VimaiApp) {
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

    // Down arrow on EDITOR moves to TERMINAL when not editing a file
    app.set_editing_file(false);
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Up arrow on TERMINAL moves back to EDITOR when not editing a file
    app.set_terminal_editing_file(false);
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Right arrow on EDITOR stays in EDITOR when editing a file
    app.set_editing_file(true);
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Down arrow on EDITOR stays in EDITOR when editing a file
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Left arrow on TERMINAL stays in TERMINAL when editing a file
    app.focused = SECONDARY_PANE_ID.to_string();
    app.set_terminal_editing_file(true);
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Up arrow on TERMINAL stays in TERMINAL when editing a file
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // F2 triggers rename popup
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
}

