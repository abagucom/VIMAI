use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::file_search::FileSearchPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_file_search_ui_arrow_keys_navigation_and_clamping() {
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
}

#[test]
fn test_nav_file_search_ui_enter_opens_selected_file_and_visual_marker() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("alpha.rs"), "").unwrap();
    fs::write(root.join("beta.rs"), "").unwrap();
    fs::write(root.join("gamma.rs"), "").unwrap();

    let cfg = Config::default();
    let mut plugin = FileSearchPlugin::new(root);

    // ── 1. Enter opens selected file ──────────────────────────────────────────
    plugin.selected = 1;
    let expected_file = plugin.matched_files[1].clone();
    let open_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        open_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if *path == expected_file)),
        "Enter on file must return OpenFile command"
    );

    // ── 2. Verify visual indicator > on selected row ──────────────────────────
    let lines = plugin.render_lines(60);
    let selected_line = lines.iter().find(|l| l.starts_with("> ")).expect("Must have visual selection > ");
    assert!(selected_line.contains(&expected_file.file_name().unwrap().to_string_lossy().to_string()));
}
