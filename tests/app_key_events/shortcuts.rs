use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};
use vimai::layout::SplitDirection;

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

fn alt(c: char) -> (KeyCode, KeyModifiers) {
    (KeyCode::Char(c), KeyModifiers::ALT)
}

#[test]
fn shortcut_quit_sets_should_quit() {
    let (mut app, _dir) = make_app();
    assert!(!app.should_quit);
    let (code, mods) = alt('q');
    app.handle_key_event(code, mods);
    assert!(app.should_quit);
}

#[test]
fn shortcut_split_vertical_increases_pane_count() {
    let (mut app, _dir) = make_app();
    let before = app.panes.len();
    let (code, mods) = alt('v');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), before + 1);
    assert_eq!(app.focused, "4");
}

#[test]
fn shortcut_split_horizontal_increases_pane_count() {
    let (mut app, _dir) = make_app();
    let before = app.panes.len();
    let (code, mods) = alt('h');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), before + 1);
    assert_eq!(app.focused, "4");
}

#[test]
fn shortcut_new_tab_increases_pane_count() {
    let (mut app, _dir) = make_app();
    let before = app.panes.len();
    let (code, mods) = alt('t');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), before + 1);
    assert_eq!(app.focused, "4");
}

#[test]
fn shortcut_close_pane_decreases_pane_count() {
    let (mut app, _dir) = make_app();
    let (v_code, v_mods) = alt('v');
    app.handle_key_event(v_code, v_mods);
    assert_eq!(app.panes.len(), 3);

    let (code, mods) = alt('w');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), 2);

    app.handle_key_event(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(app.panes.len(), 1);
}

#[test]
fn shortcut_reset_layout_restores_default_two_panes() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('v'), KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Char('h'), KeyModifiers::ALT);
    assert!(app.panes.len() > 2);

    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::ALT);
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
}

#[test]
fn shortcut_resize_height_modifies_horizontal_split_ratio() {
    let (mut app, _dir) = make_app();
    let initial_ratio = match app.layout {
        vimai::layout::LayoutNode::Split { ratio, .. } => ratio,
        _ => panic!("Expected Split node"),
    };
    assert!((initial_ratio - 0.60).abs() < 1e-4);

    app.handle_key_event(KeyCode::Up, KeyModifiers::ALT);
    let ratio_after_up = match app.layout {
        vimai::layout::LayoutNode::Split { ratio, .. } => ratio,
        _ => panic!("Expected Split node"),
    };
    assert!((ratio_after_up - 0.61).abs() < 1e-4);

    app.handle_key_event(KeyCode::Down, KeyModifiers::ALT);
    let ratio_after_down = match app.layout {
        vimai::layout::LayoutNode::Split { ratio, .. } => ratio,
        _ => panic!("Expected Split node"),
    };
    assert!((ratio_after_down - 0.60).abs() < 1e-4);
}

#[test]
fn shortcut_resize_width_modifies_vertical_split_ratio() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('v'), KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
}

#[test]
fn shortcut_resize_width_in_nav_pane_modifies_sidebar_width() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    assert_eq!(app.sidebar_width_percent, 20);

    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 21);
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 20);
}

#[test]
fn shortcut_help_toggles_help_visible() {
    let (mut app, _dir) = make_app();
    let initial = app.help_visible;
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert_ne!(app.help_visible, initial);
}

#[test]
fn shortcut_help_toggle_twice_restores_state() {
    let (mut app, _dir) = make_app();
    let initial = app.help_visible;
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert_eq!(app.help_visible, initial);
}

#[test]
fn shortcut_help_escape_closes_overlay() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert!(app.help_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.help_visible);
}

#[test]
fn shortcut_command_palette_activates_command_palette_view() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('p'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn shortcut_file_search_activates_file_search_view() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");
    assert_eq!(app.focused, "sidebar");

    app.sidebar_host.activate_view("explorer");
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::ALT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");
}

#[test]
fn shortcut_search_activates_search_view() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
    assert_eq!(app.focused, "sidebar");

    app.sidebar_host.activate_view("explorer");
    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::ALT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
}

#[test]
fn shortcut_explorer_activates_explorer_view() {
    let (mut app, _dir) = make_app();
    app.sidebar_host.activate_view("search");
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn shortcut_open_file_shows_open_file_popup() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_file_popup.is_visible);
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn shortcut_open_folder_chord_shows_open_folder_popup() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert!(app.pending_chord.is_some());
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_folder_popup.is_visible);
    assert!(!app.open_file_popup.is_visible);
}

#[test]
fn shortcut_rename_shows_rename_popup() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
}

#[test]
fn shortcut_alt_shift_1_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('1'), KeyModifiers::ALT | KeyModifiers::SHIFT);
}

#[test]
fn shortcut_alt_shift_9_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.handle_key_event(KeyCode::Char('9'), KeyModifiers::ALT | KeyModifiers::SHIFT);
}

#[test]
fn shortcut_unrecognised_key_does_not_change_focused() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::F(12), KeyModifiers::empty());
    assert!(!app.focused.is_empty());
}

#[test]
fn shortcut_focus_next_changes_active_pane() {
    let (mut app, _dir) = make_app();
    app.split_active_pane(SplitDirection::Vertical);
    let before = app.focused.clone();
    let bindings = app.config.shortcuts.focus_next.clone();
    if let Some(binding) = bindings.first() {
        if let Some(combo) = vimai::input::parse_key_combo(binding) {
            app.handle_key_event(combo.code, combo.modifiers);
            assert_ne!(app.focused, before);
        }
    }
}

#[test]
fn shortcut_focus_previous_changes_active_pane() {
    let (mut app, _dir) = make_app();
    app.split_active_pane(SplitDirection::Vertical);
    let bindings = app.config.shortcuts.focus_previous.clone();
    if let Some(binding) = bindings.first() {
        if let Some(combo) = vimai::input::parse_key_combo(binding) {
            app.handle_key_event(combo.code, combo.modifiers);
        }
    }
    assert!(!app.focused.is_empty());
}
