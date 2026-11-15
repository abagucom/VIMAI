use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::command_palette::CommandPalettePlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

/// Helper: make test terminal and render full app into a string.
fn render_app_to_string(app: &mut VimaiApp, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn test_nav_command_palette_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("command_palette");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-COMMAND-PALETTE
    assert!(rendered.contains("NAV-COMMAND-PALETTE"), "Must render NAV-COMMAND-PALETTE header");

    // 2. Verify commands are listed in rendered output
    assert!(rendered.contains("Open File"), "Must render Open File command");
    assert!(rendered.contains("Open Dir"), "Must render Open Dir command");
    assert!(rendered.contains("Save Workspace"), "Must render Save Workspace command");
    assert!(rendered.contains("Open Flow"), "Must render Open Flow command");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("command_palette").unwrap();
    assert_eq!(plugin.id(), "command_palette");
    assert_eq!(plugin.label(), "command_palette");
    assert_eq!(plugin.icon(), "⚙️");
}

#[test]
fn test_nav_command_palette_ui_arrow_keys_and_enter_navigation() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(root, &cfg);

    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow Navigation across command items ─────────────────────────
    for expected in 1..plugin.items.len() {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(expected));
    }

    // Down arrow wraps around to 0
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    plugin.selected = plugin.items.len() - 1;
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(plugin.items.len() - 2));

    for _ in 0..30 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(0), "Up arrow clamps at 0");

    // ── 3. Enter Key executes selected commands ───────────────────────────────
    // Item 0: OpenExternalFilePicker
    plugin.selected = 0;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenExternalFilePicker]);

    // Item 1: OpenExternalFolderPicker
    plugin.selected = 1;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenExternalFolderPicker]);

    // Item 5: OpenFolderInNewWindow(None)
    plugin.selected = 5;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenFolderInNewWindow(None)]);

    // Item 6: RenameFile(None)
    plugin.selected = 6;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::RenameFile(None)]);

    // Item 8: CreateFile
    plugin.selected = 8;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::CreateFile]);

    // Item 9: CreateFolder
    plugin.selected = 9;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::CreateFolder]);

    // Item 10: DeleteSelected
    plugin.selected = 10;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::DeleteSelected]);

    // Item 11: RestoreDeleted
    plugin.selected = 11;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::RestoreDeleted]);

    // Last Item: OpenFlowCanvas
    let last_idx = plugin.items.len() - 1;
    plugin.selected = last_idx;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenFlowCanvas]);

    // ── 4. Verify visual indicator > on selected row ──────────────────────────
    plugin.selected = 0;
    let lines = plugin.render_lines(80);
    assert!(lines[0].starts_with("> 1. Open File"));
}

#[test]
fn test_nav_command_palette_ui_shortcuts_typing_and_cursor_clicks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut app = VimaiApp::new(root).unwrap();
    let cfg = Config::default();

    // ── 1. Global Shortcuts Activate Command Palette ──────────────────────────
    // Ctrl+Shift+P
    app.sidebar_host.activate_view("explorer");
    app.handle_key_event(KeyCode::Char('p'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");
    assert_eq!(app.focused, "sidebar");

    // Alt+P
    app.sidebar_host.activate_view("search");
    app.handle_key_event(KeyCode::Char('p'), KeyModifiers::ALT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "command_palette");

    let mut plugin = CommandPalettePlugin::new(root, &cfg);

    // ── 2. Save Workspace Interactive Mode Typing, Enter, and Esc ─────────────
    let save_idx = plugin.items.iter().position(|it| it.id == "save_workspace").unwrap();
    plugin.selected = save_idx;
    // Enter enters typing mode
    let _ = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.save_workspace_input.is_some());

    // Verify rendered input prompt
    let lines = plugin.render_lines(80);
    assert!(lines[0].contains("Workspace name:"));

    // Type workspace name
    for ch in "my_project_v1".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.save_workspace_input.as_deref(), Some("my_project_v1"));

    // Backspace
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.save_workspace_input.as_deref(), Some("my_project_v"));

    // Esc cancels typing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(plugin.save_workspace_input.is_none());

    // ── 3. Cursor Click on Command Rows ───────────────────────────────────────
    let _ = plugin.render_lines(80); // populates row_to_item
    assert_eq!(plugin.handle_click(0, &cfg), vec![SidebarCommand::OpenExternalFilePicker]);
    assert_eq!(plugin.handle_click(1, &cfg), vec![SidebarCommand::OpenExternalFolderPicker]);
    assert_eq!(plugin.handle_click(2, &cfg), vec![SidebarCommand::OpenExternalFolderPicker]);
    assert_eq!(plugin.handle_click(3, &cfg), vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);
    assert_eq!(plugin.handle_click(4, &cfg), vec![SidebarCommand::OpenWorkspacePicker]);
}
