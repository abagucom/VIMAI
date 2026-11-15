use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::flow_canvas::card::{ExecutionKind, SessionKind};
use vimai::plugins::aicoder::{AiCoderPlugin, AiCoderSection};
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
fn test_nav_aicoder_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("aicoder");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-AICoder
    assert!(rendered.contains("NAV-AICoder"), "Must render NAV-AICoder header");

    // 2. Verify AI Copilot sections are rendered in sidebar
    assert!(rendered.contains("Summarize"), "Must render Summarize section");
    assert!(rendered.contains("Explain"), "Must render Explain section");
    assert!(rendered.contains("Ask"), "Must render Ask section");

    // Wide line rendering check directly on plugin
    let wide = app.sidebar_host.get_plugin("aicoder").unwrap().render_lines(80).join("\n");
    assert!(wide.contains("Add Missing Unit Tests"), "Wide render has Add Missing Unit Tests");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(plugin.id(), "aicoder");
    assert_eq!(plugin.label(), "aicoder");
    assert_eq!(plugin.icon(), "🤖");
}

#[test]
fn test_nav_aicoder_ui_interactive_ask_typing_shortcuts_and_esc() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);
    plugin.active_section = AiCoderSection::Ask;
    plugin.is_editing_ask = true;
    plugin.ask_input.clear();

    // ── 1. Type question ──────────────────────────────────────────────────────
    for ch in "How does the pipeline execute cards?".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.ask_input, "How does the pipeline execute cards?");

    // ── 2. Backspace ──────────────────────────────────────────────────────────
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.ask_input, "How does the pipeline execute cards");

    // ── 3. Esc clears editing mode ────────────────────────────────────────────
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask);
}

#[test]
fn test_nav_aicoder_ui_cursor_clicks_on_menu_sections() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);

    // Render lines to populate row mapping
    let lines = plugin.render_lines(60);
    assert!(!lines.is_empty());

    // Click on Summarize row
    if let Some(row) = lines.iter().position(|l| l.contains("Summarize")) {
        let _ = plugin.handle_click(row, &cfg);
        assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    }

    // Click on Explain row
    if let Some(row) = lines.iter().position(|l| l.contains("Explain")) {
        let _ = plugin.handle_click(row, &cfg);
        assert_eq!(plugin.active_section, AiCoderSection::Explain);
    }

    // Click on Unit Tests row
    if let Some(row) = lines.iter().position(|l| l.contains("Unit Tests") || l.contains("Add Missing Unit Tests")) {
        let _ = plugin.handle_click(row, &cfg);
        assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    }

    // ── Number shortcuts '2', '3', '4', '5' ──────────────────────────────────
    let _ = plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    let _ = plugin.handle_key(KeyCode::Char('3'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);

    let _ = plugin.handle_key(KeyCode::Char('4'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);

    let _ = plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
}

#[test]
fn test_nav_aicoder_ui_double_click_flow_name_renames_flow() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);
    plugin.active_section = AiCoderSection::AddFlow;

    // Create a flow with 1 card so it has a saved flow name in the list
    plugin.custom_flow_workflow.add_card("process data", ExecutionKind::Parallel, SessionKind::Old);
    let flow_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    let lines = plugin.render_lines(60);
    let flow_row = lines.iter().position(|l| l.contains(&flow_name)).expect("Flow row exists");

    // First click: selects the flow row
    let _click1 = plugin.handle_click(flow_row, &cfg);
    assert!(!plugin.is_renaming_flow);

    // Second click immediately at same row: triggers double-click rename mode!
    let click2 = plugin.handle_click(flow_row, &cfg);
    assert!(plugin.is_renaming_flow);
    assert!(click2.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("Renaming flow"))));

    // Rendered lines in rename mode show the Rename Flow prompt
    let rename_lines = plugin.render_lines(60);
    let rename_text = rename_lines.join("\n");
    assert!(rename_text.contains("Rename Flow:"));

    // Type new flow name
    while !plugin.flow_rename_input.is_empty() {
        plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    }
    for ch in "autonomous_agent_flow".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.flow_rename_input, "autonomous_agent_flow");

    // Press <Enter> to confirm and save
    let confirm_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_renaming_flow);
    assert!(confirm_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("autonomous_agent_flow"))));
    assert_eq!(plugin.custom_flow_workflow.canvas.flow_name, "autonomous_agent_flow");

    // Also test double-clicking the flow name row again to enter rename mode and then cancel
    let updated_lines = plugin.render_lines(60);
    let new_flow_row = updated_lines.iter().position(|l| l.contains("autonomous_agent_flow")).expect("New flow row exists");
    plugin.last_click_row = None; // reset click
    let _ = plugin.handle_click(new_flow_row, &cfg);
    assert!(!plugin.is_renaming_flow);
    let _ = plugin.handle_click(new_flow_row, &cfg);
    assert!(plugin.is_renaming_flow);

    // Press <Esc> to cancel
    let esc_cmds = plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_renaming_flow);
    assert!(esc_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("cancelled"))));
}
