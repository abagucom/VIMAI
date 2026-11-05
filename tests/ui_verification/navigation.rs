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

    // Verify j does not navigate
    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx
    );

    // Down arrow in NAV
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx + 1
    );

    // Verify k does not navigate
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx + 1
    );

    // Up arrow in NAV
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(
        app.sidebar_host
            .get_plugin("command_palette")
            .unwrap()
            .selected_index()
            .unwrap(),
        initial_idx
    );

    // Arrow keys in NAV stay in NAV (arrow keys never change panes)
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Move to ICONS via focus_target
    app.focus_target("sidebarNav");
    assert_eq!(app.focused, "sidebarNav");

    // Right arrow in ICONS navigates icons without changing pane
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // Tab in ICONS moves to NAV
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Tab in NAV moves to Primary Pane (EDITOR)
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // In Explorer: Left and Right stay in NAV (arrow keys never change panes)
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();

    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Arrow keys in EDITOR stay in EDITOR (they do not navigate between panes)
    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Arrow keys in TERMINAL stay in TERMINAL (they do not navigate between panes)
    app.focused = SECONDARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Tab cycles between panes
    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Shift+Tab cycles backwards
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // F2 triggers rename popup
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
}

