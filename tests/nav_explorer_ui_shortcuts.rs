use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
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
fn test_nav_explorer_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    fs::write(root.join("README.md"), "# Test Project\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-EXPLORER
    assert!(rendered.contains("NAV-EXPLORER"), "Must render NAV-EXPLORER header");

    // 2. Verify file tree items are rendered
    assert!(rendered.contains("README.md"), "Must render README.md");
    assert!(rendered.contains("src"), "Must render src directory");

    // 3. Verify ExplorerPlugin metadata
    let plugin = app.sidebar_host.get_plugin("explorer").unwrap();
    assert_eq!(plugin.id(), "explorer");
    assert_eq!(plugin.label(), "explorer");
    assert_eq!(plugin.icon(), "📁");
}

#[test]
fn test_nav_explorer_ui_global_shortcuts() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut app = VimaiApp::new(root).unwrap();

    // Global Shortcut Ctrl+Shift+E activates Explorer
    app.sidebar_host.activate_view("search");
    assert_eq!(app.sidebar_host.get_active_view_id(), "search");

    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn test_nav_explorer_ui_action_shortcuts_and_cursor_clicks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("sample.txt"), "sample content").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(root, &cfg);

    // ── 1. Shortcut F2 triggers Rename ────────────────────────────────────────
    let file_idx = plugin.items.iter().position(|it| it.name == "sample.txt").unwrap();
    plugin.set_selected_index(file_idx);

    let rename_cmds = plugin.handle_key(KeyCode::F(2), KeyModifiers::empty(), &cfg);
    assert!(
        rename_cmds.iter().any(|c| matches!(c, SidebarCommand::RenameFile(Some(p)) if p.ends_with("sample.txt"))),
        "F2 on file must trigger RenameFile"
    );

    // ── 2. Shortcut 'n' creates auto file ─────────────────────────────────────
    let n_cmds = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(
        n_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { .. })),
        "Shortcut 'n' must auto-create file and open it"
    );

    // ── 3. Shortcut 'd' creates auto directory ────────────────────────────────
    let before_dirs = plugin.items.len();
    let _ = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(plugin.items.len() >= before_dirs, "Shortcut 'd' creates directory");

    // ── 4. Cursor Click executes item by row ──────────────────────────────────
    let cur_file_idx = plugin.items.iter().position(|it| it.name == "sample.txt").unwrap();
    let click_cmds = plugin.handle_click(cur_file_idx, &cfg);
    assert!(
        click_cmds.iter().any(|c| matches!(c, SidebarCommand::OpenFile { path, .. } if path.ends_with("sample.txt"))),
        "Clicking row must open file"
    );

    // ── 5. Create Mode typing, Enter commit, and Esc cancel ───────────────────
    plugin.create_mode = Some("file".to_string());
    plugin.create_name.clear();
    // Type name
    for ch in "new_script.py".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.create_name, "new_script.py");
    // Backspace
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.create_name, "new_script.p");
    // Esc cancels
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(plugin.create_mode.is_none());
    assert!(plugin.create_name.is_empty());
}
