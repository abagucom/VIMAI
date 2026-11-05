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
        plugin.execute_by_index(5, &cfg),
        vec![SidebarCommand::OpenFolderInNewWindow(None)]
    );
}

#[test]
fn command_palette_execute_rename_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(6, &cfg),
        vec![SidebarCommand::RenameFile(None)]
    );
}

#[test]
fn command_palette_execute_rename_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(7, &cfg),
        vec![SidebarCommand::RenameFolder(None)]
    );
}

#[test]
fn command_palette_execute_create_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(8, &cfg),
        vec![SidebarCommand::CreateFile]
    );
}

#[test]
fn command_palette_execute_create_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(9, &cfg),
        vec![SidebarCommand::CreateFolder]
    );
}

#[test]
fn command_palette_execute_delete_selected() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(10, &cfg),
        vec![SidebarCommand::DeleteSelected]
    );
}

#[test]
fn command_palette_execute_restore_deleted() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(11, &cfg),
        vec![SidebarCommand::RestoreDeleted]
    );
}

#[test]
fn command_palette_render_lines_count() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 17);
}

#[test]
fn command_palette_render_lines_content() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(lines[0].contains("Open File"));
    assert!(lines[5].contains("Open New Window"));
    assert!(lines[6].contains("Rename File"));
    assert!(lines[7].contains("Rename Folder"));
    assert!(lines[13].contains("Accessibility Help"));
    assert!(lines[14].contains("Toggle Accessibility Mode"));
    assert!(lines[15].contains("Toggle High Contrast"));
    assert!(lines[16].contains("Toggle Screen Reader Mode"));
}

#[test]
fn command_palette_execute_accessibility_commands() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(13, &cfg),
        vec![SidebarCommand::ShowAccessibilityHelp]
    );
    assert_eq!(
        plugin.execute_by_index(14, &cfg),
        vec![SidebarCommand::ToggleAccessibility]
    );
    assert_eq!(
        plugin.execute_by_index(15, &cfg),
        vec![SidebarCommand::ToggleHighContrast]
    );
    assert_eq!(
        plugin.execute_by_index(16, &cfg),
        vec![SidebarCommand::ToggleScreenReader]
    );
}

