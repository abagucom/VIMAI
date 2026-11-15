use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::layout::LayoutPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

/// Helper: make test terminal and render full app into a string.
fn render_app_to_string(app: &mut VimaiApp, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn test_nav_layout_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("layout");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-LAYOUT
    assert!(rendered.contains("NAV-LAYOUT"), "Must render NAV-LAYOUT header");

    // 2. Verify action labels and shortcuts appear in rendered output (wrapped to sidebar width)
    assert!(rendered.contains("Split Pane"), "Must render Split Pane");
    assert!(rendered.contains("Vertically"), "Must render Vertically");
    assert!(rendered.contains("Horizontally"), "Must render Horizontally");
    assert!(rendered.contains("Close Pane"), "Must render Close Pane");
    assert!(rendered.contains("New Tab"), "Must render New Tab");
    assert!(rendered.contains("Reset Layout"), "Must render Reset Layout");

    assert!(rendered.contains("[Alt+v]"), "Must render [Alt+v] shortcut");
    assert!(rendered.contains("[Alt+t]"), "Must render [Alt+t] shortcut");
    assert!(rendered.contains("[Alt+r]"), "Must render [Alt+r] shortcut");

    // Wide line rendering check directly on plugin
    let wide_lines = app.sidebar_host.get_plugin("layout").unwrap().render_lines(80).join("\n");
    assert!(wide_lines.contains("Split Pane Vertically"), "Wide render has contiguous title");
    assert!(wide_lines.contains("Split Pane Horizontally"), "Wide render has contiguous title");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("layout").unwrap();
    assert_eq!(plugin.id(), "layout");
    assert_eq!(plugin.label(), "layout");
    assert_eq!(plugin.icon(), "🪟");
}

#[test]
fn test_nav_layout_ui_arrow_keys_and_enter_navigation() {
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

    // ── 3. Enter Key executes selected command ────────────────────────────────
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

    // ── 4. Verify visual indicator > on selected row ──────────────────────────
    plugin.selected = 3;
    let lines = plugin.render_lines(80);
    assert!(lines[3].starts_with("> 4. New Tab"));
}

#[test]
fn test_nav_layout_ui_number_shortcuts_and_cursor_clicks() {
    let cfg = Config::default();
    let mut plugin = LayoutPlugin::new();

    // ── 1. Number Keys 1..9 Trigger Commands Directly ─────────────────────────
    assert_eq!(plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::SplitVertical]);
    assert_eq!(plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::SplitHorizontal]);
    assert_eq!(plugin.handle_key(KeyCode::Char('3'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ClosePane]);
    assert_eq!(plugin.handle_key(KeyCode::Char('4'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::NewTab]);
    assert_eq!(plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ResizeWidthIncrease]);
    assert_eq!(plugin.handle_key(KeyCode::Char('6'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ResizeWidthDecrease]);
    assert_eq!(plugin.handle_key(KeyCode::Char('7'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ResizeHeightIncrease]);
    assert_eq!(plugin.handle_key(KeyCode::Char('8'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ResizeHeightDecrease]);
    assert_eq!(plugin.handle_key(KeyCode::Char('9'), KeyModifiers::empty(), &cfg), vec![SidebarCommand::ResetLayout]);

    // ── 2. Cursor Click on Each Row ───────────────────────────────────────────
    let _ = plugin.render_lines(80); // populates row_to_action
    assert_eq!(plugin.handle_click(0, &cfg), vec![SidebarCommand::SplitVertical]);
    assert_eq!(plugin.handle_click(1, &cfg), vec![SidebarCommand::SplitHorizontal]);
    assert_eq!(plugin.handle_click(2, &cfg), vec![SidebarCommand::ClosePane]);
    assert_eq!(plugin.handle_click(3, &cfg), vec![SidebarCommand::NewTab]);
    assert_eq!(plugin.handle_click(4, &cfg), vec![SidebarCommand::ResizeWidthIncrease]);
    assert_eq!(plugin.handle_click(5, &cfg), vec![SidebarCommand::ResizeWidthDecrease]);
    assert_eq!(plugin.handle_click(6, &cfg), vec![SidebarCommand::ResizeHeightIncrease]);
    assert_eq!(plugin.handle_click(7, &cfg), vec![SidebarCommand::ResizeHeightDecrease]);
    assert_eq!(plugin.handle_click(8, &cfg), vec![SidebarCommand::ResetLayout]);

    // ── 3. Narrow Viewport Word-Wrapping ──────────────────────────────────────
    let wrapped_lines = plugin.render_lines(30);
    assert!(wrapped_lines.len() >= 9, "Narrow width wraps long shortcut lines across rows");
    let wrapped_styled = plugin.render_styled_lines(30);
    assert_eq!(wrapped_lines.len(), wrapped_styled.len());
}
