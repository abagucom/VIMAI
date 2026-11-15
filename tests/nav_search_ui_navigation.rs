use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::search::SearchPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_search_ui_arrow_keys_navigation() {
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
}

#[test]
fn test_nav_search_ui_enter_executes_search_and_opens_match() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("code.rs"), "pub fn test_alpha() {}\npub fn test_beta() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = SearchPlugin::new(root);

    // Type search query in Search Input
    for ch in "test_".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.query, "test_");
    assert_eq!(plugin.results.len(), 2, "Real-time search must find 2 matches");

    // ── 1. Press Enter on Search Input jumps to first result (index 2) ─────────
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // ── 2. Down Arrow navigates to next result (index 3) ──────────────────────
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(3));

    // ── 3. Enter on Result opens file at line ─────────────────────────────────
    let open_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        open_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, line: Some(l), .. } if path.ends_with("code.rs") && *l >= 1)),
        "Enter on result must open file with line number"
    );

    // ── 4. Render lines check ─────────────────────────────────────────────────
    let lines = plugin.render_lines(60);
    let full = lines.join("\n");
    assert!(full.contains("Search: test__"), "Search line must show query with cursor");
    assert!(full.contains("code.rs:"), "Rendered lines must list matched files and lines");
}
