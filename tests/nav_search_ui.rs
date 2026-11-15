use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::search::{SearchPlugin, SearchRowAction};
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
fn test_nav_search_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("data.txt"), "hello rust world\nlearning rust fast\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("search");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-SEARCH
    assert!(rendered.contains("NAV-SEARCH"), "Must render NAV-SEARCH header");

    // 2. Verify Search input and Replace input lines are present
    assert!(rendered.contains("Search:"), "Must render Search input label");
    assert!(rendered.contains("Replace:"), "Must render Replace input label");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("search").unwrap();
    assert_eq!(plugin.id(), "search");
    assert_eq!(plugin.label(), "search");
    assert_eq!(plugin.icon(), "🔍");
}

#[test]
fn test_nav_search_ui_arrow_keys_and_enter_navigation() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("code.rs"), "pub fn test_alpha() {}\npub fn test_beta() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = SearchPlugin::new(root);

    // Initial selected index is 0 (Search Input)
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow moves to Replace Input (index 1) ────────────────────────
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));

    // ── 2. Up Arrow moves back to Search Input (index 0) ──────────────────────
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // Clamps at 0
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 3. Type search query in Search Input ──────────────────────────────────
    for ch in "test_".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.query, "test_");
    assert_eq!(plugin.results.len(), 2, "Real-time search must find 2 matches");

    // ── 4. Press Enter on Search Input jumps to first result (index 2) ─────────
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // ── 5. Down Arrow navigates to next result (index 3) ──────────────────────
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(3));

    // ── 6. Enter on Result opens file at line ─────────────────────────────────
    let open_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        open_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, line: Some(l), .. } if path.ends_with("code.rs") && *l >= 1)),
        "Enter on result must open file with line number"
    );

    // ── 7. Render lines check ─────────────────────────────────────────────────
    let lines = plugin.render_lines(60);
    let full = lines.join("\n");
    assert!(full.contains("Search: test__"), "Search line must show query with cursor");
    assert!(full.contains("code.rs:"), "Rendered lines must list matched files and lines");
}

#[test]
fn test_nav_search_ui_shortcuts_and_cursor_clicks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("main.rs"), "fn target_symbol() {}\nfn TARGET_SYMBOL() {}\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    let cfg = Config::default();

    // ── 1. Global Shortcut Ctrl+Shift+F activates Search ──────────────────────
    app.sidebar_host.activate_view("explorer");
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");

    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
    assert_eq!(app.focused, "sidebar");

    let mut plugin = SearchPlugin::new(root);

    // ── 2. Click Search Input (row corresponding to SelectSearchInput) ────────
    let _ = plugin.render_lines(80); // populates row_actions
    let search_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::SelectSearchInput).unwrap()
    };
    plugin.selected = 1;
    let _ = plugin.handle_click(search_row, &cfg);
    assert_eq!(plugin.selected, 0);

    // ── 3. Click Replace Input ────────────────────────────────────────────────
    let replace_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::SelectReplaceInput).unwrap()
    };
    let _ = plugin.handle_click(replace_row, &cfg);
    assert_eq!(plugin.selected, 1);

    // ── 4. Click Case-Insensitive Toggle ──────────────────────────────────────
    let initial_case = plugin.case_insensitive;
    let case_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::ToggleCaseInsensitive || a == SearchRowAction::ToggleCaseOrWord).unwrap()
    };
    let _ = plugin.handle_click_at(case_row, 5, &cfg);
    assert_ne!(plugin.case_insensitive, initial_case, "Clicking case toggle flips case_insensitive");

    // ── 5. Click Whole-Word Toggle ────────────────────────────────────────────
    let initial_word = plugin.whole_word;
    let _ = plugin.handle_click_at(case_row, 30, &cfg);
    assert_ne!(plugin.whole_word, initial_word, "Clicking whole-word toggle flips whole_word");

    // ── 6. Click Result Row opens file ────────────────────────────────────────
    plugin.query = "target_symbol".to_string();
    plugin.case_insensitive = true;
    plugin.execute_search();
    assert!(!plugin.results.is_empty());

    let _ = plugin.render_lines(80);
    let result_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| matches!(a, SearchRowAction::OpenResult(_))).unwrap()
    };
    let click_res = plugin.handle_click(result_row, &cfg);
    assert!(
        click_res.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if path.ends_with("main.rs"))),
        "Clicking result opens file"
    );
}
