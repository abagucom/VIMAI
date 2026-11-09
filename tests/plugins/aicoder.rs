use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, ChatMessage, DummyOpenAiClient};
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn aicoder_plugin_metadata() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = AiCoderPlugin::new(dir.path(), &cfg);

    assert_eq!(plugin.id(), "aicoder");
    assert_eq!(plugin.label(), "aicoder");
    assert_eq!(plugin.icon(), "🤖");
    assert_eq!(plugin.command_label(), "AI Coder");
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn aicoder_dummy_openai_client_generates_request_and_copilot_prompts() {
    let client = DummyOpenAiClient::new(Some("gpt-4o".to_string()));
    assert_eq!(client.model, "gpt-4o");

    // Copilot default prompts
    let sum_prompt = AiCoderSection::Summarize.default_copilot_prompt();
    assert!(sum_prompt.contains("summary") && sum_prompt.contains("architecture"));

    let exp_prompt = AiCoderSection::Explain.default_copilot_prompt();
    assert!(exp_prompt.contains("step by step") && exp_prompt.contains("logic flow"));

    let test_prompt = AiCoderSection::UnitTests.default_copilot_prompt();
    assert!(
        test_prompt.contains("comprehensive unit tests")
            && test_prompt.contains("edge cases")
            && test_prompt.contains("without touching source files much")
    );

    let ask_prompt = AiCoderSection::Ask.default_copilot_prompt();
    assert!(ask_prompt.contains("GitHub Copilot") && ask_prompt.contains("Answer the user's question"));

    let add_flow_prompt = AiCoderSection::AddFlow.default_copilot_prompt();
    assert!(add_flow_prompt.contains("flow"));

    // Verify OpenAI ChatCompletionRequest structure
    let req = client.build_request(
        AiCoderSection::Summarize,
        None,
        Some("pub fn hello() -> bool { true }"),
        "lib.rs",
    );
    assert_eq!(req.model, "gpt-4o");
    assert_eq!(req.messages.len(), 2);
    assert_eq!(req.messages[0].role, "system");
    assert_eq!(req.messages[1].role, "user");
    assert!(req.messages[1].content.contains("lib.rs"));
}

#[test]
fn aicoder_session_history_passed_for_same_session_requests() {
    let client = DummyOpenAiClient::new(Some("gpt-4o".to_string()));

    // 1. Initial request in a session (no previous history):
    let req1 = client.build_chat_request(
        AiCoderSection::AddFlow,
        Some("Implement user auth"),
        Some("fn auth() {}"),
        "auth.rs",
        &[],
    );
    assert_eq!(req1.messages.len(), 2);
    assert_eq!(req1.messages[0].role, "system");
    assert_eq!(req1.messages[1].role, "user");
    assert!(req1.messages[1].content.contains("Implement user auth"));

    // 2. Next request in the SAME session:
    // Old requests and responses must be sent in the messages payload!
    let session_history = vec![
        ChatMessage {
            role: "user".to_string(),
            content: "Implement user auth".to_string(),
        },
        ChatMessage {
            role: "assistant".to_string(),
            content: "I have implemented user auth in auth_service.rs.".to_string(),
        },
    ];

    let req2 = client.build_chat_request(
        AiCoderSection::AddFlow,
        Some("Add unit tests for user auth"),
        Some("fn auth() {}"),
        "auth.rs",
        &session_history,
    );
    // 1 system message + 2 history messages + 1 new user message = 4 messages
    assert_eq!(req2.messages.len(), 4);
    assert_eq!(req2.messages[0].role, "system");
    assert_eq!(req2.messages[1].role, "user");
    assert_eq!(req2.messages[1].content, "Implement user auth");
    assert_eq!(req2.messages[2].role, "assistant");
    assert_eq!(req2.messages[2].content, "I have implemented user auth in auth_service.rs.");
    assert_eq!(req2.messages[3].role, "user");
    assert!(req2.messages[3].content.contains("Add unit tests for user auth"));

    // 3. When starting a NEW session, history is reset
    let req_new_session = client.build_chat_request(
        AiCoderSection::AddFlow,
        Some("Verify coding standards"),
        Some("fn auth() {}"),
        "auth.rs",
        &[], // New session resets history
    );
    assert_eq!(req_new_session.messages.len(), 2);
    assert_eq!(req_new_session.messages[0].role, "system");
    assert_eq!(req_new_session.messages[1].role, "user");
}

#[test]
fn aicoder_summarize_section_generates_summary() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("calculator.rs");
    fs::write(&file, "pub fn add(a: i32, b: i32) -> i32 { a + b }\npub fn sub(a: i32, b: i32) -> i32 { a - b }\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Execute Summarize (index 0)
    let cmds = plugin.execute_by_index(0, &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Summary Generated"));
    assert!(plugin.response.contains("Summary for `calculator.rs`"));
    assert!(plugin.response.contains("add()"));
}

#[test]
fn aicoder_explain_section_generates_step_by_step_explanation() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("handler.rs");
    fs::write(&file, "pub fn process_event() -> bool { true }\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Execute Explain (index 1)
    let cmds = plugin.execute_by_index(1, &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Code Explained"));
    assert!(plugin.response.contains("Code Explanation"));
    assert!(plugin.response.contains("Step-by-Step Walkthrough"));
    assert!(plugin.response.contains("process_event()"));
}

#[test]
fn aicoder_missing_unit_tests_section_generates_rust_tests() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("parser.rs");
    fs::write(&file, "pub fn parse_input(s: &str) -> Option<usize> { s.parse().ok() }\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Execute UnitTests (index 2)
    let cmds = plugin.execute_by_index(2, &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Unit Tests Generated"));
    assert!(plugin.response.contains("#[cfg(test)]"));
    assert!(plugin.response.contains("#[test]"));
    assert!(plugin.response.contains("parse_input()"));
}

#[test]
fn aicoder_hotkeys_and_navigation() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    assert_eq!(plugin.selected, 0);

    // Verify 'j' does not navigate
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // Navigate down with Down arrow
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Verify 'k' does not navigate
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Navigate up with Up arrow
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // Hotkey '1' switches to Summarize and executes
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    assert!(plugin.response.contains("Summary for"));

    // Hotkey '2' switches to Explain and executes
    plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);
    assert!(plugin.response.contains("Code Explanation"));

    // Hotkey '3' switches to UnitTests and executes
    plugin.handle_key(KeyCode::Char('3'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    assert!(plugin.response.contains("Generated Unit Tests"));

    // Hotkey '4' switches to Ask
    plugin.handle_key(KeyCode::Char('4'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(plugin.is_editing_ask);

    // Esc exits text editing mode so hotkeys can switch sections
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask);

    // Hotkey '5' switches to Add Flow
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);
}

#[test]
fn aicoder_renders_lines_and_styled_lines() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Execute summarize to populate response
    plugin.execute_by_index(0, &cfg);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("🤖 AI Coder")));
    assert!(lines.iter().any(|l| l.contains("[1] Summarize")));
    assert!(lines.iter().any(|l| l.contains("[2] Explain")));
    assert!(lines.iter().any(|l| l.contains("[3] Add Missing Unit Tests")));
    assert!(lines.iter().any(|l| l.contains("[4] Ask")));
    assert!(lines.iter().any(|l| l.contains("[5] Add Flow")));
    assert!(!lines.iter().any(|l| l.contains("Agent")));
    assert!(lines.iter().any(|l| l.contains("Response:")));

    let styled = plugin.render_styled_lines(40);
    assert!(!styled.is_empty());
}

#[test]
fn aicoder_word_wraps_summary_response_to_width() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Execute summarize (index 0)
    plugin.execute_by_index(0, &cfg);

    // Render with width 40
    let lines = plugin.render_lines(40);
    for line in &lines {
        use unicode_width::UnicodeWidthStr;
        assert!(
            line.width() <= 40,
            "Line exceeds width 40 (width={}): '{}'",
            line.width(),
            line
        );
    }

    // Verify wrapped summary content is present
    assert!(lines.iter().any(|l| l.contains("Overview:")));
    assert!(lines.iter().any(|l| l.contains("Architecture & Key Components:")));
    assert!(lines.iter().any(|l| l.contains("Execution Flow:")));

    let styled = plugin.render_styled_lines(40);
    assert!(!styled.is_empty());
}

#[test]
fn aicoder_wrap_text_line_helper_preserves_indentation() {
    use vimai::plugins::aicoder::wrap_text_line;
    use unicode_width::UnicodeWidthStr;

    // Normal paragraph
    let para = "This module encapsulates the core logic and coordinates subsystem interactions.";
    let wrapped_para = wrap_text_line(para, 40);
    assert!(wrapped_para.len() >= 2);
    for w in &wrapped_para {
        assert!(w.width() <= 40);
    }

    // Bullet point with hanging indent
    let bullet = "• Modular separation of data representation and state management across components.";
    let wrapped_bullet = wrap_text_line(bullet, 40);
    assert!(wrapped_bullet.len() >= 2);
    assert!(wrapped_bullet[0].starts_with("• "));
    assert!(wrapped_bullet[1].starts_with("  "));
    for w in &wrapped_bullet {
        assert!(w.width() <= 40);
    }

    // Numbered item with hanging indent
    let num = "1. Initializes internal state and environment configuration across the system.";
    let wrapped_num = wrap_text_line(num, 40);
    assert!(wrapped_num.len() >= 2);
    assert!(wrapped_num[0].starts_with("1. "));
    assert!(wrapped_num[1].starts_with("   "));
    for w in &wrapped_num {
        assert!(w.width() <= 40);
    }
}

#[test]
fn aicoder_scrolls_down_through_response() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Populate response
    plugin.execute_by_index(0, &cfg);
    assert_eq!(plugin.selected, 0);

    // Scroll down past menu items into response lines
    for _ in 0..10 {
        plugin.scroll_by(1);
    }
    assert!(plugin.selected > 0);

    // Scroll back up
    plugin.scroll_by(-5);
    assert!(plugin.selected <= 10);
}

#[test]
fn aicoder_ask_feature_just_like_copilot() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("database.rs");
    fs::write(&file, "pub struct DatabasePool;\nimpl DatabasePool {\n    pub fn connect(url: &str) -> Self { Self }\n    pub fn query(&self, sql: &str) -> bool { true }\n}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Verify Ask prompt from DummyOpenAiClient
    let ask_prompt = AiCoderSection::Ask.default_copilot_prompt();
    assert!(ask_prompt.contains("GitHub Copilot") && ask_prompt.contains("Answer the user's question"));

    // 1. Hotkey '4' switches to Ask section and enables typing
    plugin.handle_key(KeyCode::Char('4'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(plugin.is_editing_ask);

    // 2. Type question into Ask field
    let question = "How do I connect to the database?";
    for ch in question.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.ask_input, question);

    // 3. Backspace test
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.ask_input, "How do I connect to the database");
    plugin.handle_key(KeyCode::Char('?'), KeyModifiers::empty(), &cfg);

    // 4. Verify lines rendered in Ask mode
    let lines = plugin.render_lines(50);
    assert!(lines.iter().any(|l| l.contains("[4] Ask")));
    assert!(lines.iter().any(|l| l.contains("How do I connect to the database?_")));

    // 5. Press Enter to Ask Copilot
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert_eq!(plugin.status, "Answer Generated");
    assert!(plugin.response.contains("Copilot Answer for `database.rs`"));
    assert!(plugin.response.contains("How do I connect to the database?"));
    assert!(plugin.response.contains("connect()"));

    // 6. Esc exits editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask);

    // 7. Mouse click on row 6 ([4] Ask) executes Ask
    plugin.execute_by_index(0, &cfg); // switch to Summarize
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    plugin.handle_click_at(6, 5, &cfg); // click row 6 ([4] Ask)
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
}

#[test]
fn aicoder_add_flow_pipeline_execution_and_custom_prompt() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("service.rs");
    fs::write(
        &file,
        "pub struct Service;\nimpl Service {\n    pub fn process(&self) -> bool { true }\n}\n",
    )
    .unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Verify AddFlow prompt from DummyOpenAiClient
    let add_flow_prompt = AiCoderSection::AddFlow.default_copilot_prompt();
    assert!(add_flow_prompt.contains("flow"));

    // 1. Hotkey '5' switches to Add Flow section in navigation mode
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // 2. Add two cards via 'n'
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // 3. Edit prompt for selected card
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow);

    let prompt_text = "Implement async telemetry pipeline";
    for ch in prompt_text.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.custom_flow_workflow.prompt_input, prompt_text);

    // Press Enter to confirm card prompt
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    let card = plugin.custom_flow_workflow.canvas.selected_card().unwrap();
    assert_eq!(card.prompt, prompt_text);

    // 4. Run pipeline via 'r'
    let cmds = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Add Flow Pipeline Executed"));
    assert!(!plugin.response.is_empty());
}

#[test]
fn aicoder_add_flow_payload_toggle_prompt_vs_program() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Add card (starts as Prompt by default)
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' to toggle payload to Program
    let cmds = plugin.handle_key(KeyCode::Char('t'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Program"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Program);

    // Press 't' again to toggle back to Prompt
    let cmds2 = plugin.handle_key(KeyCode::Char('t'), KeyModifiers::empty(), &cfg);
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Prompt"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Prompt);
}

#[test]
fn aicoder_add_flow_cron_scheduling_toggle() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow and add a card
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().schedule, None);

    // Press 'C' (Shift+c) to toggle cron schedule
    let cmds = plugin.handle_key(KeyCode::Char('C'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.to_lowercase().contains("scheduled"),
        _ => false,
    }));
    let card = plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap();
    assert!(card.schedule.is_some());
    assert_eq!(card.schedule.as_deref(), Some("*/5 * * * *"));

    // Press 'C' again to disable cron schedule
    let cmds2 = plugin.handle_key(KeyCode::Char('C'), KeyModifiers::empty(), &cfg);
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.to_lowercase().contains("disabled"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().schedule, None);
}

#[test]
fn aicoder_add_flow_rearrange_cards_cleanly() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow and add multiple cards
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    // Press 'a' to rearrange cards cleanly
    let cmds = plugin.handle_key(KeyCode::Char('a'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Rearranged"),
        _ => false,
    }));
}

#[test]
fn aicoder_explain_ask_summarize_preserve_past_requests_and_responses_in_session() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("server.rs");
    fs::write(&file, "pub struct Server;\nimpl Server {\n    pub fn start() {}\n}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Turn 1: Run Summarize
    plugin.execute_by_index(0, &cfg);
    assert_eq!(plugin.chat_history.len(), 1);
    assert_eq!(plugin.chat_history[0].section, AiCoderSection::Summarize);
    let hist1 = plugin.get_session_history();
    assert_eq!(hist1.len(), 2); // 1 user + 1 assistant

    // Turn 2: Run Explain in same session -> passes Turn 1 history
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.chat_history.len(), 2);
    assert_eq!(plugin.chat_history[1].section, AiCoderSection::Explain);
    let hist2 = plugin.get_session_history();
    assert_eq!(hist2.len(), 4); // 2 user + 2 assistant
    assert!(plugin.response.contains("Session Context: Preserving conversation history from 1 prior turn(s)"));

    // Turn 3: Ask a question in same session
    plugin.execute_by_index(3, &cfg);
    plugin.ask_input = "Can you show how to start the server?".to_string();
    plugin.run_active_section();
    assert_eq!(plugin.chat_history.len(), 3);
    assert_eq!(plugin.chat_history[2].section, AiCoderSection::Ask);
    let hist3 = plugin.get_session_history();
    assert_eq!(hist3.len(), 6); // 3 user + 3 assistant
    assert!(plugin.response.contains("Session Context: Preserving conversation history from 2 prior turn(s)"));

    // Turn 4: Follow-up question in same session
    plugin.ask_input = "How do I handle shutdown gracefully?".to_string();
    plugin.run_active_section();
    assert_eq!(plugin.chat_history.len(), 4);
    let hist4 = plugin.get_session_history();
    assert_eq!(hist4.len(), 8);

    // Verify all multi-turn questions are rendered in Ask mode
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("Can you show how to start the server?")));
    assert!(lines.iter().any(|l| l.contains("How do I handle shutdown gracefully?")));

    // Clear session resets context
    plugin.handle_key(KeyCode::Char('l'), KeyModifiers::CONTROL, &cfg);
    assert_eq!(plugin.chat_history.len(), 0);
    assert_eq!(plugin.get_session_history().len(), 0);
}

#[test]
fn aicoder_add_flow_sessions_old_and_new_toggle() {
    use vimai::flow_canvas::card::SessionKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow and add card
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().session_kind, SessionKind::Old);

    // Press 's' to toggle session to New
    let cmds = plugin.handle_key(KeyCode::Char('s'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("New Session"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().session_kind, SessionKind::New);

    // Press 's' again to toggle back to Old
    let _ = plugin.handle_key(KeyCode::Char('s'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().session_kind, SessionKind::Old);
}

#[test]
fn aicoder_add_flow_empty_prompt_and_shortcuts() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow without cards
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Sidebar lines display Blank Canvas and shortcuts guide
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("Add Flow")));
    assert!(lines.iter().any(|l| l.contains("Blank Canvas • 0 Cards")));
    assert!(lines.iter().any(|l| l.contains("Press <n> to create your first card")));
    assert!(lines.iter().any(|l| l.contains("<t>: Toggle payload")));
    assert!(lines.iter().any(|l| l.contains("<C>: Toggle Cron schedule")));
    assert!(lines.iter().any(|l| l.contains("<a>: Rearrange cards cleanly")));
}

#[test]
fn test_navigation_switches_active_section_without_clicking_and_keeps_editing_false() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state: Summarize
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // 1. Generate a Summary first
    plugin.execute_by_index(0, &cfg);
    assert!(plugin.response.contains("Summary"));
    assert_eq!(plugin.status, "Summary Generated");

    // 2. Navigate down with Down arrow to Explain (1)
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);
    assert!(!plugin.is_editing_ask);
    assert!(!plugin.is_editing_custom_flow);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Explain view should NOT show the summary response
    let explain_lines = plugin.render_lines(50);
    assert!(explain_lines.iter().any(|l| l.contains("Active Mode: Default Copilot /explain prompt")));
    assert!(!explain_lines.iter().any(|l| l.contains("### Summary")));

    // 3. Navigate down to UnitTests (2)
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // 4. Navigate down to Ask (3) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    // User is NOT in typing mode immediately upon navigation
    assert!(!plugin.is_editing_ask);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Ask view must show "Ask" and "Ask a question...", and NEVER the summary!
    let ask_lines = plugin.render_lines(50);
    assert!(ask_lines.iter().any(|l| l.contains("Ask")));
    assert!(ask_lines.iter().any(|l| l.contains("Ask a question...")));
    assert!(!ask_lines.iter().any(|l| l.contains("### Summary")));

    // 5. Navigate down to Add Flow (4) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);
    // Add Flow emits OpenCustomFlowCanvas
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::OpenCustomFlowCanvas));

    // 6. Navigate back up to Ask (3) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(!plugin.is_editing_ask);
    // Navigating back to Ask emits CloseFlowCanvas
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Verify Ask still does not show summary
    let ask_lines2 = plugin.render_lines(50);
    assert!(!ask_lines2.iter().any(|l| l.contains("### Summary")));

    // 7. Press Enter on Ask to activate typing mode
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::CloseFlowCanvas));

    // Now typing works
    plugin.handle_key(KeyCode::Char('W'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('h'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('y'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('?'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.ask_input, "Why?");

    // 8. Submit question with Enter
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

    // 9. Jump back to top (Home) to Summarize (0)
    plugin.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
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

    // 1. Activate aicoder in sidebar
    app.sidebar_host.activate_view("aicoder");
    app.focused = "sidebar".to_string();

    // Generate summary
    if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
        let cmds = plugin.execute_by_index(0, &app.config);
        for c in cmds {
            app.apply_sidebar_command(c);
        }
    }
    assert!(!app.is_flow_canvas_active());

    // 2. Navigate down to Add Flow (selected 0 -> 1 -> 2 -> 3 -> 4)
    for _ in 0..4 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }

    // Now in Add Flow: Flow Canvas is active!
    assert!(app.is_flow_canvas_active());
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(4));

    // 3. Navigate UP to Ask (selected 4 -> 3)
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());

    // Flow Canvas MUST be closed when navigating away from Add Flow to Ask!
    assert!(!app.is_flow_canvas_active(), "Flow canvas must close when navigating to Ask");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(3));

    // Sidebar rendered lines under Ask must NOT show summary
    let lines = app.sidebar_host.render_active_lines(50);
    assert!(lines.iter().any(|l| l.contains("> [4] Ask*")));
    assert!(lines.iter().any(|l| l.contains("Ask a question...")));
    assert!(!lines.iter().any(|l| l.contains("### Summary for")));

    // 4. Navigate DOWN back to Add Flow (selected 3 -> 4)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());

    // Flow Canvas MUST be open when navigating to Add Flow!
    assert!(app.is_flow_canvas_active(), "Flow canvas must open when navigating to Add Flow");

    // 5. Navigate UP again to Ask
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert!(!app.is_flow_canvas_active(), "Flow canvas must close when navigating back to Ask");
}

#[test]
fn test_ask_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Ask (0 -> 1 -> 2 -> 3)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(!plugin.is_editing_ask);

    // 2. Press Enter to enter prompt editing mode
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 3);

    // 3. Type a long multi-line prompt
    let line1 = "How can we optimize database pool latency in high concurrency?";
    let line2 = "Also verify graceful handling of connection timeouts and resets.";
    let line3 = "Provide Rust code examples and benchmarks.";

    for ch in line1.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::SHIFT, &cfg); // Shift+Enter newline
    for ch in line2.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::SHIFT, &cfg); // Shift+Enter newline
    for ch in line3.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 3);
    let total_len = plugin.ask_input.chars().count();
    assert_eq!(plugin.ask_cursor, total_len);

    // 4. Press Up arrow repeatedly to navigate up through the long prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_ask, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 3, "Selected item must NOT jump away from Ask");
        assert_eq!(plugin.active_section, AiCoderSection::Ask);
    }
    assert_eq!(plugin.ask_cursor, 0, "Repeated Up must bring cursor to beginning of prompt");

    // 5. Insert text at the start of the prompt
    for ch in "URGENT: ".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert!(plugin.ask_input.starts_with("URGENT: How can we optimize"));

    // 6. Navigate Down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_ask, "Must remain in prompt editing mode on Down arrow");
        assert_eq!(plugin.selected, 3);
        assert_eq!(plugin.active_section, AiCoderSection::Ask);
    }
    assert_eq!(plugin.ask_cursor, plugin.ask_input.chars().count(), "Repeated Down must bring cursor to end of prompt");

    // 7. Test Home, End, Left, Right
    plugin.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 3);

    plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    // 8. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask, "Esc must exit editing mode");
    assert_eq!(plugin.selected, 3, "Must remain on Ask");

    // 9. Now in navigation mode, Up arrow navigates between main sections!
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
}

#[test]
fn test_add_flow_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Add Flow (selected: 4)
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Add a card first
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    // 2. Press Enter to enter prompt editing mode
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 4);

    // 3. Type a long multi-line prompt
    let part1 = "Build an automated audit logging subsystem with encryption.";
    let part2 = "Ensure all file writes are flushed synchronously to disk.";

    for ch in part1.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::ALT, &cfg); // Alt+Enter newline
    for ch in part2.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    assert!(plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 4);

    // 4. Press Up: navigates up through prompt without exiting or jumping to summary
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 4, "Selected item must NOT jump away from Add Flow");
        assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    }
    assert_eq!(plugin.custom_flow_cursor, 0);

    // 5. Press Down: moves down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow);
        assert_eq!(plugin.selected, 4);
    }
    assert_eq!(plugin.custom_flow_cursor, plugin.custom_flow_workflow.prompt_input.chars().count());

    // 6. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 4);

    // 7. Navigation mode active: Up arrow moves back up through sections
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
}

#[test]
fn aicoder_custom_flow_navigation_displays_blank_canvas_without_clicking() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state is Summarize
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Navigating down to [5] Add Flow (selected = 4) via Down arrow
    let mut cmds = Vec::new();
    for _ in 0..4 {
        cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);
    // Navigation alone emits OpenCustomFlowCanvas without requiring a click or enter
    assert!(cmds.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));

    // Blank canvas verification: 0 cards, 0 edges
    let canvas = plugin.custom_flow_canvas().expect("Custom flow canvas must exist");
    assert_eq!(canvas.cards.len(), 0, "Custom flow canvas must start completely blank");
    assert_eq!(canvas.edges.len(), 0, "Custom flow canvas must have 0 edges initially");

    // Rendered lines in sidebar show blank canvas notice and guide
    let rendered = plugin.render_lines(60);
    assert!(rendered.iter().any(|l| l.contains("[5] Add Flow*") || l.contains("[5] Add Flow")));
    assert!(rendered.iter().any(|l| l.contains("Blank Canvas • 0 Cards")));
    assert!(rendered.iter().any(|l| l.contains("Press <n> to create your first card")));
}

#[test]
fn aicoder_custom_flow_card_creation_and_connections() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow via Down arrows
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Press 'n' to create Card 1
    let cmds1 = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(cmds1.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);

    // Press 'n' to create Card 2
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // Press 'n' to create Card 3
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);

    let card1_id = plugin.custom_flow_workflow.canvas.cards[0].id.clone();
    let card2_id = plugin.custom_flow_workflow.canvas.cards[1].id.clone();
    let card3_id = plugin.custom_flow_workflow.canvas.cards[2].id.clone();

    // Connect Card 1 ──► Card 2 sequentially
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card1_id.clone());
    plugin.custom_flow_workflow.connect_sequential(&card1_id, &card2_id);

    let seq_edge = plugin.custom_flow_workflow.canvas.edges.iter()
        .find(|e| e.from_id == card1_id && e.to_id == card2_id)
        .expect("Sequential edge must exist");
    assert_eq!(seq_edge.kind, ExecutionKind::Sequential);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Sequential);

    // Connect Card 1 ══► Card 3 parallely
    plugin.custom_flow_workflow.connect_parallel(&card1_id, &card3_id);

    let par_edge = plugin.custom_flow_workflow.canvas.edges.iter()
        .find(|e| e.from_id == card1_id && e.to_id == card3_id)
        .expect("Parallel edge must exist");
    assert_eq!(par_edge.kind, ExecutionKind::Parallel);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card3_id).unwrap().execution_kind, ExecutionKind::Parallel);

    // Verify session kinds can be toggled per card: Old vs New
    let card2 = plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap();
    assert_eq!(card2.session_kind, SessionKind::Old);

    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card2_id.clone());
    let toggled = plugin.custom_flow_workflow.toggle_selected_session();
    assert_eq!(toggled, Some(SessionKind::New));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().session_kind, SessionKind::New);

    let toggled_back = plugin.custom_flow_workflow.toggle_selected_session();
    assert_eq!(toggled_back, Some(SessionKind::Old));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().session_kind, SessionKind::Old);
}

#[test]
fn aicoder_custom_flow_prompt_editing_and_arrow_keys_navigation() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Add Flow and add a card
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert!(!plugin.is_editing_custom_flow);

    // 2. Press Enter to enter prompt editing mode for selected card
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow, "Enter must activate custom flow prompt editing mode");

    // 3. Type multi-line prompt
    let line1 = "Refactor payment processing pipeline.";
    let line2 = "Add idempotency keys and retry logic.";

    for ch in line1.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::ALT, &cfg); // newline
    for ch in line2.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    assert!(plugin.is_editing_custom_flow);
    assert!(plugin.custom_flow_workflow.prompt_input.contains("Refactor payment"));
    assert!(plugin.custom_flow_workflow.prompt_input.contains("retry logic"));

    // 4. Arrow keys Up and Down move within prompt without exiting or jumping to other sections
    for _ in 0..5 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Up arrow must remain in prompt editing mode");
        assert_eq!(plugin.selected, 4, "Selected section must stay on Add Flow");
    }

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Down arrow must remain in prompt editing mode");
        assert_eq!(plugin.selected, 4);
    }

    // 5. Press Esc to exit prompt editing mode back to navigation
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 4);

    // Prompt was synced to selected card
    let card = plugin.custom_flow_workflow.canvas.selected_card().unwrap();
    assert!(card.prompt.contains("Refactor payment"));
}

#[test]
fn aicoder_custom_flow_sessions_old_preserves_history_and_new_runs_parallel_fresh() {
    let client = DummyOpenAiClient::new(Some("gpt-4o".to_string()));

    let prior_turns = vec![
        ChatMessage {
            role: "user".to_string(),
            content: "Step 1: Set up database schema".to_string(),
        },
        ChatMessage {
            role: "assistant".to_string(),
            content: "Database schema generated successfully.".to_string(),
        },
    ];

    // Card with SessionKind::Old -> sends message to same old session (includes prior turns)
    let prompt_old = "Step 2: Add foreign key constraints";
    let req_old = client.build_chat_request(
        AiCoderSection::AddFlow,
        Some(prompt_old),
        Some("// schema.sql"),
        "schema.sql",
        &prior_turns,
    );
    // 1 system message + 2 prior turns + 1 new prompt = 4 messages
    assert_eq!(req_old.messages.len(), 4);
    assert!(req_old.messages[1].content.contains("Step 1"));
    assert!(req_old.messages[3].content.contains("Step 2"));

    // Card with SessionKind::New -> sends message to a new parallel session (independent fresh context)
    let prompt_new = "Independent parallel worker: generate mock benchmarks";
    let req_new = client.build_chat_request(
        AiCoderSection::AddFlow,
        Some(prompt_new),
        Some("// schema.sql"),
        "schema.sql",
        &[], // Fresh session context
    );
    // 1 system message + 1 new prompt = 2 messages
    assert_eq!(req_new.messages.len(), 2);
    assert!(!req_new.messages.iter().any(|m| m.content.contains("Step 1")));
    assert!(req_new.messages[1].content.contains("Independent parallel worker"));
}

#[test]
fn aicoder_custom_flow_disconnect_runs_in_parallel_until_connected() {
    use vimai::flow_canvas::card::{CardStatus, ExecutionKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Add Flow
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 2. Create Card 1 and Card 2
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    let card1_id = plugin.custom_flow_workflow.canvas.cards[0].id.clone();
    let card2_id = plugin.custom_flow_workflow.canvas.cards[1].id.clone();

    // Both cards start disconnected -> both must have ExecutionKind::Parallel
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Parallel);

    // 3. While disconnected, when pipeline ticks, both run in parallel!
    plugin.custom_flow_workflow.canvas.start_pipeline();
    assert!(plugin.custom_flow_workflow.canvas.is_running);
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Running { .. }));

    // Finish pipeline
    while plugin.custom_flow_workflow.canvas.is_running {
        plugin.custom_flow_workflow.canvas.tick();
    }
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Complete);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Complete);

    // 4. Reset statuses to pending, then connect Card 1 ──► Card 2 sequentially
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.connect_sequential(&card1_id, &card2_id);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Sequential);
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 1);

    // When connected sequentially, Card 2 waits for Card 1 (Card 1 is Running, Card 2 is Pending)
    plugin.custom_flow_workflow.canvas.start_pipeline();
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Pending);

    // Finish pipeline
    while plugin.custom_flow_workflow.canvas.is_running {
        plugin.custom_flow_workflow.canvas.tick();
    }

    // 5. Now disconnect Card 1 from its right-side nodes (Card 2)!
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card1_id.clone());

    // Disconnect via hotkey 'd'
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Disconnected right-side nodes"),
        _ => false,
    }));

    // Verify edges severed and Card 2 reverted to Parallel
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 0);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Parallel);

    // 6. Ticking DAG again confirms both run in parallel!
    plugin.custom_flow_workflow.canvas.start_pipeline();
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Running { .. }));
}

#[test]
fn aicoder_add_flow_condition_node_python_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 1. Add Condition Card with Python snippet (Evaluating to TRUE)
    let cond1_id = plugin.custom_flow_workflow.add_condition_card("print('Condition verified: PASS')", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap().card_kind, CardKind::Condition);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap().payload_kind, CardPayloadKind::Python);

    // 2. Add Condition Card with Prompt
    let cond2_id = plugin.custom_flow_workflow.add_condition_card("Verify code passes tests", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap().card_kind, CardKind::Condition);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap().payload_kind, CardPayloadKind::Prompt);

    // Run pipeline
    let cmds = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());

    let card1 = plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap();
    assert_eq!(card1.status, CardStatus::Complete);
    assert!(card1.response.contains("Condition Evaluation"));
    assert!(card1.response.contains("Python Snippet"));
    assert!(card1.response.contains("[TRUE / PASSED]"));

    let card2 = plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap();
    assert_eq!(card2.status, CardStatus::Complete);
    assert!(card2.response.contains("Condition Evaluation"));
    assert!(card2.response.contains("Prompt Evaluation"));
}

#[test]
fn aicoder_add_flow_loop_node_python_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);

    // 1. Add Loop Card with Python snippet
    let loop1_id = plugin.custom_flow_workflow.add_loop_card("for i in range(3): print(f'Step {i}')", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap().card_kind, CardKind::Loop);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap().payload_kind, CardPayloadKind::Python);

    // 2. Add Loop Card with Prompt
    let loop2_id = plugin.custom_flow_workflow.add_loop_card("Iterate over unit test edge cases", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap().card_kind, CardKind::Loop);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap().payload_kind, CardPayloadKind::Prompt);

    // Run pipeline
    let cmds = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());

    let card1 = plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap();
    assert_eq!(card1.status, CardStatus::Complete);
    assert!(card1.response.contains("Loop Execution"));
    assert!(card1.response.contains("Python Snippet"));
    assert_eq!(card1.summary, "Loop Completed");

    let card2 = plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap();
    assert_eq!(card2.status, CardStatus::Complete);
    assert!(card2.response.contains("Loop Execution"));
    assert!(card2.response.contains("Prompt Iteration"));
    assert_eq!(card2.summary, "Loop Completed");
}

#[test]
fn aicoder_add_flow_shortcuts_for_loop_and_condition_and_kind() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);

    // Press 'o' to add / set Condition card
    let cmds_o = plugin.handle_key(KeyCode::Char('o'), KeyModifiers::empty(), &cfg);
    assert!(cmds_o.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Condition"),
        _ => false,
    }));
    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Condition);

    // Press 't' to toggle payload of Condition node (Prompt -> Python)
    let cmds_t1 = plugin.handle_key(KeyCode::Char('t'), KeyModifiers::empty(), &cfg);
    assert!(cmds_t1.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Python"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Python);

    // Press 'l' to change card to Loop
    let cmds_l = plugin.handle_key(KeyCode::Char('l'), KeyModifiers::empty(), &cfg);
    assert!(cmds_l.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loop"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Loop);

    // Press 'k' to cycle kind (Loop -> Task)
    let cmds_k = plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert!(cmds_k.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Task"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Task);

    // Press 'k' again (Task -> Condition)
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Condition);
}

#[test]
fn aicoder_flow_autosaves_to_json_file_with_utc_timestamp_and_visible_on_left_side() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Add a condition card and a loop card
    let cond_id = plugin.custom_flow_workflow.add_condition_card("print('Condition: PASS')", CardPayloadKind::Python);
    let loop_id = plugin.custom_flow_workflow.add_loop_card("for i in range(2): print(i)", CardPayloadKind::Python);
    plugin.custom_flow_workflow.connect_sequential(&cond_id, &loop_id);

    // Flows directory must exist and contain at least one json file starting with flow_
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.exists(), "flows/ directory should have been created by autosave");

    let entries: Vec<_> = std::fs::read_dir(&flows_dir)
        .unwrap()
        .flatten()
        .collect();
    assert!(!entries.is_empty(), "Flow json file should be autosaved");

    let flow_file = entries.iter().find(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        name.starts_with("flow_") && name.ends_with(".json")
    }).expect("Should find flow_<utc_timestamp>.json");

    let content = std::fs::read_to_string(flow_file.path()).unwrap();
    let flow_data: SavedFlowData = serde_json::from_str(&content).expect("Should deserialize flow JSON");
    assert_eq!(flow_data.cards.len(), 2);
    assert_eq!(flow_data.edges.len(), 1);
    assert_eq!(flow_data.cards[0].card_kind, CardKind::Condition);
    assert_eq!(flow_data.cards[1].card_kind, CardKind::Loop);
    assert!(!flow_data.created_at_utc.is_empty());
    assert!(!flow_data.updated_at_utc.is_empty());

    // Verify left-side rendering contains the filename and Saved Flows section
    let fname = flow_file.file_name().to_string_lossy().to_string();
    let lines = plugin.custom_flow_workflow.render_lines(40, false, 0);
    let full_text = lines.join("\n");
    assert!(full_text.contains(&fname), "Left side lines should contain active flow filename");
    assert!(full_text.contains("Saved Flows (flows/):"), "Left side lines should contain Saved Flows section");
    assert!(full_text.contains("●"), "Active flow should have ● indicator");

    // Also verify styled lines
    let styled_lines = plugin.custom_flow_workflow.render_styled_lines(40, false, 0);
    let styled_text: String = styled_lines.iter().map(|l| format!("{:?}", l)).collect::<Vec<_>>().join("\n");
    assert!(styled_text.contains(&fname), "Left side styled lines should contain active flow filename");
    assert!(styled_text.contains("Saved Flows (flows/):"), "Left side styled lines should contain Saved Flows section");
}

#[test]
fn aicoder_multiple_flows_new_and_cycle_and_click_switching() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);

    // 1. First flow: add 1 card
    plugin.custom_flow_workflow.add_condition_card("cond 1", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Sleep a tiny bit to ensure distinct timestamp if needed
    std::thread::sleep(std::time::Duration::from_millis(50));

    // 2. Press 'N' to start a new flow
    let cmds_new = plugin.handle_key(KeyCode::Char('N'), KeyModifiers::empty(), &cfg);
    assert!(cmds_new.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Add 2 cards to second flow
    plugin.custom_flow_workflow.add_loop_card("loop 1", CardPayloadKind::Python);
    plugin.custom_flow_workflow.add_loop_card("loop 2", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // Verify both files exist in flows/
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists());
    assert!(flows_dir.join(&flow2_name).exists());

    // Both flows should be visible in render_lines
    let lines = plugin.custom_flow_workflow.render_lines(40, false, 0);
    let text = lines.join("\n");
    assert!(text.contains(&flow1_name));
    assert!(text.contains(&flow2_name));

    // 3. Press 'F' to cycle flow back to flow1
    let cmds_cycle = plugin.handle_key(KeyCode::Char('F'), KeyModifiers::empty(), &cfg);
    assert!(cmds_cycle.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Switched to flow"),
        _ => false,
    }));
    // Flow 1 had 1 card
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);

    // 4. Test clicking on the flow2 line to switch directly
    let rendered_for_click = plugin.render_lines(40);
    let flow2_row = rendered_for_click.iter().position(|l| l.contains(&flow2_name)).expect("Should find flow2 in rendered lines");
    let click_cmds = plugin.handle_click_at(flow2_row, 0, &cfg);
    assert!(click_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loaded flow") && msg.contains(&flow2_name),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);
}

#[test]
fn aicoder_flow_autosaves_on_prompt_edit_and_pipeline_execution() {
    use vimai::flow_canvas::card::{CardPayloadKind, CardStatus};
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);

    // Add card
    let _card_id = plugin.custom_flow_workflow.add_condition_card("initial prompt", CardPayloadKind::Python);
    let fname = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    let file_path = dir.path().join("flows").join(&fname);

    // Edit prompt via input field
    plugin.custom_flow_workflow.prompt_input = "print('updated code: true')".to_string();
    plugin.custom_flow_workflow.sync_prompt_to_selected();

    // Verify file on disk has updated prompt
    let content = std::fs::read_to_string(&file_path).unwrap();
    let data: SavedFlowData = serde_json::from_str(&content).unwrap();
    assert_eq!(data.cards[0].prompt, "print('updated code: true')");

    // Execute pipeline
    plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);

    // Verify file on disk has updated status and output
    let content2 = std::fs::read_to_string(&file_path).unwrap();
    let data2: SavedFlowData = serde_json::from_str(&content2).unwrap();
    assert_eq!(data2.cards[0].status, CardStatus::Complete);
    assert!(data2.cards[0].response.contains("Condition Evaluation"));
}

#[test]
fn aicoder_add_flow_button_creates_multiple_flows_on_multiple_clicks() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial click on [5] Add Flow switches to Add Flow
    let rendered1 = plugin.render_lines(40);
    let row5 = rendered1.iter().position(|l| l.contains("[5] Add Flow")).unwrap();
    let cmds1 = plugin.handle_click_at(row5, 0, &cfg);
    assert!(cmds1.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Flow 1: Add a card
    plugin.custom_flow_workflow.add_condition_card("flow 1 condition", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Second click on [5] Add Flow button MUST create a second flow!
    let rendered2 = plugin.render_lines(40);
    let row5_second = rendered2.iter().position(|l| l.contains("[5] Add Flow")).unwrap();
    let cmds2 = plugin.handle_click_at(row5_second, 0, &cfg);
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name, "Second click should produce a distinct second flow filename");
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0, "Second flow starts with blank canvas");

    // Flow 2: Add two cards
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Python);
    plugin.custom_flow_workflow.add_condition_card("flow 2 cond", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // Third click on [5] Add Flow button MUST create a third flow!
    let rendered3 = plugin.render_lines(40);
    let row5_third = rendered3.iter().position(|l| l.contains("[5] Add Flow")).unwrap();
    let cmds3 = plugin.handle_click_at(row5_third, 0, &cfg);
    assert!(cmds3.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow3_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow2_name, flow3_name);
    assert_ne!(flow1_name, flow3_name);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Verify all 3 flow files exist in flows/ directory
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists(), "Flow 1 file exists");
    assert!(flows_dir.join(&flow2_name).exists(), "Flow 2 file exists");
    assert!(flows_dir.join(&flow3_name).exists(), "Flow 3 file exists");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);
}

#[test]
fn aicoder_add_flow_explicit_option_buttons_create_and_switch_flows() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);

    // Add card to first flow
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Click on explicit option "[+ Add Flow]" in the sidebar
    let rendered = plugin.render_lines(40);
    let add_flow_btn_row = rendered.iter().position(|l| l.contains("[+ Add Flow]")).expect("Should find [+ Add Flow] option button");
    let click_cmds = plugin.handle_click_at(add_flow_btn_row, 0, &cfg);
    assert!(click_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name);

    // Add card to flow 2
    plugin.custom_flow_workflow.add_loop_card("loop b", CardPayloadKind::Python);

    // Click on explicit option "[⟳ Switch Flow]" at col 18
    let rendered2 = plugin.render_lines(40);
    let switch_btn_row = rendered2.iter().position(|l| l.contains("[⟳ Switch Flow]")).expect("Should find [⟳ Switch Flow] option button");
    let switch_cmds = plugin.handle_click_at(switch_btn_row, 18, &cfg);
    assert!(switch_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Switched to flow"),
        _ => false,
    }));
}




