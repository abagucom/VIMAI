use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn rebuild_tree_includes_expanded_subdirectory_files() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).unwrap();
    let test_file = sub.join("test.txt");
    fs::write(&test_file, "hello world").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let subdir_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.execute_by_index(subdir_pos, &cfg);
    plugin.rebuild_tree();
    assert!(plugin.items.iter().any(|i| i.path == test_file));
}

#[test]
fn update_last_selected_root_does_not_panic() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.update_last_selected_root();
}

#[test]
fn set_and_exit_external_picker_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.set_external_picker_mode(Some("file".to_string()));
    plugin.exit_external_picker_mode();
}

#[test]
fn refresh_git_status_does_not_panic_in_non_git_dir() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.refresh_git_status();
    assert!(plugin.git_status_cache.is_empty());
}

#[test]
fn explorer_renders_workspace_header_and_root_folder_with_icon() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("main.rs"), "fn main() {}").unwrap();
    fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"vimai\"").unwrap();

    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);

    assert!(lines[0].contains("WORKSPACE"));
    assert!(!lines[0].contains("▣"));
    assert!(lines[1].contains("▣"));
    let root_name = dir.path().file_name().unwrap().to_string_lossy();
    assert!(lines[1].contains(&*root_name));
    assert!(lines.iter().any(|l| l.contains("▣ src")));
    assert!(lines.iter().any(|l| l.contains("▤ Cargo.toml")));
}

#[test]
fn explorer_resolves_workspace_folder_name_from_env_or_cargo() {
    let dir = tempdir().unwrap();
    let ws_dir = dir.path().join("workspace");
    fs::create_dir(&ws_dir).unwrap();
    fs::write(ws_dir.join("Cargo.toml"), "[package]\nname = \"vimai\"").unwrap();

    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(&ws_dir, &cfg);
    let lines = plugin.render_lines(40);
    assert!(lines[1].contains("▣ vimai"));
}

#[test]
fn explorer_handle_key_up_down_navigates_items() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    fs::write(dir.path().join("file.txt"), "hello").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert_eq!(plugin.selected_index(), Some(1));

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    let cmds = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert_eq!(plugin.selected_index(), Some(1));
}

#[test]
fn explorer_handle_spacebar_toggles_folder() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    let file = sub.join("main.rs");
    fs::write(&file, "fn main() {}").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let src_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.selected = src_pos;
    assert!(!plugin.expanded.contains(&sub));

    let cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(plugin.expanded.contains(&sub));
    assert!(plugin.items.iter().any(|i| i.path == file));

    let cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(!plugin.expanded.contains(&sub));
}

#[test]
fn explorer_handle_key_left_moves_to_sidebar_nav() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let src_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.selected = src_pos;
    plugin.expanded.insert(sub.clone());
    let cmds = plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(plugin.expanded.contains(&sub));
}

#[test]
fn explorer_handle_key_left_at_root_noop() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    let cmds = plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
}

#[test]
fn explorer_handle_key_right_does_not_expand_folder() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let src_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.selected = src_pos;
    let cmds = plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(!plugin.expanded.contains(&sub));
}

#[test]
fn explorer_handle_key_enter_and_space_toggle_folder() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let src_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.selected = src_pos;

    plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(plugin.expanded.contains(&sub));
    plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(!plugin.expanded.contains(&sub));
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.expanded.contains(&sub));
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!plugin.expanded.contains(&sub));
}

#[test]
fn explorer_handle_key_delete_deletes_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("delete_me.txt");
    fs::write(&file, "sample text").unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = plugin.items.iter().position(|i| i.path == file).unwrap();
    let cmds = plugin.handle_key(KeyCode::Delete, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(!file.exists());
}

#[test]
fn explorer_handle_key_d_creates_folders_incrementally() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(dir.path().join("test-1").is_dir());
    plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-2").is_dir());
    plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-3").is_dir());
}

#[test]
fn explorer_handle_key_n_creates_files_incrementally() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let cmds = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-1.txt").is_file());
    match &cmds[0] {
        SidebarCommand::OpenFile { path, .. } => assert_eq!(path, &dir.path().join("test-1.txt")),
        other => panic!("Expected OpenFile command, got {:?}", other),
    }
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-2.txt").is_file());
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-3.txt").is_file());
}
