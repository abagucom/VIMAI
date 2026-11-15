use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::file_search::FileSearchPlugin;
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
fn test_nav_file_search_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("config.toml"), "[vimai]").unwrap();
    fs::write(root.join("server.rs"), "fn serve() {}").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("file_search");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-FILE-SEARCH
    assert!(rendered.contains("NAV-FILE-SEARCH"), "Must render NAV-FILE-SEARCH header");

    // 2. Verify Find Files input header
    assert!(rendered.contains("Find Files:"), "Must render Find Files prompt");

    // 3. Verify files are listed in the UI
    assert!(rendered.contains("config.toml"), "Must render config.toml");
    assert!(rendered.contains("server.rs"), "Must render server.rs");

    // 4. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("file_search").unwrap();
    assert_eq!(plugin.id(), "file_search");
    assert_eq!(plugin.label(), "file_search");
    assert_eq!(plugin.icon(), "📄");
}

#[test]
fn test_nav_file_search_ui_arrow_keys_and_enter_navigation() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("alpha.rs"), "").unwrap();
    fs::write(root.join("beta.rs"), "").unwrap();
    fs::write(root.join("gamma.rs"), "").unwrap();

    let cfg = Config::default();
    let mut plugin = FileSearchPlugin::new(root);

    assert_eq!(plugin.matched_files.len(), 3);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow Navigation ──────────────────────────────────────────────
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // Clamps at max
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // Clamps at 0
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 3. Enter opens selected file ──────────────────────────────────────────
    plugin.selected = 1;
    let expected_file = plugin.matched_files[1].clone();
    let open_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        open_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if *path == expected_file)),
        "Enter on file must return OpenFile command"
    );

    // ── 4. Verify visual indicator > on selected row ──────────────────────────
    let lines = plugin.render_lines(60);
    let selected_line = lines.iter().find(|l| l.starts_with("> ")).expect("Must have visual selection > ");
    assert!(selected_line.contains(&expected_file.file_name().unwrap().to_string_lossy().to_string()));
}

#[test]
fn test_nav_file_search_ui_shortcuts_typing_and_cursor_clicks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("document_alpha.md"), "# Alpha").unwrap();
    fs::write(root.join("document_beta.md"), "# Beta").unwrap();
    fs::write(root.join("utility.rs"), "pub fn util() {}").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    let cfg = Config::default();

    // ── 1. Global Shortcut Ctrl+E activates File Search ───────────────────────
    app.sidebar_host.activate_view("explorer");
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");

    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert_eq!(app.sidebar_host.get_active_view_id(), "file_search");
    assert_eq!(app.focused, "sidebar");

    let mut plugin = FileSearchPlugin::new(root);

    // ── 2. Real-Time Typing Filters File List ─────────────────────────────────
    for ch in "alpha".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.query, "alpha");
    assert_eq!(plugin.matched_files.len(), 1);
    assert!(plugin.matched_files[0].ends_with("document_alpha.md"));

    // Backspace typing
    for _ in 0..5 {
        plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.query, "");
    assert_eq!(plugin.matched_files.len(), 3);

    // Type "util"
    for ch in "util".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.matched_files.len(), 1);
    assert!(plugin.matched_files[0].ends_with("utility.rs"));

    // ── 3. Cursor Click on result row opens file ──────────────────────────────
    // Row 0: Find Files: util_
    // Row 1: ──────────────
    // Row 2: > utility.rs
    let click_cmds = plugin.handle_click(2, &cfg);
    assert!(
        click_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if path.ends_with("utility.rs"))),
        "Clicking row must open file"
    );
}
