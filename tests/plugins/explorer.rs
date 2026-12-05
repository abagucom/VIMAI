use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::{Color, Modifier};
use std::fs;
use std::process::Command;
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

// ──── ExplorerPlugin::new / id / selectable_count ────────────────────────────

#[test]
fn explorer_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.id(), "explorer");
}

#[test]
fn explorer_plugin_selectable_count_non_zero() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("file.txt"), "content").unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert!(plugin.selectable_count() >= 1);
}

// ──── Action buttons removed from explorer lines ─────────────────────────────

#[test]
fn explorer_lines_do_not_contain_action_buttons() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(!lines.iter().any(|l| l.contains("+ New File")));
    assert!(!lines.iter().any(|l| l.contains("+ New Folder")));
    assert!(!lines.iter().any(|l| l.contains("🗑 Delete")));
    assert!(!lines.iter().any(|l| l.contains("↺ Restore Deleted")));
}

// ──── execute_file_action ─────────────────────────────────────────────────────

#[test]
fn execute_file_action_remove_folder_from_workspace() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let cmd = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(cmd, vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);
}

#[test]
fn execute_file_action_remove_folder_with_multiple_roots() {
    let dir = tempdir().unwrap();
    let extra_dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.on_roots_changed(&[dir.path().to_path_buf(), extra_dir.path().to_path_buf()]);
    assert_eq!(plugin.roots.len(), 2);
    let extra_pos = plugin
        .items
        .iter()
        .position(|i| i.path == extra_dir.path())
        .unwrap();
    plugin.selected = extra_pos;
    let cmd = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(
        cmd,
        vec![SidebarCommand::RemoveFolderFromWorkspace(Some(
            extra_dir.path().to_path_buf()
        ))]
    );
}

#[test]
fn execute_file_action_create_file_enters_create_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-file");
    assert_eq!(plugin.create_mode.as_deref(), Some("file"));
}

#[test]
fn execute_file_action_create_dir_enters_create_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-dir");
    assert_eq!(plugin.create_mode.as_deref(), Some("dir"));
}

// ──── get_selected_root ───────────────────────────────────────────────────────

#[test]
fn get_selected_root_returns_root_path() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let root = plugin.get_selected_root();
    assert!(root.is_some());
}

// ──── delete_selected / restore_last_deleted ─────────────────────────────────

#[test]
fn delete_selected_removes_file_and_restore_brings_it_back() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).unwrap();
    let test_file = sub.join("test.txt");
    fs::write(&test_file, "hello world").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    // Expand subdir first
    let subdir_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.execute_by_index(subdir_pos, &cfg);
    plugin.rebuild_tree();

    // Find and select test.txt
    let file_pos = plugin
        .items
        .iter()
        .position(|i| i.path == test_file)
        .unwrap();
    plugin.selected = file_pos;

    // Delete
    plugin.delete_selected();
    assert!(!test_file.exists());
    assert_eq!(plugin.deleted_history.len(), 1);

    // Restore
    plugin.restore_last_deleted();
    assert!(test_file.exists());
    assert!(plugin.deleted_history.is_empty());
}

// ──── commit_create ───────────────────────────────────────────────────────────

#[test]
fn commit_create_creates_file_on_disk() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-file");
    plugin.create_name = "created.txt".to_string();
    plugin.commit_create();
    assert!(dir.path().join("created.txt").exists());
}

#[test]
fn commit_create_creates_directory_on_disk() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-dir");
    plugin.create_name = "new_dir".to_string();
    plugin.commit_create();
    assert!(dir.path().join("new_dir").is_dir());
}

// ──── get_selected_item ───────────────────────────────────────────────────────

#[test]
fn get_selected_item_returns_item() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("foo.txt"), "").unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let item = plugin.get_selected_item();
    assert!(item.is_some());
}

// ──── rebuild_tree ────────────────────────────────────────────────────────────

#[test]
fn rebuild_tree_includes_expanded_subdirectory_files() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).unwrap();
    let test_file = sub.join("test.txt");
    fs::write(&test_file, "hello world").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);

    // Expand subdir
    let subdir_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.execute_by_index(subdir_pos, &cfg);
    plugin.rebuild_tree();

    assert!(plugin.items.iter().any(|i| i.path == test_file));
}

// ──── update_last_selected_root ───────────────────────────────────────────────

#[test]
fn update_last_selected_root_does_not_panic() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    // Just verify it runs without panicking
    plugin.update_last_selected_root();
}

// ──── set_external_picker_mode / exit_external_picker_mode ───────────────────

#[test]
fn set_and_exit_external_picker_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.set_external_picker_mode(Some("file".to_string()));
    // Should not panic
    plugin.exit_external_picker_mode();
}

// ──── refresh_git_status ──────────────────────────────────────────────────────

#[test]
fn refresh_git_status_does_not_panic_in_non_git_dir() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    // In a non-git directory, refresh should silently do nothing
    plugin.refresh_git_status();
    assert!(plugin.git_status_cache.is_empty());
}

// ──── workspace header and root folder rendering ──────────────────────────────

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

    // Line 0: WORKSPACE header (no folder icon)
    assert!(lines[0].contains("WORKSPACE"));
    assert!(!lines[0].contains("▣"));

    // Line 1: Root folder with ▣ icon and folder name
    assert!(lines[1].contains("▣"));
    let root_name = dir.path().file_name().unwrap().to_string_lossy();
    assert!(lines[1].contains(&*root_name));

    // Lines inside root folder: src directory with ▣ icon
    assert!(lines.iter().any(|l| l.contains("▣ src")));
    // File inside root folder: Cargo.toml with ▤ icon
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

    // Root folder should resolve "workspace" to "vimai" from Cargo.toml
    assert!(lines[1].contains("▣ vimai"));
}

// ──── handle_key folder navigation tests ─────────────────────────────────────

#[test]
fn explorer_handle_key_up_down_navigates_items() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir(&sub).unwrap();
    fs::write(dir.path().join("file.txt"), "hello").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // Down arrow advances selection
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert_eq!(plugin.selected_index(), Some(1));

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // Up arrow moves selection back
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

    // Find src folder position
    let src_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.selected = src_pos;

    // Initially src is not expanded
    assert!(!plugin.expanded.contains(&sub));

    // Spacebar on collapsed folder expands it
    let cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(plugin.expanded.contains(&sub));
    assert!(plugin.items.iter().any(|i| i.path == file));

    // Spacebar on already expanded folder collapses it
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

    // Left arrow does not collapse expanded folder; it is noop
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

    // At index 0 (WORKSPACE header, depth 0), Left arrow does not change pane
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

    // Right arrow on folder does not expand folder; only spacebar expands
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

    assert!(!plugin.expanded.contains(&sub));

    // Space expands folder
    plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(plugin.expanded.contains(&sub));

    // Space collapses folder
    plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(!plugin.expanded.contains(&sub));

    // Enter expands folder
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.expanded.contains(&sub));

    // Enter collapses folder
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

    let pos = plugin.items.iter().position(|i| i.path == file).unwrap();
    plugin.selected = pos;

    let cmds = plugin.handle_key(KeyCode::Delete, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(!file.exists(), "file should be deleted from disk");
}

#[test]
fn explorer_handle_key_d_creates_folders_incrementally() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);

    // Initial press of 'd' creates test-1
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::Noop]);
    assert!(dir.path().join("test-1").is_dir(), "test-1 should exist");

    // Second press of 'd' creates test-2
    plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-2").is_dir(), "test-2 should exist");

    // Third press of 'd' creates test-3
    plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-3").is_dir(), "test-3 should exist");
}

#[test]
fn explorer_handle_key_n_creates_files_incrementally() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);

    // Initial press of 'n' creates test-1.txt and previews it
    let cmds = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-1.txt").is_file(), "test-1.txt should exist");
    match &cmds[0] {
        SidebarCommand::OpenFile { path, .. } => {
            assert_eq!(path, &dir.path().join("test-1.txt"));
        }
        other => panic!("Expected OpenFile command, got {:?}", other),
    }

    // Second press of 'n' creates test-2.txt
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-2.txt").is_file(), "test-2.txt should exist");

    // Third press of 'n' creates test-3.txt
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(dir.path().join("test-3.txt").is_file(), "test-3.txt should exist");
}

#[test]
fn explorer_styled_lines_renders_changed_files_in_red() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let file = dir.path().join("modified.txt");
    fs::write(&file, "initial").unwrap();
    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();

    // Now modify the file
    fs::write(&file, "modified content").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_eq!(span.style.fg, Some(Color::Red), "Changed file should have red font");
                found_span = true;
            }
        }
    }
    assert!(found_span, "Should have rendered modified.txt span");
}

#[test]
fn explorer_poll_events_detects_git_commit_and_restores_original_color() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let file = dir.path().join("modified.txt");
    fs::write(&file, "initial").unwrap();
    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();

    // Modify the file on disk
    fs::write(&file, "modified content").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    // Before commit: should be red [M]
    let styled_before = plugin.render_styled_lines(40);
    let mut red_before = false;
    for line in &styled_before {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_eq!(span.style.fg, Some(Color::Red));
                red_before = true;
            }
        }
    }
    assert!(red_before, "File should initially be red");

    // Stage and commit the change in git (as user would in terminal)
    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "commit change"]).current_dir(dir.path()).output();

    // Event-driven poll: sleep slightly for debounce then poll
    std::thread::sleep(std::time::Duration::from_millis(120));
    let detected = plugin.poll_events();
    assert!(detected, "poll_events should detect git commit");

    // After commit: should be restored to default style (no red, no [M])
    let styled_after = plugin.render_styled_lines(40);
    let mut found_after = false;
    for line in &styled_after {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_ne!(span.style.fg, Some(Color::Red), "Committed file should not be red");
                assert_eq!(span.style.fg, None, "Committed file should be restored to default color");
                found_after = true;
            }
        }
        assert!(!line.spans.iter().any(|s| s.content.contains("[M]")), "Should not have [M] marker");
    }
    assert!(found_after, "File should be found after commit");
}

#[test]
fn explorer_styled_lines_renders_new_files_in_green() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let file = dir.path().join("new_untracked.txt");
    fs::write(&file, "brand new file").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "new_untracked.txt" {
                assert_eq!(span.style.fg, Some(Color::Green), "New file should have green font");
                found_span = true;
            }
        }
    }
    assert!(found_span, "Should have rendered new_untracked.txt span");
}

#[test]
fn explorer_styled_lines_renders_deleted_files_with_strikethrough() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("delete_me.txt");
    fs::write(&file, "will be deleted").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);

    let pos = plugin.items.iter().position(|i| i.path == file).unwrap();
    plugin.selected = pos;
    plugin.delete_selected();

    assert!(!file.exists(), "file should be deleted on disk");
    assert!(plugin.items.iter().any(|i| i.path == file && i.is_deleted), "file should remain in explorer items as deleted");

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "delete_me.txt" {
                assert!(
                    span.style.add_modifier.contains(Modifier::CROSSED_OUT),
                    "Deleted file should have strikethrough (CROSSED_OUT) modifier"
                );
                found_span = true;
            }
        }
    }
    assert!(found_span, "Should have rendered delete_me.txt span");
}

#[test]
fn deleted_file_content_is_previewable_without_affecting_git_status() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let file = dir.path().join("deleted_tracked.txt");
    fs::write(&file, "precious original content").unwrap();
    let _ = Command::new("git").args(["add", "deleted_tracked.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "add tracked file"]).current_dir(dir.path()).output();

    // Now delete it
    fs::remove_file(&file).unwrap();

    let status_before = Command::new("git").args(["status", "--porcelain"]).current_dir(dir.path()).output().unwrap();
    let status_str_before = String::from_utf8_lossy(&status_before.stdout).to_string();
    assert!(status_str_before.contains("D deleted_tracked.txt"));

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let deleted_item = plugin.items.iter().find(|i| i.path == file).expect("Deleted file should be present in explorer");
    assert!(deleted_item.is_deleted);

    let preview_path = plugin.get_preview_path_for_item(deleted_item);
    assert!(preview_path.exists(), "Preview path should exist");
    let preview_content = fs::read_to_string(&preview_path).unwrap();
    assert_eq!(preview_content, "precious original content", "Deleted file preview content should match");

    // Original file still does NOT exist in workspace
    assert!(!file.exists(), "Original file must not be restored to workspace disk by preview");

    // Git status must not be affected by the preview
    let status_after = Command::new("git").args(["status", "--porcelain"]).current_dir(dir.path()).output().unwrap();
    let status_str_after = String::from_utf8_lossy(&status_after.stdout).to_string();
    assert_eq!(status_str_before, status_str_after, "Git status must remain unaffected by previewing");
}

#[test]
fn explorer_parent_folder_changes_to_same_red_color_when_file_is_modified() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let sub_dir = dir.path().join("src").join("sub");
    fs::create_dir_all(&sub_dir).unwrap();
    let file = sub_dir.join("app.rs");
    fs::write(&file, "fn init() {}").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init app"]).current_dir(dir.path()).output();

    // Modify app.rs
    fs::write(&file, "fn init() { panic!(); }").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    // Expand src and sub
    plugin.expanded.insert(dir.path().join("src"));
    plugin.expanded.insert(sub_dir.clone());
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);

    // Verify app.rs is red
    let mut file_red = false;
    // Verify immediate parent folder "sub" is red
    let mut sub_red = false;
    // Verify ancestor folder "src" is red
    let mut src_red = false;
    // Verify root folder is red
    let mut root_red = false;
    let root_name = dir.path().file_name().unwrap().to_string_lossy();

    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "app.rs" {
                assert_eq!(span.style.fg, Some(Color::Red), "File app.rs should have red font");
                file_red = true;
            }
            if span.content == "sub" {
                assert_eq!(span.style.fg, Some(Color::Red), "Parent folder 'sub' should have red font matching modified file");
                sub_red = true;
            }
            if span.content == "src" {
                assert_eq!(span.style.fg, Some(Color::Red), "Ancestor folder 'src' should have red font matching modified file");
                src_red = true;
            }
            if span.content.contains(&*root_name) {
                assert_eq!(span.style.fg, Some(Color::Red), "Root folder should have red font matching modified file");
                root_red = true;
            }
        }
    }

    assert!(file_red, "Modified file app.rs span should be found and red");
    assert!(sub_red, "Parent folder 'sub' span should be found and red");
    assert!(src_red, "Ancestor folder 'src' span should be found and red");
    assert!(root_red, "Root folder span should be found and red");
}

#[test]
fn explorer_parent_folder_changes_to_same_green_color_when_file_is_new_or_untracked() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let root_file = dir.path().join("README.md");
    fs::write(&root_file, "# Readme").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "initial commit"]).current_dir(dir.path()).output();

    // Create a new untracked file inside components
    let comp_dir = dir.path().join("components");
    fs::create_dir_all(&comp_dir).unwrap();
    let new_file = comp_dir.join("button.rs");
    fs::write(&new_file, "pub struct Button;").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.expanded.insert(comp_dir.clone());
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);

    let mut button_green = false;
    let mut comp_green = false;
    let mut root_green = false;
    let root_name = dir.path().file_name().unwrap().to_string_lossy();

    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "button.rs" {
                assert_eq!(span.style.fg, Some(Color::Green), "New file button.rs should have green font");
                button_green = true;
            }
            if span.content == "components" {
                assert_eq!(span.style.fg, Some(Color::Green), "Parent folder 'components' should have green font matching untracked file");
                comp_green = true;
            }
            if span.content.contains(&*root_name) {
                assert_eq!(span.style.fg, Some(Color::Green), "Root folder should have green font matching untracked file");
                root_green = true;
            }
        }
    }

    assert!(button_green, "Untracked file span should be found and green");
    assert!(comp_green, "Parent folder 'components' span should be found and green");
    assert!(root_green, "Root folder span should be found and green");
}

#[test]
fn explorer_collapsed_parent_folder_still_reflects_descendant_change_color() {
    let dir = tempdir().unwrap();
    let _ = Command::new("git").args(["init"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir.path()).output();

    let sub_dir = dir.path().join("src");
    fs::create_dir_all(&sub_dir).unwrap();
    let file = sub_dir.join("lib.rs");
    fs::write(&file, "pub fn hello() {}").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();

    // Modify file
    fs::write(&file, "pub fn hello() { println!(\"changed\"); }").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    // Keep 'src' collapsed (do not insert into expanded)
    plugin.expanded.remove(&sub_dir);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);

    let mut src_found_and_red = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "src" {
                assert_eq!(span.style.fg, Some(Color::Red), "Collapsed folder 'src' should still have red font because children are modified");
                src_found_and_red = true;
            }
        }
    }
    assert!(src_found_and_red, "Collapsed folder 'src' span should be found and colored red");
}

#[test]
fn explorer_multi_select_space_shift_esc_and_compare_shortcut() {
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("alpha.txt");
    let f2 = dir.path().join("beta.txt");
    let f3 = dir.path().join("gamma.txt");
    fs::write(&f1, "one").unwrap();
    fs::write(&f2, "two").unwrap();
    fs::write(&f3, "three").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);

    let alpha_pos = plugin.items.iter().position(|i| i.path == f1).unwrap();
    let beta_pos = plugin.items.iter().position(|i| i.path == f2).unwrap();

    // Pressing 'c' with < 2 selected files prompts user
    let early_cmds = plugin.handle_key(KeyCode::Char('c'), KeyModifiers::empty(), &cfg);
    assert!(
        early_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("at least 2 files"))),
        "Expected status prompt when fewer than 2 files selected, got {:?}",
        early_cmds
    );

    // Space on file selects it without changing directory expansion
    plugin.set_selected_index(beta_pos);
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone()]);

    // Space on second file selects it in order
    plugin.set_selected_index(alpha_pos);
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone(), f1.clone()]);

    // Render lines & styled lines display checkmark marker
    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("✓ ▤ alpha.txt")));
    assert!(lines.iter().any(|l| l.contains("✓ ▤ beta.txt")));
    let styled = plugin.render_styled_lines(40);
    assert!(styled.iter().any(|l| l.spans.iter().any(|s| s.content.contains("✓"))));

    // Pressing 'c' emits CompareFiles in selection order
    let cmp_cmds = plugin.handle_key(KeyCode::Char('c'), KeyModifiers::empty(), &cfg);
    assert_eq!(
        cmp_cmds,
        vec![SidebarCommand::CompareFiles(vec![f2.clone(), f1.clone()])]
    );

    // Space again deselects alpha.txt
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone()]);

    // Esc clears all selected files
    let _ = plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(plugin.selected_files.is_empty());

    // Shift+Down selects contiguous files
    plugin.set_selected_index(alpha_pos);
    let _ = plugin.handle_key(KeyCode::Down, KeyModifiers::SHIFT, &cfg);
    assert_eq!(plugin.selected_files, vec![f1, f2]);
}
