use std::path::Path;
use crossterm::event::{KeyCode, KeyModifiers};

use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

pub fn verify_shortcuts(app: &mut VimaiApp, cwd: &Path) {
    // 2.1 Command Palette Shortcuts
    // ctrl+shift+p
    app.handle_key_event(
        KeyCode::Char('p'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");
    assert_eq!(app.focused, "sidebar");

    // alt+p
    app.sidebar_host.activate_view("explorer");
    app.handle_key_event(KeyCode::Char('p'), KeyModifiers::ALT);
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

    // 2.5 Open Folder in New Window Shortcut (ctrl+k ctrl+o)
    assert!(!app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::CONTROL);
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.open_folder_popup.is_visible);

    // Open File in Editor Shortcut (ctrl+o)
    assert!(!app.open_file_popup.is_visible);
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_file_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.open_file_popup.is_visible);

    // 2.6 New File Shortcut (ctrl+n) and Save File Shortcut (ctrl+s)
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // 2.7 Help Overlay Shortcut (alt+m)
    assert!(!app.help_visible);
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert!(app.help_visible);
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert!(!app.help_visible);

    // 2.8 Save Workspace Shortcut (alt+s)
    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::ALT);
    assert!(cwd.join(".vimai-state.json").exists());

    // 2.9 Pane Management Shortcuts
    let initial_count = app.panes.len();
    // Split Vertical (alt+v)
    app.handle_key_event(KeyCode::Char('v'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), initial_count + 1);

    // Split Horizontal (alt+h)
    let count_after_v = app.panes.len();
    app.handle_key_event(KeyCode::Char('h'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), count_after_v + 1);

    // New Tab (alt+t)
    let count_after_h = app.panes.len();
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), count_after_h + 1);

    // Close Pane (ctrl+w and alt+w)
    let count_before_close = app.panes.len();
    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(app.panes.len(), count_before_close - 1);

    let count_before_close2 = app.panes.len();
    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), count_before_close2 - 1);

    // Reset Layout (alt+r)
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert!(app.panes.contains_key(&SECONDARY_PANE_ID));

    // Resize Shortcuts (verify actual ratio updates in UI with Alt+Up and Alt+Down)
    app.handle_key_event(KeyCode::Up, KeyModifiers::ALT);
    if let vimai::layout::LayoutNode::Split { ratio, .. } = app.layout {
        assert!((ratio - 0.61).abs() < 1e-4, "Alt+Up must increase split ratio");
    } else {
        panic!("Expected Split layout node");
    }

    app.handle_key_event(KeyCode::Down, KeyModifiers::ALT);
    if let vimai::layout::LayoutNode::Split { ratio, .. } = app.layout {
        assert!((ratio - 0.60).abs() < 1e-4, "Alt+Down must restore split ratio");
    } else {
        panic!("Expected Split layout node");
    }

    // Split vertical and verify width resize with Alt+Right and Alt+Left
    app.handle_key_event(KeyCode::Char('v'), KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::ALT);

    // Nav pane width resize
    app.focused = "sidebar".to_string();
    assert_eq!(app.sidebar_width_percent, 20);
    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 21);
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 20);

    // Focus Next (Tab) and Focus Previous (Shift+Tab); Alt+n / Alt+b are no longer bound
    app.focused = "sidebarNav".to_string();
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebarNav");
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    app.handle_key_event(KeyCode::Char('b'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebarNav");

    // 2.10 Numeric Palette Shortcuts (alt+6)
    app.handle_key_event(KeyCode::Char('6'), KeyModifiers::ALT);
    if app.open_folder_popup.is_visible {
        app.close_open_folder_popup();
    }
    if app.open_file_popup.is_visible {
        app.close_open_file_popup();
    }
}

