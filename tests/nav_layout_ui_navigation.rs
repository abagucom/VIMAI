use crossterm::event::{KeyCode, KeyModifiers};

use vimai::config::Config;
use vimai::plugins::layout::LayoutPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_layout_ui_arrow_keys_navigation_and_clamping() {
    let cfg = Config::default();
    let mut plugin = LayoutPlugin::new();

    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow Navigation ──────────────────────────────────────────────
    for expected in 1..=8 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected, expected);
    }

    // Down arrow wraps around to 0
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    plugin.selected = 5;
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);

    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 0, "Up arrow clamps at 0");
}

#[test]
fn test_nav_layout_ui_enter_executes_selected_command_and_visual_marker() {
    let cfg = Config::default();
    let mut plugin = LayoutPlugin::new();

    // ── 1. Enter Key executes selected command ────────────────────────────────
    // Selected 0: SplitVertical
    let cmd0 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmd0, vec![SidebarCommand::SplitVertical]);

    // Selected 1: SplitHorizontal
    plugin.selected = 1;
    let cmd1 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmd1, vec![SidebarCommand::SplitHorizontal]);

    // Selected 2: ClosePane
    plugin.selected = 2;
    let cmd2 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmd2, vec![SidebarCommand::ClosePane]);

    // Selected 3: NewTab
    plugin.selected = 3;
    let cmd3 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmd3, vec![SidebarCommand::NewTab]);

    // Selected 8: ResetLayout
    plugin.selected = 8;
    let cmd8 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmd8, vec![SidebarCommand::ResetLayout]);

    // ── 2. Verify visual indicator > on selected row ──────────────────────────
    plugin.selected = 3;
    let lines = plugin.render_lines(80);
    assert!(lines[3].starts_with("> 4. New Tab"));
}
