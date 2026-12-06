use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn test_navigation_switches_active_section_without_clicking_and_keeps_editing_false() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state: Add Flow
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 1. Navigate down with Down arrow to Summarize (1)
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Generate a Summary
    plugin.execute_by_index(1, &cfg);
    assert!(plugin.response.contains("Summary"));
    assert_eq!(plugin.status, "Summary Generated");

    // 2. Navigate down with Down arrow to Explain (2)
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);
    assert!(!plugin.is_editing_ask);
    assert!(!plugin.is_editing_custom_flow);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Explain view should NOT show the summary response
    let explain_lines = plugin.render_lines(50);
    assert!(explain_lines.iter().any(|l| l.contains("Active Mode: Default Copilot /explain prompt")));
    assert!(!explain_lines.iter().any(|l| l.contains("### Summary")));

    // 3. Navigate down to UnitTests (3)
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // 4. Navigate down to Ask (4) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    // User is NOT in typing mode immediately upon navigation
    assert!(!plugin.is_editing_ask);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Ask view must show "Ask" and "Ask a question...", and NEVER the summary!
    let ask_lines = plugin.render_lines(50);
    assert!(ask_lines.iter().any(|l| l.contains("Ask")));
    assert!(ask_lines.iter().any(|l| l.contains("Ask a question...")));
    assert!(!ask_lines.iter().any(|l| l.contains("### Summary")));

    // 5. Navigate back up to UnitTests (3) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    assert!(!plugin.is_editing_ask);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Navigate back to Ask (4)
    let _cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);

    // 6. Press Enter on Ask to activate typing mode
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Now typing works
    plugin.handle_key(KeyCode::Char('W'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('h'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('y'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('?'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.ask_input, "Why?");

    // 7. Submit question with Enter
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.status, "Answer Generated");
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Exit editing mode with Esc
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask);

    // Now Ask shows the question and answer, still NOT the summary
    let ask_lines3 = plugin.render_lines(50);
    assert!(ask_lines3.iter().any(|l| l.contains("> Why?")));
    assert!(!ask_lines3.iter().any(|l| l.contains("### Summary")));

    // 8. Jump back to top (Home) to Add Flow (0)
    let cmds = plugin.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::OpenCustomFlowCanvas));

    // 9. Navigate down to Summarize (1)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Summarize view STILL shows its summary response!
    let sum_lines = plugin.render_lines(50);
    assert!(sum_lines.iter().any(|l| l.contains("Response:")));
    assert!(sum_lines.iter().any(|l| l.contains("Summary for")));
}

#[test]
fn test_app_navigation_between_ask_and_add_flow_toggles_flow_canvas() {
    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // 1. Activate aicoder in sidebar (defaults to index 0: Add Flow)
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    app.focused = "sidebar".to_string();
    assert!(app.is_flow_canvas_active());
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(0));

    // 2. Navigate down to Summarize (selected 0 -> 1)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert!(!app.is_flow_canvas_active(), "Flow canvas must close when navigating away from Add Flow");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(1));

    // 3. Navigate back UP to Add Flow (selected 1 -> 0)
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert!(app.is_flow_canvas_active(), "Flow canvas must open when navigating to Add Flow");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(0));

    // 4. Navigate down to Ask (selected 0 -> 1 -> 2 -> 3 -> 4)
    for _ in 0..4 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    assert!(!app.is_flow_canvas_active(), "Flow canvas must close when navigating to Ask");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(4));

    // Sidebar rendered lines under Ask must NOT show summary
    let lines = app.sidebar_host.render_active_lines(50);
    assert!(lines.iter().any(|l| l.contains("> [5] Ask*")));
    assert!(lines.iter().any(|l| l.contains("Ask a question...")));
    assert!(!lines.iter().any(|l| l.contains("### Summary for")));

    // 5. Jump back to top (Home) to Add Flow
    app.handle_key_event(KeyCode::Home, KeyModifiers::empty());
    assert!(app.is_flow_canvas_active(), "Flow canvas must open when navigating to Add Flow");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(0));
}
