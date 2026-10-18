use std::fs;
use crossterm::event::{KeyCode, KeyModifiers};

use crate::plugins::SidebarCommand;
use super::super::types::VimaiApp;

#[test]
fn ctrl_o_shows_open_folder_popup() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.open_folder_popup.is_visible);
}

#[test]
fn open_folder_popup_typing_and_esc() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    assert!(app.open_folder_popup.is_visible);

    // Type characters
    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('c'), KeyModifiers::empty());
    assert_eq!(app.open_folder_popup.input, "src");

    // Backspace
    app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
    assert_eq!(app.open_folder_popup.input, "sr");

    // Esc cancels
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn open_folder_popup_confirm_triggers_window_opening() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.open_folder_popup.is_visible);
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn command_palette_opens_new_window_command() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenFolderInNewWindow(None));
    assert!(app.open_folder_popup.is_visible);
}

#[test]
fn f2_shows_rename_popup_and_renames_file() {
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("old_name.txt");
    fs::write(&file_path, "hello world").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.active_file = Some(file_path.clone());
    assert!(!app.rename_popup.is_visible);

    // Press F2
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_name.txt");
    assert_eq!(app.rename_popup.target_path, file_path);
    assert!(!app.rename_popup.is_dir);

    // Change name to new_name.txt and confirm with Enter
    app.rename_popup.input = "new_name.txt".to_string();
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);

    let new_file_path = dir.path().join("new_name.txt");
    assert!(!file_path.exists());
    assert!(new_file_path.exists());
    assert_eq!(app.active_file, Some(new_file_path));
    assert!(app.status_message.as_ref().unwrap().contains("Renamed file 'old_name.txt' to 'new_name.txt'"));
}

#[test]
fn f2_shows_rename_popup_and_renames_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    fs::create_dir(&folder_path).unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path.clone()), Some(true));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_folder");
    assert!(app.rename_popup.is_dir);

    // Change name to new_folder and press Enter
    app.rename_popup.input = "new_folder".to_string();
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);

    let new_folder_path = dir.path().join("new_folder");
    assert!(!folder_path.exists());
    assert!(new_folder_path.exists());
    assert!(app.status_message.as_ref().unwrap().contains("Renamed folder 'old_folder' to 'new_folder'"));
}

#[test]
fn command_palette_rename_commands_trigger_popup() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // RenameFile command from palette
    app.apply_sidebar_command(SidebarCommand::RenameFile(None));
    assert!(app.rename_popup.is_visible);
    assert!(!app.rename_popup.is_dir);

    // Esc cancels
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);

    // RenameFolder command from palette
    app.apply_sidebar_command(SidebarCommand::RenameFolder(None));
    assert!(app.rename_popup.is_visible);
    assert!(app.rename_popup.is_dir);

    app.close_rename_popup();
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn command_palette_file_operations_trigger_explorer_actions() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. CreateFile from palette
    app.apply_sidebar_command(SidebarCommand::CreateFile);
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    assert_eq!(app.focused, "sidebar");
    let lines = app.sidebar_host.render_active_lines(40);
    assert!(lines.iter().any(|l| l.contains("new file:")));

    // Cancel create mode
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    let lines = app.sidebar_host.render_active_lines(40);
    assert!(!lines.iter().any(|l| l.contains("new file:")));

    // 2. CreateFolder from palette
    app.apply_sidebar_command(SidebarCommand::CreateFolder);
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    let lines = app.sidebar_host.render_active_lines(40);
    assert!(lines.iter().any(|l| l.contains("new dir:")));

    // Type folder name and confirm
    for c in "my_new_dir".chars() {
        app.handle_key_event(KeyCode::Char(c), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(dir.path().join("my_new_dir").is_dir());

    // 3. DeleteSelected from palette
    let sample_file = dir.path().join("sample.txt");
    fs::write(&sample_file, "content").unwrap();
    if let Some(plugin) = app.sidebar_host.get_plugin_mut("explorer") {
        let exp = plugin;
        exp.on_roots_changed(&[dir.path().to_path_buf()]);
        // Find sample_file in items and select it
        if let Some(pos) = exp.render_lines(40).iter().position(|l| l.contains("sample.txt")) {
            let _ = exp.execute_by_index(pos, &app.config);
        }
    }
    assert!(sample_file.exists());
    app.apply_sidebar_command(SidebarCommand::DeleteSelected);
    assert!(!sample_file.exists());

    // 4. RestoreDeleted from palette
    app.apply_sidebar_command(SidebarCommand::RestoreDeleted);
    assert!(sample_file.exists());
}
