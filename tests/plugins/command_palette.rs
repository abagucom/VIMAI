use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::command_palette::CommandPalettePlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn command_palette_id_is_correct() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.id(), "command_palette");
}

#[test]
fn command_palette_initial_selected_index_is_zero() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn command_palette_navigates_down() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
}

#[test]
fn command_palette_navigates_up() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn command_palette_execute_open_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(0, &cfg),
        vec![SidebarCommand::OpenExternalFilePicker]
    );
}

#[test]
fn command_palette_execute_open_folder_picker() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(1, &cfg),
        vec![SidebarCommand::OpenExternalFolderPicker]
    );
}

#[test]
fn command_palette_execute_remove_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(3, &cfg),
        vec![SidebarCommand::RemoveFolderFromWorkspace(None)]
    );
}

#[test]
fn command_palette_execute_open_new_window() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(6, &cfg),
        vec![SidebarCommand::OpenFolderInNewWindow(None)]
    );
}

#[test]
fn command_palette_execute_rename_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(7, &cfg),
        vec![SidebarCommand::RenameFile(None)]
    );
}

#[test]
fn command_palette_execute_rename_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(8, &cfg),
        vec![SidebarCommand::RenameFolder(None)]
    );
}

#[test]
fn command_palette_execute_create_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(9, &cfg),
        vec![SidebarCommand::CreateFile]
    );
}

#[test]
fn command_palette_execute_create_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(10, &cfg),
        vec![SidebarCommand::CreateFolder]
    );
}

#[test]
fn command_palette_execute_delete_selected() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(11, &cfg),
        vec![SidebarCommand::DeleteSelected]
    );
}

#[test]
fn command_palette_execute_restore_deleted() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(12, &cfg),
        vec![SidebarCommand::RestoreDeleted]
    );
}

#[test]
fn command_palette_render_lines_count() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 14);
}

#[test]
fn command_palette_render_lines_content() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(lines[0].contains("Open File"));
    assert!(lines[6].contains("Open New Window"));
    assert!(lines[7].contains("Rename File"));
    assert!(lines[8].contains("Rename Folder"));
    assert!(lines[9].contains("New File"));
    assert!(lines[10].contains("New Folder"));
    assert!(lines[11].contains("Delete"));
    assert!(lines[12].contains("Restore Deleted"));
}

#[test]
fn command_palette_init_script_has_play_icon() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(lines[5].contains("init_script.sh"));
    assert!(lines[5].contains("▶"));
}

#[test]
fn command_palette_navigation_to_init_script_previews_in_editor() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    // Navigate down to item 5 (init_script.sh)
    let mut cmds = Vec::new();
    for _ in 0..5 {
        cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::OpenFile {
            path,
            focus,
            add_to_open_editors,
            ..
        } => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
            assert!(!focus, "Preview should not focus editor");
            assert!(!add_to_open_editors, "Preview should not add to open editors tab list");
        }
        _ => panic!("Expected OpenFile preview command"),
    }
}

#[test]
fn command_palette_selected_init_script_does_not_render_preview_lines() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));

    let lines = plugin.render_lines(40);
    // When selected, lines count should still be 14 without inline preview box
    assert_eq!(lines.len(), 14);
    assert!(!lines.iter().any(|l| l.contains("Preview")));
}

#[test]
fn command_palette_clicking_play_icon_executes_script() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    // Row 5 is init_script.sh. Column >= 18 is the play icon
    let cmds = plugin.handle_click_at(5, 20, &cfg);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::ExecuteScript(path) => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
        }
        _ => panic!("Expected ExecuteScript command when clicking play icon"),
    }
}

#[test]
fn command_palette_clicking_label_previews_in_editor() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    // Row 5, Column 5 is on the label
    let cmds = plugin.handle_click_at(5, 5, &cfg);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::OpenFile { path, focus, .. } => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
            assert!(!focus);
        }
        _ => panic!("Expected OpenFile command when clicking file label"),
    }
}

#[test]
fn command_palette_on_activated_previews_when_init_script_selected() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));

    let cmds = plugin.on_activated();
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::OpenFile { path, focus, .. } => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
            assert!(!focus);
        }
        _ => panic!("Expected OpenFile command on activated"),
    }
}

#[test]
fn command_palette_pressing_enter_executes_script() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));

    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::ExecuteScript(path) => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
        }
        _ => panic!("Expected ExecuteScript command on Enter"),
    }
}

#[test]
fn command_palette_pressing_spacebar_executes_script() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));

    let cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::ExecuteScript(path) => {
            assert!(path.to_string_lossy().ends_with("init_script.sh"));
        }
        _ => panic!("Expected ExecuteScript command on Spacebar"),
    }
}

#[test]
fn command_palette_x_p_r_keys_do_not_execute_script() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(5));

    for key in ['x', 'p', 'r'] {
        let cmds = plugin.handle_key(KeyCode::Char(key), KeyModifiers::empty(), &cfg);
        assert!(cmds.is_empty(), "Key {} should not execute script", key);
    }
}

