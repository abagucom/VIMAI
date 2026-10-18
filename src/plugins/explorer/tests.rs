use super::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn explorer_plugin_actions_and_tree() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let cfg = Config::default();

    // Create a subfolder and a file
    let sub = path.join("subdir");
    fs::create_dir(&sub).unwrap();
    let test_file = sub.join("test.txt");
    fs::write(&test_file, "hello world").unwrap();

    let mut plugin = ExplorerPlugin::new(path, &cfg);
    assert_eq!(plugin.id(), "explorer");

    // Action buttons check: should not be in explorer lines
    let lines = plugin.render_lines(40);
    assert!(!lines.iter().any(|l| l.contains("+ New File")));
    assert!(!lines.iter().any(|l| l.contains("+ New Folder")));
    assert!(!lines.iter().any(|l| l.contains("🗑 Delete")));
    assert!(!lines.iter().any(|l| l.contains("↺ Restore Deleted")));
    assert!(!lines.iter().any(|l| l.contains("− Remove Folder from Workspace")));
    assert!(!lines.iter().any(|l| l.contains("Remove External Folder")));
    assert!(!lines.iter().any(|l| l.contains("📁 📁")), "Should not have double folder icons");

    // Test Remove Folder from Workspace action via execute_file_action
    let cmd = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(cmd, vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);

    // Test with multiple roots: select extra_dir and test Remove Folder from Workspace
    let extra_dir = tempdir().unwrap();
    plugin.on_roots_changed(&[path.to_path_buf(), extra_dir.path().to_path_buf()]);
    assert_eq!(plugin.roots.len(), 2);
    let extra_pos = plugin.items.iter().position(|i| i.path == extra_dir.path()).unwrap();
    plugin.selected = extra_pos;
    let cmd_multi = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(cmd_multi, vec![SidebarCommand::RemoveFolderFromWorkspace(Some(extra_dir.path().to_path_buf()))]);

    // Create file action
    plugin.selected = 0;
    plugin.execute_file_action("create-file");
    assert_eq!(plugin.create_mode.as_deref(), Some("file"));
    plugin.create_name = "created.txt".to_string();
    plugin.commit_create();
    assert!(path.join("created.txt").exists());

    // Create dir action
    plugin.execute_file_action("create-dir");
    assert_eq!(plugin.create_mode.as_deref(), Some("dir"));
    plugin.create_name = "created_dir".to_string();
    plugin.commit_create();
    assert!(path.join("created_dir").is_dir());

    // Expand subdir
    let subdir_pos = plugin.items.iter().position(|i| i.path == sub);
    assert!(subdir_pos.is_some());
    let item_idx = subdir_pos.unwrap();
    plugin.execute_by_index(item_idx, &cfg);
    assert!(plugin.expanded.contains(&sub));

    // Rebuild tree should show test.txt
    plugin.rebuild_tree();
    assert!(plugin.items.iter().any(|i| i.path == test_file));

    // Test delete and restore
    let test_file_pos = plugin.items.iter().position(|i| i.path == test_file).unwrap();
    plugin.selected = test_file_pos;
    plugin.delete_selected();
    assert!(!test_file.exists());
    assert_eq!(plugin.deleted_history.len(), 1);

    plugin.restore_last_deleted();
    assert!(test_file.exists());
}

