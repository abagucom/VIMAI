use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};
use vimai::plugins::SidebarCommand;

#[test]
fn remove_folder_from_workspace_prevents_removing_last_root() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.workspace_roots.len(), 1);
    app.remove_folder_from_workspace(None);
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace must contain at least one folder")
    );
}

#[test]
fn remove_folder_from_workspace_removes_second_root() {
    let dir = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let new_roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
    app.workspace_roots = new_roots.clone();
    app.sidebar_host.notify_roots_changed(&new_roots);
    app.remove_folder_from_workspace(Some(dir2.path()));
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_ref().unwrap().starts_with("Removed '"));
}

#[test]
fn apply_sidebar_command_open_folder_in_new_window_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenFolderInNewWindow(None));
    assert!(app.open_folder_popup.is_visible);
}

#[test]
fn apply_sidebar_command_rename_file_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFile(None));
    assert!(app.rename_popup.is_visible);
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn apply_sidebar_command_rename_folder_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFolder(None));
    assert!(app.rename_popup.is_visible);
    assert!(app.rename_popup.is_dir);
}

#[test]
fn open_file_in_editor_sets_editing_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
    let file_path = dir.path().join("test.txt");
    app.open_file_in_editor(&file_path, None);
    assert!(app.is_editing_file());
    assert_eq!(app.active_file, Some(file_path));
}

#[test]
fn new_file_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.new_file_in_editor();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn save_file_as_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.save_file_as_in_editor(&dir.path().join("my_new_file.txt"));
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn is_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
}

#[test]
fn set_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_editing_file(true);
    assert!(app.is_editing_file());
    app.set_editing_file(false);
    assert!(!app.is_editing_file());
}

#[test]
fn is_terminal_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_terminal_editing_file());
}

#[test]
fn set_terminal_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_terminal_editing_file(true);
    assert!(app.is_terminal_editing_file());
    app.set_terminal_editing_file(false);
    assert!(!app.is_terminal_editing_file());
}

#[test]
fn show_and_close_open_file_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_file_popup.is_visible);
    app.show_open_file_popup();
    assert!(app.open_file_popup.is_visible);
    app.close_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
}

#[test]
fn scan_file_suggestions_returns_files() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test_file.txt");
    std::fs::write(&file, "hello").unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(app.scan_file_suggestions().iter().any(|p| p == &file));
}

#[test]
fn confirm_open_file_popup_opens_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("doc.rs");
    std::fs::write(&file, "// doc").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_file_popup();
    app.open_file_popup.input = file.to_string_lossy().to_string();
    app.confirm_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
    assert_eq!(app.active_file, Some(file));
}

#[test]
fn show_and_close_open_folder_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_folder_popup.is_visible);
    app.show_open_folder_popup();
    assert!(app.open_folder_popup.is_visible);
    app.close_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn scan_folder_suggestions_returns_dirs() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    std::fs::create_dir(&sub).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    assert!(app.scan_folder_suggestions().iter().any(|p| p == &sub));
}

#[test]
fn confirm_open_folder_popup_closes_and_sets_status() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    app.confirm_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn open_folder_in_new_window_sets_status_message() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_in_new_window(dir.path());
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn show_rename_popup_for_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old_name.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path), Some(false));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_name.txt");
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn show_rename_popup_for_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path), Some(true));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_folder");
    assert!(app.rename_popup.is_dir);
}

#[test]
fn close_rename_popup_hides_popup() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("file.txt");
    std::fs::write(&file_path, "").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path), Some(false));
    app.close_rename_popup();
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path.clone()), Some(false));
    app.rename_popup.input = "new.txt".to_string();
    app.confirm_rename_popup();
    assert!(!file_path.exists());
    assert!(dir.path().join("new.txt").exists());
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path.clone()), Some(true));
    app.rename_popup.input = "new_folder".to_string();
    app.confirm_rename_popup();
    assert!(!folder_path.exists());
    assert!(dir.path().join("new_folder").is_dir());
    assert!(!app.rename_popup.is_visible);
}
