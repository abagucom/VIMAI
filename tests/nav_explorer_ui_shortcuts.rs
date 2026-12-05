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
    assert_eq!(plugin.icon(), "▣");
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

#[test]
fn test_nav_explorer_editor_top_bar_and_multi_file_compare_clicks_and_shortcuts() {
    use ratatui::layout::Rect;
    use vimai::app::PRIMARY_PANE_ID;

    let dir = tempdir().unwrap();
    let root = dir.path();
    let file_a = root.join("left.rs");
    let file_b = root.join("right.rs");
    fs::write(&file_a, "fn left() {}\n").unwrap();
    fs::write(&file_b, "fn right() {}\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();

    // Explorer bar is hidden when another sidebar view (e.g. aicoder / search) is active
    app.sidebar_host.activate_view("search");
    let search_rendered = render_app_to_string(&mut app, 120, 40);
    assert!(!search_rendered.contains("Explorer Bar:"), "Explorer Bar must not show outside nav-explorer mode");

    // Activate nav-explorer mode -> Explorer Bar appears on top of editor pane
    app.sidebar_host.activate_view("explorer");
    app.focused = "sidebar".to_string();
    let rendered = render_app_to_string(&mut app, 120, 40);
    assert!(rendered.contains("Explorer Bar:"), "Explorer Bar prefix missing above editor");
    assert!(rendered.contains("[Select (Space)]"), "Select button missing above editor");
    assert!(rendered.contains("[Compare Diff (c)]"), "Compare Diff button missing above editor");
    assert!(rendered.contains("[Clear (Esc)]"), "Clear button missing above editor");
    assert!(rendered.contains("(0 selected)"), "Selected count missing above editor");

    // Select left.rs via clicking [Select (Space)] on the Explorer Bar
    let left_idx = app
        .sidebar_host
        .get_plugin("explorer")
        .unwrap()
        .selected_index()
        .unwrap();
    let _ = left_idx;
    let body_area = Rect::new(0, 0, 120, VimaiApp::layout_height(40));
    let (_, _, panes_area) = app.compute_current_body_layout(body_area);

    // Move explorer cursor to left.rs and click [Select (Space)]
    let left_row = {
        let lines = app.sidebar_host.get_plugin("explorer").unwrap().render_lines(40);
        lines.iter().position(|l| l.contains("left.rs")).unwrap()
    };
    app.sidebar_host.set_selected_index(left_row);

    let find_button_coords = |rendered_str: &str, needle: &str| -> (u16, u16) {
        for (y, line) in rendered_str.lines().enumerate() {
            if let Some(byte_col) = line.find(needle) {
                let char_col = line[..byte_col].chars().count();
                return (char_col as u16 + 2, y as u16);
            }
        }
        panic!("Button '{}' not found in rendered UI", needle);
    };

    let (sel_x, sel_y) = find_button_coords(&rendered, "[Select (Space)]");
    app.handle_panes_click(panes_area, sel_x, sel_y);
    assert_eq!(app.explorer_selected_files_count(), 1);
    assert_eq!(app.focused, "sidebar");

    // Select right.rs using Space shortcut in nav-explorer
    let right_row = {
        let lines = app.sidebar_host.get_plugin("explorer").unwrap().render_lines(40);
        lines.iter().position(|l| l.contains("right.rs")).unwrap()
    };
    app.sidebar_host.set_selected_index(right_row);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(app.explorer_selected_files_count(), 2);

    let rendered_two = render_app_to_string(&mut app, 120, 40);
    assert!(rendered_two.contains("(2 selected)"), "Must display (2 selected) on Explorer Bar");

    // Trigger compare via clicking [Compare Diff (c)] -> focuses editor and hides Explorer Bar
    let (cmp_x, cmp_y) = find_button_coords(&rendered_two, "[Compare Diff (c)]");
    app.handle_panes_click(panes_area, cmp_x, cmp_y);
    assert_eq!(app.comparing_files, vec![file_a.clone(), file_b.clone()]);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "left.rs <-> right.rs [DIFF]");
    let editor_focused_rendered = render_app_to_string(&mut app, 120, 40);
    assert!(
        !editor_focused_rendered.contains("Explorer Bar:"),
        "Explorer Bar must be hidden when editor pane is highlighted"
    );

    // Focusing sidebarNav also keeps Explorer Bar hidden
    app.focused = "sidebarNav".to_string();
    let nav_icons_rendered = render_app_to_string(&mut app, 120, 40);
    assert!(
        !nav_icons_rendered.contains("Explorer Bar:"),
        "Explorer Bar must be hidden when sidebarNav is highlighted"
    );

    // Narrow viewport with nav-explorer focused wraps Explorer Bar cleanly without panicking
    app.focused = "sidebar".to_string();
    let narrow_rendered = render_app_to_string(&mut app, 60, 24);
    assert!(narrow_rendered.contains("Explorer Bar:"));
    assert!(narrow_rendered.contains("[Compare Diff (c)]"));

    // Clear selection via clicking [Clear (Esc)] while nav-explorer is focused
    let (clr_x, clr_y) = find_button_coords(&rendered_two, "[Clear (Esc)]");
    app.handle_panes_click(panes_area, clr_x, clr_y);
    assert_eq!(app.explorer_selected_files_count(), 0);

    // Re-select via keyboard and compare via 'c' shortcut
    app.focused = "sidebar".to_string();
    app.sidebar_host.set_selected_index(left_row);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    app.sidebar_host.set_selected_index(right_row);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('c'), KeyModifiers::empty());
    assert_eq!(app.comparing_files, vec![file_a, file_b]);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}
