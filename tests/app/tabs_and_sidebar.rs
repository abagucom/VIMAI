use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;
use tempfile::tempdir;
use vimai::app::{TabClickAction, VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::config::Config;
use vimai::plugins::SidebarCommand;

#[test]
fn tab_bar_line_renders_browser_tabs_and_plus() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab();

    let line = app.build_tab_bar_line(4, true);
    let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(rendered.contains("1: TERMINAL"));
    assert!(rendered.contains("* 2: PANE 4"));
    assert!(rendered.contains("[+]"));
}

#[test]
fn tab_click_action_detects_tabs_and_plus() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab();

    let rect = Rect::new(20, 10, 80, 20);
    assert_eq!(app.find_tab_click_action(4, rect, 25), Some(TabClickAction::SelectTab(SECONDARY_PANE_ID)));
    assert_eq!(app.find_tab_click_action(4, rect, 40), Some(TabClickAction::SelectTab(4)));
    assert_eq!(app.find_tab_click_action(4, rect, 50), Some(TabClickAction::NewTab(4)));
}

#[test]
fn cycle_focused_tab_navigates_between_sibling_tabs() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab();
    assert_eq!(app.focused, "4");

    app.cycle_focused_tab(true);
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.cycle_focused_tab(true);
    assert_eq!(app.focused, "4");
    app.cycle_focused_tab(false);
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn close_focused_pane_focuses_sibling_tab() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab();
    assert_eq!(app.focused, "4");

    app.close_focused_pane();
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn status_bar_includes_new_tab_and_reset_layout_with_alt_prefix() {
    let mut cfg = Config::default();
    cfg.shortcuts.base_shortcut = "alt".to_string();

    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(content.contains("New Tab alt+t"));
    assert!(content.contains("Reset Layout alt+r"));
    assert!(!content.contains("Base "));
    assert!(!content.contains("base+"));

    cfg.shortcuts.base_shortcut = "ctrl".to_string();
    let content_forced = VimaiApp::build_status_bar_content(&cfg);
    assert!(content_forced.contains("New Tab alt+t"));
    assert!(!content_forced.contains("Base ctrl"));
    assert!(!content_forced.contains("ctrl+"));
}

#[test]
fn app_command_palette_create_and_delete_operations() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.apply_sidebar_command(SidebarCommand::CreateFolder);
    assert!(dir.path().join("test-1").is_dir());
    app.apply_sidebar_command(SidebarCommand::CreateFolder);
    assert!(dir.path().join("test-2").is_dir());
    app.apply_sidebar_command(SidebarCommand::CreateFile);
    assert!(dir.path().join("test-1.txt").is_file());
    app.apply_sidebar_command(SidebarCommand::CreateFile);
    assert!(dir.path().join("test-2.txt").is_file());
    app.apply_sidebar_command(SidebarCommand::DeleteSelected);
    assert!(!dir.path().join("test-2.txt").exists());
}

#[test]
fn test_sidebar_scroll_and_set_scroll() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let max_scroll = 50;
    assert_eq!(app.sidebar_scroll_offset, 0);

    app.scroll_sidebar(3, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 3);
    app.scroll_sidebar(10, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 13);
    app.scroll_sidebar(-5, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 8);
    app.scroll_sidebar(-20, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 0);
    app.scroll_sidebar(100, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 50);

    app.set_sidebar_scroll(25, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 25);
    app.set_sidebar_scroll(999, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 50);
    app.scroll_sidebar(5, 0);
    assert_eq!(app.sidebar_scroll_offset, 0);
}

#[test]
fn test_sidebar_scrollbar_dragging_flag() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.sidebar_scrollbar_dragging);
    app.sidebar_scrollbar_dragging = true;
    assert!(app.sidebar_scrollbar_dragging);
    app.sidebar_scrollbar_dragging = false;
    assert!(!app.sidebar_scrollbar_dragging);
}

#[test]
fn test_sidebar_max_scroll_calculation() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.sidebar_host.activate_view("aicoder");
    let total = app.get_sidebar_total_lines(40);
    assert!(total > 0);
    assert_eq!(app.get_sidebar_max_scroll(40, total + 10), 0);
    if total > 5 {
        assert_eq!(app.get_sidebar_max_scroll(40, 5), total - 5);
    }
}

#[test]
fn test_toggle_pane_expand_shortcuts_and_layout() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.maximized_pane, None);
    assert!(!app.sidebar_collapsed);

    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(PRIMARY_PANE_ID));
    assert!(app.status_message.as_ref().unwrap().contains("Expanded"));

    let tab_line = app.build_tab_bar_line(PRIMARY_PANE_ID, true);
    let tab_text: String = tab_line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(tab_text.contains("[EXPANDED]"));

    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, None);
    assert!(app.status_message.as_ref().unwrap().contains("Restored"));

    app.focused = SECONDARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(SECONDARY_PANE_ID));

    app.reset_layout();
    assert_eq!(app.maximized_pane, None);
    assert!(!app.sidebar_collapsed);

    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.sidebar_collapsed);
    assert_eq!(app.status_message.as_deref(), Some("Sidebar Collapsed"));

    let body = Rect::new(0, 0, 100, 40);
    let (icons_area, nav_area, panes_area) = app.compute_current_body_layout(body);
    assert_eq!((icons_area.width, nav_area.width, panes_area.width), (0, 0, 100));

    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.sidebar_collapsed);
    assert_eq!(app.status_message.as_deref(), Some("Sidebar Expanded"));
    let (icons_area2, _, panes_area2) = app.compute_current_body_layout(body);
    assert_eq!((icons_area2.width, panes_area2.width), (20, 80));
}

#[test]
fn test_status_bar_and_shortcuts_include_pane_expand() {
    let cfg = Config::default();
    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(content.contains("Expand/Collapse alt+z"));
    let help_lines = VimaiApp::build_shortcut_help_lines(&cfg);
    assert!(help_lines.iter().any(|line| line.contains("toggle expand/collapse pane")));
}

#[test]
fn test_status_bar_always_shows_shortcuts_even_when_status_message_set() {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.status_message = Some("Collapsed Editor/Terminal Pane 3 (Restored Layout)".to_string());

    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut status_bar_line = String::new();
    for x in 0..140 {
        status_bar_line.push_str(buffer[(x, 39)].symbol());
    }

    assert!(status_bar_line.contains("File Search alt+e"));
    assert!(status_bar_line.contains("Split alt+v,h"));
    assert!(status_bar_line.contains("Expand/Collapse alt+z"));
    assert!(!status_bar_line.contains("Base "));
    assert!(!status_bar_line.contains("base+"));
    assert!(!status_bar_line.contains("Collapsed Editor/Terminal Pane 3"));
}
