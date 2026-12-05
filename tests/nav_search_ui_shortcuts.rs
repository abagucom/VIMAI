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
    assert_eq!(plugin.icon(), "⌕");
}

#[test]
fn test_nav_search_ui_global_shortcuts() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut app = VimaiApp::new(root).unwrap();

    // Global Shortcut Ctrl+Shift+F activates Search
    app.sidebar_host.activate_view("explorer");
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");

    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn test_nav_search_ui_cursor_clicks_and_toggles() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("main.rs"), "fn target_symbol() {}\nfn TARGET_SYMBOL() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = SearchPlugin::new(root);

    // ── 1. Click Search Input (row corresponding to SelectSearchInput) ────────
    let _ = plugin.render_lines(80); // populates row_actions
    let search_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::SelectSearchInput).unwrap()
    };
    plugin.selected = 1;
    let _ = plugin.handle_click(search_row, &cfg);
    assert_eq!(plugin.selected, 0);

    // ── 2. Click Replace Input ────────────────────────────────────────────────
    let replace_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::SelectReplaceInput).unwrap()
    };
    let _ = plugin.handle_click(replace_row, &cfg);
    assert_eq!(plugin.selected, 1);

    // ── 3. Click Case-Insensitive Toggle ──────────────────────────────────────
    let initial_case = plugin.case_insensitive;
    let case_row = {
        let lock = plugin.row_actions.lock().unwrap();
        lock.iter().position(|&a| a == SearchRowAction::ToggleCaseInsensitive || a == SearchRowAction::ToggleCaseOrWord).unwrap()
    };
    let _ = plugin.handle_click_at(case_row, 5, &cfg);
    assert_ne!(plugin.case_insensitive, initial_case, "Clicking case toggle flips case_insensitive");

    // ── 4. Click Whole-Word Toggle ────────────────────────────────────────────
    let initial_word = plugin.whole_word;
    let _ = plugin.handle_click_at(case_row, 30, &cfg);
    assert_ne!(plugin.whole_word, initial_word, "Clicking whole-word toggle flips whole_word");

    // ── 5. Click Result Row opens file ────────────────────────────────────────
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
