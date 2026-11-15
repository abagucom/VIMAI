use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_explorer_ui_arrow_keys_navigation_and_clamping() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs").join("guide.txt"), "hello").unwrap();
    fs::write(root.join("Cargo.toml"), "[package]").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();

    let initial_idx = app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap();

    // ── 1. Down Arrow Navigation ──────────────────────────────────────────────
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    let down_idx = app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap();
    assert_eq!(down_idx, initial_idx + 1);

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    let up_idx = app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap();
    assert_eq!(up_idx, initial_idx);

    // ── 3. Top Boundary Clamping ──────────────────────────────────────────────
    for _ in 0..10 {
        app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    }
    assert_eq!(app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap(), 0);

    // ── 4. Bottom Boundary Clamping ───────────────────────────────────────────
    for _ in 0..50 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    let bottom_idx = app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap();
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.sidebar_host.get_plugin("explorer").unwrap().selected_index().unwrap(), bottom_idx);
}

#[test]
fn test_nav_explorer_ui_enter_and_space_folder_expansion_and_file_opening() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs").join("guide.txt"), "hello").unwrap();
    fs::write(root.join("Cargo.toml"), "[package]").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(root, &cfg);

    // Select the "docs" directory
    let docs_idx = plugin.items.iter().position(|it| it.name == "docs").expect("docs dir exists");
    plugin.set_selected_index(docs_idx);

    // ── 1. Press Enter to expand directory ────────────────────────────────────
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(cmds.is_empty(), "Expanding directory returns no command directly");
    assert!(plugin.items.iter().any(|it| it.name == "guide.txt"), "guide.txt must appear after expanding docs");

    // ── 2. Press Enter again to collapse directory ────────────────────────────
    plugin.set_selected_index(docs_idx);
    let _ = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!plugin.items.iter().any(|it| it.name == "guide.txt"), "guide.txt hidden after collapsing docs");

    // ── 3. Spacebar toggles directory ─────────────────────────────────────────
    plugin.set_selected_index(docs_idx);
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(plugin.items.iter().any(|it| it.name == "guide.txt"), "Space toggles directory open");

    // ── 4. Enter on File opens it ─────────────────────────────────────────────
    let file_idx = plugin.items.iter().position(|it| it.name == "Cargo.toml").expect("Cargo.toml exists");
    let open_cmds = plugin.execute_by_index(file_idx, &cfg);
    assert!(
        open_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if path.ends_with("Cargo.toml"))),
        "Enter on file must return SidebarCommand::OpenFile"
    );

    // ── 5. Render lines verification ──────────────────────────────────────────
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("Cargo.toml")), "Rendered lines must contain Cargo.toml");
}
