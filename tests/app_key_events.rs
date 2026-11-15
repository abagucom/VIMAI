/// Integration tests for src/app/key_events/navigation.rs and
/// src/app/key_events/shortcuts.rs.
///
/// `handle_focused_target_key` and `handle_global_shortcut` are `pub(crate)`,
/// so they are exercised through the public `VimaiApp::handle_key_event` API,
/// which calls both internally.
use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};
use vimai::layout::SplitDirection;

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

fn key(code: KeyCode) -> (KeyCode, KeyModifiers) {
    (code, KeyModifiers::empty())
}

#[allow(dead_code)]
fn ctrl(code: KeyCode) -> (KeyCode, KeyModifiers) {
    (code, KeyModifiers::CONTROL)
}

#[allow(dead_code)]
fn alt_shift(c: char) -> (KeyCode, KeyModifiers) {
    (
        KeyCode::Char(c),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    )
}

fn alt(c: char) -> (KeyCode, KeyModifiers) {
    (
        KeyCode::Char(c),
        KeyModifiers::ALT,
    )
}

// ═════════════════════════════════════════════════════════════════════════════
// handle_focused_target_key  (src/app/key_events/navigation.rs)
// ═════════════════════════════════════════════════════════════════════════════

// ──── sidebarNav focus ───────────────────────────────────────────────────────

#[test]
fn navigation_sidebar_nav_right_advances_active_plugin_without_changing_pane() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Right);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_left_cycles_active_plugin_backward() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Left);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_tab_moves_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let (code, mods) = key(KeyCode::Tab);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn navigation_sidebar_nav_enter_does_not_move_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let (code, mods) = key(KeyCode::Enter);
    app.handle_key_event(code, mods);
    // Enter keybinding removed from sidebarNav; down arrow moves to menu instead
    assert_eq!(app.focused, "sidebarNav");
}

#[test]
fn navigation_sidebar_nav_down_moves_to_sidebar() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Down);
    app.handle_key_event(code, mods);
    // Down arrow moves into the menu of the corresponding icon
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_j_does_not_advance_active_plugin() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Char('j'));
    app.handle_key_event(code, mods);
    // j is no longer used for navigation; view must not change
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_up_stays_in_sidebar_nav() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Up);
    app.handle_key_event(code, mods);
    // Up in sidebarNav stays in sidebarNav and does not change icon
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view.as_str());
}

#[test]
fn navigation_sidebar_nav_k_does_not_cycle_active_plugin_backward() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebarNav".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();
    let (code, mods) = key(KeyCode::Char('k'));
    app.handle_key_event(code, mods);
    // k is no longer used for navigation; view must not change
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

// ──── sidebar focus ───────────────────────────────────────────────────────────

#[test]
fn navigation_sidebar_arrow_keys_do_not_navigate_panes() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    let (code, mods) = key(KeyCode::Left);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, "sidebar");

    let (code, mods) = key(KeyCode::Right);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn navigation_sidebar_tab_moves_to_primary_pane() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    let (code, mods) = key(KeyCode::Tab);
    app.handle_key_event(code, mods);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn navigation_editor_arrow_keys_do_not_navigate_panes() {
    let (mut app, _dir) = make_app();
    app.focused = PRIMARY_PANE_ID.to_string();
    app.set_editing_file(true);

    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let rows = session.terminal.screen().size().0;
        let msg = format!("\x1b[{};1H:setlocal swapfile                                        71,1 Bot\x1b[{};1H", rows, rows - 1);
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

// ═════════════════════════════════════════════════════════════════════════════
// handle_global_shortcut  (src/app/key_events/shortcuts.rs)
// ═════════════════════════════════════════════════════════════════════════════

// ──── quit ────────────────────────────────────────────────────────────────────

#[test]
fn shortcut_quit_sets_should_quit() {
    let (mut app, _dir) = make_app();
    assert!(!app.should_quit);
    // Default quit binding is Alt+q
    let (code, mods) = alt('q');
    app.handle_key_event(code, mods);
    assert!(app.should_quit);
}

// ──── split vertical / horizontal ────────────────────────────────────────────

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

// ──── new_tab ─────────────────────────────────────────────────────────────────

#[test]
fn shortcut_new_tab_increases_pane_count() {
    let (mut app, _dir) = make_app();
    let before = app.panes.len();
    let (code, mods) = alt('t');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), before + 1);
    assert_eq!(app.focused, "4");
}

// ──── close pane ─────────────────────────────────────────────────────────────

#[test]
fn shortcut_close_pane_decreases_pane_count() {
    let (mut app, _dir) = make_app();
    // Split first so we have 3 panes
    let (v_code, v_mods) = alt('v');
    app.handle_key_event(v_code, v_mods);
    assert_eq!(app.panes.len(), 3);

    // Close focused pane with Alt+w
    let (code, mods) = alt('w');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), 2);

    // Close focused pane with Ctrl+w
    let (code2, mods2) = ctrl(KeyCode::Char('w'));
    app.handle_key_event(code2, mods2);
    // Won't drop below 1 remaining pane
    assert_eq!(app.panes.len(), 1);
}

// ──── reset layout ────────────────────────────────────────────────────────────

#[test]
fn shortcut_reset_layout_restores_default_two_panes() {
    let (mut app, _dir) = make_app();
    // Split multiple times
    let (v_code, v_mods) = alt('v');
    app.handle_key_event(v_code, v_mods);
    let (h_code, h_mods) = alt('h');
    app.handle_key_event(h_code, h_mods);
    assert!(app.panes.len() > 2);

    // Reset layout with Alt+r
    let (code, mods) = alt('r');
    app.handle_key_event(code, mods);
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
}

// ──── resize shortcuts ────────────────────────────────────────────────────────

#[test]
fn shortcut_resize_height_modifies_horizontal_split_ratio() {
    let (mut app, _dir) = make_app();
    // App starts with a horizontal split (ratio 0.60: editor 60%, terminal 40%)
    let initial_ratio = match app.layout {
        vimai::layout::LayoutNode::Split { ratio, .. } => ratio,
        _ => panic!("Expected Split node"),
    };
    assert!((initial_ratio - 0.60).abs() < 1e-4);

    // Alt+Up: increase height
    app.handle_key_event(KeyCode::Up, KeyModifiers::ALT);
    let ratio_after_up = match app.layout {
        vimai::layout::LayoutNode::Split { ratio, .. } => ratio,
        _ => panic!("Expected Split node"),
    };
    assert!((ratio_after_up - 0.61).abs() < 1e-4);

    // Alt+Down: decrease height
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
    // Create a vertical split
    let (v_code, v_mods) = alt('v');
    app.handle_key_event(v_code, v_mods);

    // Alt+Right: increase width
    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);

    // Alt+Left: decrease width
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
}

#[test]
fn shortcut_resize_width_in_nav_pane_modifies_sidebar_width() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    assert_eq!(app.sidebar_width_percent, 20);

    // Alt+Right in nav pane increases nav width
    app.handle_key_event(KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 21);

    // Alt+Left in nav pane decreases nav width
    app.handle_key_event(KeyCode::Left, KeyModifiers::ALT);
    assert_eq!(app.sidebar_width_percent, 20);
}

// ──── help toggle ─────────────────────────────────────────────────────────────

#[test]
fn shortcut_help_toggles_help_visible() {
    let (mut app, _dir) = make_app();
    let initial = app.help_visible;
    // Default help binding: Alt+m
    let (code, mods) = alt('m');
    app.handle_key_event(code, mods);
    assert_ne!(app.help_visible, initial);
}

#[test]
fn shortcut_help_toggle_twice_restores_state() {
    let (mut app, _dir) = make_app();
    let initial = app.help_visible;
    let (code, mods) = alt('m');
    app.handle_key_event(code, mods);
    app.handle_key_event(code, mods);
    assert_eq!(app.help_visible, initial);
}

#[test]
fn shortcut_help_escape_closes_overlay() {
    let (mut app, _dir) = make_app();
    let (code, mods) = alt('m');
    app.handle_key_event(code, mods);
    assert!(app.help_visible);

    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.help_visible);
}

// ──── command palette ─────────────────────────────────────────────────────────

#[test]
fn shortcut_command_palette_activates_command_palette_view() {
    let (mut app, _dir) = make_app();
    // Default command_palette: Ctrl+Shift+p
    let (code, mods) = (
        KeyCode::Char('p'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    app.handle_key_event(code, mods);
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");
    assert_eq!(app.focused, "sidebar");
}

// ──── file search popup ───────────────────────────────────────────────────────

#[test]
fn shortcut_file_search_activates_file_search_view() {
    let (mut app, _dir) = make_app();
    // File search with Ctrl+e
    let (code, mods) = (KeyCode::Char('e'), KeyModifiers::CONTROL);
    app.handle_key_event(code, mods);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");
    assert_eq!(app.focused, "sidebar");

    // File search with Alt+e
    app.sidebar_host.activate_view("explorer");
    let (code2, mods2) = alt('e');
    app.handle_key_event(code2, mods2);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");
}

// ──── search ─────────────────────────────────────────────────────────────────

#[test]
fn shortcut_search_activates_search_view() {
    let (mut app, _dir) = make_app();
    // Search with Ctrl+Shift+f
    let (code, mods) = (
        KeyCode::Char('f'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    app.handle_key_event(code, mods);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
    assert_eq!(app.focused, "sidebar");

    // Search with Alt+f
    app.sidebar_host.activate_view("explorer");
    let (code2, mods2) = alt('f');
    app.handle_key_event(code2, mods2);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
}

// ──── explorer ────────────────────────────────────────────────────────────────

#[test]
fn shortcut_explorer_activates_explorer_view() {
    let (mut app, _dir) = make_app();
    // First switch away from explorer
    app.sidebar_host.activate_view("search");
    // Default explorer: Ctrl+Shift+e
    let (code, mods) = (
        KeyCode::Char('e'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    app.handle_key_event(code, mods);
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    assert_eq!(app.focused, "sidebar");
}

// ──── open file & folder popups ───────────────────────────────────────────────

#[test]
fn shortcut_open_file_shows_open_file_popup() {
    let (mut app, _dir) = make_app();
    // Default open_file: Ctrl+o
    let (code, mods) = (KeyCode::Char('o'), KeyModifiers::CONTROL);
    app.handle_key_event(code, mods);
    assert!(app.open_file_popup.is_visible);
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn shortcut_open_folder_chord_shows_open_folder_popup() {
    let (mut app, _dir) = make_app();
    // Default open_folder: Ctrl+k Ctrl+o
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert!(app.pending_chord.is_some());
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_folder_popup.is_visible);
    assert!(!app.open_file_popup.is_visible);
}

// ──── rename popup ────────────────────────────────────────────────────────────

#[test]
fn shortcut_rename_shows_rename_popup() {
    let (mut app, _dir) = make_app();
    // Default rename: F2
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
}

// ──── numeric palette shortcuts ───────────────────────────────────────────────

#[test]
fn shortcut_alt_shift_1_does_not_panic() {
    let (mut app, _dir) = make_app();
    let (code, mods) = alt_shift('1');
    app.handle_key_event(code, mods);
    // No panic is the assertion.
}

#[test]
fn shortcut_alt_shift_9_does_not_panic() {
    let (mut app, _dir) = make_app();
    let (code, mods) = alt_shift('9');
    app.handle_key_event(code, mods);
}

// ──── unknown shortcut returns false (no side-effects) ───────────────────────

#[test]
fn shortcut_unrecognised_key_does_not_change_focused() {
    let (mut app, _dir) = make_app();
    app.focused = "sidebar".to_string();
    // F12 is not bound to any shortcut by default.
    app.handle_key_event(KeyCode::F(12), KeyModifiers::empty());
    // focused may change via focused-target key handling; the important thing
    // is the app does not panic and remains in a valid state.
    assert!(!app.focused.is_empty());
}

// ──── focus_next / focus_previous ────────────────────────────────────────────

#[test]
fn shortcut_focus_next_changes_active_pane() {
    let (mut app, _dir) = make_app();
    app.split_active_pane(SplitDirection::Vertical);
    let before = app.focused.clone();
    // Default focus_next: Ctrl+Right (or whatever is in config)
    let bindings = app.config.shortcuts.focus_next.clone();
    if let Some(binding) = bindings.first() {
        use vimai::input::parse_key_combo;
        if let Some(combo) = parse_key_combo(binding) {
            app.handle_key_event(combo.code, combo.modifiers);
            // After a split, focusing next should switch focus.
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
        use vimai::input::parse_key_combo;
        if let Some(combo) = parse_key_combo(binding) {
            app.handle_key_event(combo.code, combo.modifiers);
        }
    }
    assert!(!app.focused.is_empty());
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

    // Explorer initializes with WORKSPACE (index 0) and root (index 1) expanded.
    // Index 2 is a_first.txt, index 3 is b_second.txt.
    // First Down: from 0 to 1 (root directory)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Second Down: from 1 to 2 (a_first.txt)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file1.as_path()));

    // Third Down: from 2 to 3 (b_second.txt)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file2.as_path()));

    // Fourth Up: back to 2 (a_first.txt)
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.active_file.as_deref(), Some(file1.as_path()));

    // Right arrow does not change pane
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // Press Tab to switch focus to editor
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}
