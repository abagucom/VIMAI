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

    // Execute Summarize (index 1)
    let cmds = plugin.execute_by_index(1, &cfg);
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

    // Execute Explain (index 2)
    let cmds = plugin.execute_by_index(2, &cfg);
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

    // Execute UnitTests (index 3)
    let cmds = plugin.execute_by_index(3, &cfg);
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

    // Hotkey '1' switches to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Hotkey '2' switches to Summarize and executes
    plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    assert!(plugin.response.contains("Summary for"));

    // Hotkey '3' switches to Explain and executes
    plugin.handle_key(KeyCode::Char('3'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);
    assert!(plugin.response.contains("Code Explanation"));

    // Hotkey '4' switches to UnitTests and executes
    plugin.handle_key(KeyCode::Char('4'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);
    assert!(plugin.response.contains("Generated Unit Tests"));

    // Hotkey '5' switches to Ask
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(plugin.is_editing_ask);

    // Esc exits text editing mode so hotkeys can switch sections
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask);
}

#[test]
fn aicoder_renders_lines_and_styled_lines() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Execute summarize to populate response
    plugin.execute_by_index(1, &cfg);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("🤖 AI Coder")));
    assert!(lines.iter().any(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")));
    assert!(lines.iter().any(|l| l.contains("[2] Summarize")));
    assert!(lines.iter().any(|l| l.contains("[3] Explain")));
    assert!(lines.iter().any(|l| l.contains("[4] Add Missing Unit Tests")));
    assert!(lines.iter().any(|l| l.contains("[5] Ask")));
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

    // Execute summarize (index 1)
    plugin.execute_by_index(1, &cfg);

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
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.selected, 1);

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

    // 1. Hotkey '5' switches to Ask section and enables typing
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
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
    assert!(lines.iter().any(|l| l.contains("[5] Ask")));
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

    // 7. Mouse click on [5] Ask executes Ask
    plugin.execute_by_index(plugin.index_for_section(AiCoderSection::Summarize), &cfg); // switch to Summarize
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    let ask_row = plugin.render_lines(40).iter().position(|l| l.contains("[5] Ask")).unwrap();
    plugin.handle_click_at(ask_row, 5, &cfg); // click [5] Ask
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

    // 1. Hotkey '1' switches to Add Flow section in navigation mode
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // 2. Add two cards via 'n'
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // 3. Edit prompt for selected card
    plugin.handle_key(KeyCode::Char('e'), KeyModifiers::empty(), &cfg);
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
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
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
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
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
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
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
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.chat_history.len(), 1);
    assert_eq!(plugin.chat_history[0].section, AiCoderSection::Summarize);
    let hist1 = plugin.get_session_history();
    assert_eq!(hist1.len(), 2); // 1 user + 1 assistant

    // Turn 2: Run Explain in same session -> passes Turn 1 history
    plugin.execute_by_index(2, &cfg);
    assert_eq!(plugin.chat_history.len(), 2);
    assert_eq!(plugin.chat_history[1].section, AiCoderSection::Explain);
    let hist2 = plugin.get_session_history();
    assert_eq!(hist2.len(), 4); // 2 user + 2 assistant
    assert!(plugin.response.contains("Session Context: Preserving conversation history from 1 prior turn(s)"));

    // Turn 3: Ask a question in same session
    plugin.execute_by_index(4, &cfg);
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
fn aicoder_add_flow_linked_cards_share_session_and_independent_cards_isolate() {
    use vimai::flow_canvas::card::ExecutionKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    let openai = DummyOpenAiClient::new(None);

    // Seed sidebar Summarize chat history; flow cards must remain isolated from it.
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.chat_history.len(), 1);

    // Build sequential chain c1 -> c2 -> c3 plus an independent card ind
    let c1 = plugin.custom_flow_workflow.add_card("Step 1: Inspect", ExecutionKind::Parallel);
    let c2 = plugin.custom_flow_workflow.add_card("Step 2: Plan", ExecutionKind::Parallel);
    let c3 = plugin.custom_flow_workflow.add_card("Step 3: Implement", ExecutionKind::Parallel);
    let ind = plugin.custom_flow_workflow.add_card("Independent Worker", ExecutionKind::Parallel);
    plugin.custom_flow_workflow.connect(&c1, &c2);
    plugin.custom_flow_workflow.connect(&c2, &c3);

    plugin.custom_flow_workflow.execute_pipeline(&openai, None);

    let r1 = &plugin.custom_flow_workflow.canvas.get_card(&c1).unwrap().response;
    let r2 = &plugin.custom_flow_workflow.canvas.get_card(&c2).unwrap().response;
    let r3 = &plugin.custom_flow_workflow.canvas.get_card(&c3).unwrap().response;
    let r_ind = &plugin.custom_flow_workflow.canvas.get_card(&ind).unwrap().response;

    assert!(r1.contains("Session Type: Independent Session"));
    assert!(r2.contains("1 prior turn(s)") && r2.contains("Shared Linked Session"));
    assert!(r3.contains("2 prior turn(s)") && r3.contains("Shared Linked Session"));
    assert!(r_ind.contains("Session Type: Independent Session"));

    // Unlink c2 -> c3 so c3 runs in its own independent session next run
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(c2.clone());
    plugin.custom_flow_workflow.disconnect_selected();
    plugin.custom_flow_workflow.execute_pipeline(&openai, None);

    let r2_after = &plugin.custom_flow_workflow.canvas.get_card(&c2).unwrap().response;
    let r3_after = &plugin.custom_flow_workflow.canvas.get_card(&c3).unwrap().response;
    assert!(r2_after.contains("1 prior turn(s)") && r2_after.contains("Shared Linked Session"));
    assert!(r3_after.contains("Session Type: Independent Session"));
}

#[test]
fn aicoder_add_flow_empty_prompt_and_shortcuts() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Add Flow without cards
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Sidebar lines display Blank Canvas without duplicate shortcuts guide (which are in the canvas bottom bar)
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("Flow")));
    assert!(lines.iter().any(|l| l.contains("Blank Canvas • 0 Cards")));
    assert!(lines.iter().any(|l| l.contains("[1] Flow")));
    assert!(!lines.iter().any(|l| l.contains("Shortcuts Guide:")));
    assert!(!lines.iter().any(|l| l.contains("<t>: Toggle payload")));
}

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

#[test]
fn test_ask_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Ask (0 -> 1 -> 2 -> 3 -> 4)
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(!plugin.is_editing_ask);

    // 2. Press Enter to enter prompt editing mode
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 4);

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
    assert_eq!(plugin.selected, 4);
    let total_len = plugin.ask_input.chars().count();
    assert_eq!(plugin.ask_cursor, total_len);

    // 4. Press Up arrow repeatedly to navigate up through the long prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_ask, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 4, "Selected item must NOT jump away from Ask");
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
        assert_eq!(plugin.selected, 4);
        assert_eq!(plugin.active_section, AiCoderSection::Ask);
    }
    assert_eq!(plugin.ask_cursor, plugin.ask_input.chars().count(), "Repeated Down must bring cursor to end of prompt");

    // 7. Test Home, End, Left, Right
    plugin.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 4);

    plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    // 8. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask, "Esc must exit editing mode");
    assert_eq!(plugin.selected, 4, "Must remain on Ask");

    // 9. Now in navigation mode, Up arrow navigates between main sections!
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
}

#[test]
fn test_add_flow_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Initial state is Add Flow (selected: 0)
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Add a card first
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    // 2. Press 'e' to enter prompt editing mode
    plugin.handle_key(KeyCode::Char('e'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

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
    assert_eq!(plugin.selected, 0);

    // 4. Press Up: navigates up through prompt without exiting or jumping to summary
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 0, "Selected item must NOT jump away from Add Flow");
        assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    }
    assert_eq!(plugin.custom_flow_cursor, 0);

    // 5. Press Down: moves down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow);
        assert_eq!(plugin.selected, 0);
    }
    assert_eq!(plugin.custom_flow_cursor, plugin.custom_flow_workflow.prompt_input.chars().count());

    // 6. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

    // 7. Navigation mode active: Down arrow moves down to [+ Flow], then saved flow, then to Summarize
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
}

#[test]
fn aicoder_custom_flow_navigation_displays_blank_canvas_without_clicking() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state is Add Flow
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Blank canvas verification: 0 cards, 0 edges
    let canvas = plugin.custom_flow_canvas().expect("Custom flow canvas must exist");
    assert_eq!(canvas.cards.len(), 0, "Custom flow canvas must start completely blank");
    assert_eq!(canvas.edges.len(), 0, "Custom flow canvas must have 0 edges initially");

    // Navigating down to [2] Summarize (selected = 1) via Down arrow
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    assert!(cmds.iter().any(|c| matches!(c, SidebarCommand::CloseFlowCanvas)));

    // Navigating back up to [1] Add Flow via Up arrow
    let cmds2 = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(cmds2.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));

    // Rendered lines in sidebar show blank canvas notice and saved flows
    let rendered = plugin.render_lines(60);
    assert!(rendered.iter().any(|l| l.contains("[1] Flow*") || l.contains("[1] Flow") || l.contains("[1] Add Flow")));
    assert!(rendered.iter().any(|l| l.contains("Blank Canvas • 0 Cards")));
    assert!(rendered.iter().any(|l| l.contains("[+ Flow]") || l.contains("[+ Add Flow]")));
}

#[test]
fn aicoder_custom_flow_card_creation_and_connections() {
    use vimai::flow_canvas::card::ExecutionKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Starts on Add Flow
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

    // Connect Card 1 ──► Card 2: sole child of Card 1 -> Sequential
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card1_id.clone());
    plugin.custom_flow_workflow.connect(&card1_id, &card2_id);

    let seq_edge = plugin.custom_flow_workflow.canvas.edges.iter()
        .find(|e| e.from_id == card1_id && e.to_id == card2_id)
        .expect("Edge must exist");
    assert_eq!(seq_edge.kind, ExecutionKind::Sequential);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Sequential);

    // Connect Card 1 ──► Card 3: now both Card 2 and Card 3 share the same parent (Card 1) -> both become Parallel!
    plugin.custom_flow_workflow.connect(&card1_id, &card3_id);

    let par_edge = plugin.custom_flow_workflow.canvas.edges.iter()
        .find(|e| e.from_id == card1_id && e.to_id == card3_id)
        .expect("Parallel edge must exist");
    assert_eq!(par_edge.kind, ExecutionKind::Parallel);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card3_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Parallel);
}

#[test]
fn aicoder_custom_flow_prompt_editing_and_arrow_keys_navigation() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Initial state is Add Flow
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert_eq!(plugin.selected, 0);
    assert!(!plugin.is_editing_custom_flow);

    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert!(!plugin.is_editing_custom_flow);

    // 2. Press 'e' to enter prompt editing mode for selected card
    plugin.handle_key(KeyCode::Char('e'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow, "'e' must activate custom flow prompt editing mode");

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
        assert_eq!(plugin.selected, 0, "Selected section must stay on Add Flow");
    }

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Down arrow must remain in prompt editing mode");
        assert_eq!(plugin.selected, 0);
    }

    // 5. Press Esc to exit prompt editing mode back to navigation
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

    // Prompt was synced to selected card
    let card = plugin.custom_flow_workflow.canvas.selected_card().unwrap();
    assert!(card.prompt.contains("Refactor payment"));
}

#[test]
fn aicoder_custom_flow_topological_session_fan_out_and_fan_in() {
    use vimai::flow_canvas::card::ExecutionKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    let openai = DummyOpenAiClient::new(Some("gpt-4o".to_string()));

    // Create join and branches before root to verify topological execution order handles non-creation order
    let join = plugin.custom_flow_workflow.add_card("Join Step", ExecutionKind::Parallel);
    let branch_b = plugin.custom_flow_workflow.add_card("Branch B", ExecutionKind::Parallel);
    let branch_a = plugin.custom_flow_workflow.add_card("Branch A", ExecutionKind::Parallel);
    let root = plugin.custom_flow_workflow.add_card("Root Step", ExecutionKind::Parallel);

    plugin.custom_flow_workflow.connect(&root, &branch_a);
    plugin.custom_flow_workflow.connect(&root, &branch_b);
    plugin.custom_flow_workflow.connect(&branch_a, &join);
    plugin.custom_flow_workflow.connect(&branch_b, &join);

    plugin.custom_flow_workflow.execute_pipeline(&openai, None);

    let r_root = &plugin.custom_flow_workflow.canvas.get_card(&root).unwrap().response;
    let r_a = &plugin.custom_flow_workflow.canvas.get_card(&branch_a).unwrap().response;
    let r_b = &plugin.custom_flow_workflow.canvas.get_card(&branch_b).unwrap().response;
    let r_join = &plugin.custom_flow_workflow.canvas.get_card(&join).unwrap().response;

    assert!(r_root.contains("Independent Session"));
    // Each parallel branch inherits only root's 1 turn, isolated from the sibling branch
    assert!(r_a.contains("1 prior turn(s)") && r_a.contains("Shared Linked Session"));
    assert!(r_b.contains("1 prior turn(s)") && r_b.contains("Shared Linked Session"));
    // Join merges root + branch_a + branch_b without duplicating root -> 3 prior turns
    assert!(r_join.contains("3 prior turn(s)") && r_join.contains("Shared Linked Session"));
    assert!(plugin.custom_flow_workflow.last_execution_result.as_deref().unwrap().contains("Join Step"));
}

#[test]
fn aicoder_custom_flow_disconnect_runs_in_parallel_until_connected() {
    use vimai::flow_canvas::card::{CardStatus, ExecutionKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Initially on Add Flow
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

    // 5. Now disconnect Card 1 from its right-side cards (Card 2)!
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card1_id.clone());

    // Disconnect via hotkey 'd'
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Unlinked right-side cards"),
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
fn aicoder_add_flow_condition_card_python_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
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
fn aicoder_add_flow_loop_card_python_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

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

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Press 'i' to add / set If card
    let cmds_o = plugin.handle_key(KeyCode::Char('i'), KeyModifiers::empty(), &cfg);
    assert!(cmds_o.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("If"),
        _ => false,
    }));
    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Condition);

    // Press 't' to toggle payload of Condition card (Prompt -> Python)
    let cmds_t1 = plugin.handle_key(KeyCode::Char('t'), KeyModifiers::empty(), &cfg);
    assert!(cmds_t1.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Python"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Python);

    // Press 'f' to change card to Loop
    let cmds_l = plugin.handle_key(KeyCode::Char('f'), KeyModifiers::empty(), &cfg);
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
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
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

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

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
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);

    // Add 2 cards to second flow
    plugin.custom_flow_workflow.add_loop_card("loop 1", CardPayloadKind::Python);
    plugin.custom_flow_workflow.add_loop_card("loop 2", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 5);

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
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 5);
}

#[test]
fn aicoder_flow_autosaves_on_prompt_edit_and_pipeline_execution() {
    use vimai::flow_canvas::card::{CardPayloadKind, CardStatus};
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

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

    // Initial click on [1] Add Flow switches to Add Flow
    // Start from Ask section to test switching into Add Flow
    plugin.active_section = AiCoderSection::Ask;
    plugin.selected = 4;

    let rendered1 = plugin.render_lines(40);
    let row1 = rendered1.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds1 = plugin.handle_click_at(row1, 0, &cfg);
    assert!(cmds1.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Flow 1: Add a card
    plugin.custom_flow_workflow.add_condition_card("flow 1 condition", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Second click on [1] Flow button MUST create a second flow!
    let rendered2 = plugin.render_lines(40);
    let row1_second = rendered2.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds2 = plugin.handle_click_at(row1_second, 0, &cfg);
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name, "Second click should produce a distinct second flow filename");
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3, "Second flow starts with 3 default tasks");

    // Flow 2: Add two cards
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Python);
    plugin.custom_flow_workflow.add_condition_card("flow 2 cond", CardPayloadKind::Python);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 5);

    // Third click on [1] Flow button MUST create a third flow!
    let rendered3 = plugin.render_lines(40);
    let row1_third = rendered3.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds3 = plugin.handle_click_at(row1_third, 0, &cfg);
    assert!(cmds3.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow3_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow2_name, flow3_name);
    assert_ne!(flow1_name, flow3_name);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);

    // Verify flow 1, flow 2, and flow 3 files exist in flows/ directory (3 default tasks autosaved)
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists(), "Flow 1 file exists");
    assert!(flows_dir.join(&flow2_name).exists(), "Flow 2 file exists");
    assert!(flows_dir.join(&flow3_name).exists(), "Flow 3 file exists with 3 default tasks");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);

    // Adding a card to Flow 3 keeps it saved on disk
    plugin.custom_flow_workflow.add_condition_card("flow 3 cond", CardPayloadKind::Prompt);
    assert!(flows_dir.join(&flow3_name).exists(), "Flow 3 file exists after adding card");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);
}

#[test]
fn aicoder_add_flow_explicit_option_buttons_create_and_switch_flows() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Add card to first flow
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Click on explicit option "[+ Flow]" in the sidebar
    let rendered = plugin.render_lines(40);
    let add_flow_btn_row = rendered.iter().position(|l| l.contains("[+ Flow]") || l.contains("[+ Add Flow]")).expect("Should find [+ Flow] option button");
    let flow1_row = rendered.iter().position(|l| l.contains(&flow1_name)).expect("Should find flow 1 in sidebar");
    assert_eq!(add_flow_btn_row + 1, flow1_row, "[+ Flow] should be just above flow list");
    let click_cmds = plugin.handle_click_at(add_flow_btn_row, 0, &cfg);
    assert!(click_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name);

    // Add card to flow 2
    plugin.custom_flow_workflow.add_loop_card("loop b", CardPayloadKind::Python);

    // Reset to [1] Flow to test navigation down from top
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // Down arrow once selects [+ Flow] (index 1)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Down arrow again selects first flow (flow 2, index 2)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Down arrow again reaches older flow 1
    let switch_cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert!(switch_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));

    // Switch back up to flow 2 using Up arrow key
    let switch_cmds2 = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert!(switch_cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Click on flow 1 in the rendered list on the left side to switch directly
    let rendered2 = plugin.render_lines(40);
    let flow1_row = rendered2.iter().position(|l| l.contains(&flow1_name)).expect("Should find flow1 in rendered list");
    let click_flow1 = plugin.handle_click_at(flow1_row, 0, &cfg);
    assert!(click_flow1.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loaded flow") && msg.contains(&flow1_name),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));
}

#[test]
fn test_custom_flow_does_not_save_zero_card_flows_and_cleans_up_empty_files() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Initial state: blank canvas with 0 cards
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);
    plugin.custom_flow_workflow.autosave();

    let flows_dir = dir.path().join("flows");
    let count_json = || {
        if !flows_dir.exists() {
            0
        } else {
            std::fs::read_dir(&flows_dir)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().map_or(false, |ext| ext == "json"))
                .count()
        }
    };

    // No files should be saved for 0 cards
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);

    // Creating a new flow populates 3 default tasks and autosaves it
    plugin.custom_flow_workflow.new_flow();
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);
    assert_eq!(count_json(), 1);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 1);

    // Add another card -> still saved as 1 file with 4 cards
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 4);
    assert_eq!(count_json(), 1);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 1);

    // If user deletes all cards (0 cards left) -> autosave cleans it up
    while !plugin.custom_flow_workflow.canvas.cards.is_empty() {
        plugin.custom_flow_workflow.canvas.delete_selected();
    }
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);
    plugin.custom_flow_workflow.autosave();
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);
}

#[test]
fn test_aicoder_focus_stays_in_nav_bar_until_enter_pressed_on_add_flow() {
    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // 1. Focus is in sidebarNav
    app.focused = "sidebarNav".to_string();

    // Activate aicoder view
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }

    // Canvas is active, but cursor MUST stay in nav bar (sidebarNav)!
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.focused, "sidebarNav", "Cursor must stay in sidebarNav by default");

    // 2. Press Down arrow from sidebarNav into sidebar menu
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Down arrow moves cursor into sidebar menu, not canvas");

    // 3. Arrow Down/Up inside sidebar keeps focus in sidebar
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Moving down in sidebar keeps focus in sidebar");

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Moving up to Add Flow keeps focus in sidebar");

    // 4. Press Enter on Add Flow -> sends cursor to Canvas (PRIMARY_PANE_ID)!
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string(), "Pressing Enter on Add Flow must send cursor to Canvas");
}

#[test]
fn test_arrow_keys_only_navigation_across_ui_and_aicoder() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // 1. Start in sidebarNav
    app.focused = "sidebarNav".to_string();

    // Activate aicoder view
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    assert_eq!(app.focused, "sidebarNav");

    // 2. Press Down arrow from sidebarNav to enter sidebar menu
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 3. Press Up arrow when on Add Flow -> returns to sidebarNav!
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // 4. Press Down arrow again to enter sidebar
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 5. Press Enter on Add Flow -> moves focus to Flow Canvas
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert!(app.is_flow_canvas_active());

    // Setup cards in canvas
    let canvas = app.active_flow_canvas_mut();
    canvas.cards.clear();
    canvas.edges.clear();
    let c1 = canvas.add_custom_card_with_kind("Card 1", vimai::flow_canvas::card::CardKind::Task, CardPayloadKind::Prompt);
    let c2 = canvas.add_custom_card_with_kind("Card 2", vimai::flow_canvas::card::CardKind::Task, CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(c1.clone());

    // 6. Press Right arrow in Canvas -> navigates to c2 without moving c1
    let init_x = app.active_flow_canvas_mut().get_card(&c1).unwrap().x;
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c2.as_str()));
    assert_eq!(app.active_flow_canvas().get_card(&c1).unwrap().x, init_x);

    // 7. Press Left arrow in Canvas -> navigates back to c1 without leaving pane
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c1.as_str()));
    assert_eq!(app.active_flow_canvas().get_card(&c1).unwrap().x, init_x);

    // 8. In Canvas, Left arrow wraps across cards without jumping to sidebar
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c2.as_str()));

    // 8b. When terminal is hidden in flow mode, Tab skips it; Alt+z shows terminal and Tab visits it:
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // skips hidden terminal -> sidebarNav
    assert_eq!(app.focused, "sidebarNav");
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT); // back to Flow Canvas
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());

    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT); // Alt+z shows terminal
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to terminal
    assert_eq!(app.focused, vimai::app::SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to sidebarNav
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to sidebar
    assert_eq!(app.focused, "sidebar");

    // 9. Press Down arrow in sidebar -> moves to Summarize
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 10. Press Up arrow in sidebar -> moves back to Add Flow
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 11. Press Up arrow again from Add Flow -> returns to sidebarNav!
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // 12. In sidebarNav, Left/Right arrow navigates toolbar icons without changing focus
    let cur_plugin = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), cur_plugin);

    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), cur_plugin);
}

#[test]
fn test_reaching_older_saved_flows_and_editing_in_canvas() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create flow 1 with card
    plugin.custom_flow_workflow.add_condition_card("task 1", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Create flow 2 with card
    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_condition_card("cond 2", CardPayloadKind::Prompt);
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Create flow 3 with card
    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_loop_card("loop 3", CardPayloadKind::Python);
    let flow3_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Verify 3 flows are saved and sorted newest to oldest: [flow3, flow2, flow1]
    plugin.custom_flow_workflow.refresh_saved_flows();
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[0].filename, flow3_name);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[1].filename, flow2_name);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[2].filename, flow1_name);

    // Initial active flow is flow 3 (newest)
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));

    // Verify Saved Flows list is rendered right below [1] Flow
    let rendered = plugin.render_lines(40);
    assert!(rendered.iter().take(20).any(|l| l.contains("[1] Flow")), "Flow section should be visible near the top");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow1_name)), "Older flow 1 must be visible in top lines of sidebar");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow2_name)), "Older flow 2 must be visible in top lines of sidebar");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow3_name)), "Flow 3 must be visible in top lines of sidebar");

    // 1. Press Down arrow once: reaches [+ Flow]!
    let _down_add = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // 2. Press Down arrow again: reaches first flow (flow 3)!
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 3. Press Down arrow again: reaches older flow 2!
    let cmds2 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 4. Press Down arrow again: reaches oldest flow 1!
    let cmds3 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));
    assert!(cmds3.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 4. Press Enter on flow 1: moves to Canvas to edit it!
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.contains(&SidebarCommand::FocusEditor), "Enter on flow must move to Canvas (FocusEditor) to edit");
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards[0].prompt, "task 1");

    // 5. Press Up arrow: moves back up to flow 2!
    let _up_cmds = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // 6. Press Up arrow again: moves back up to flow 3!
    let _up_cmds2 = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));

    // 7. Press Enter on flow 3: moves to Canvas to edit it!
    let enter_cmds3 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds3.contains(&SidebarCommand::FocusEditor));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 4);
    assert!(
        plugin
            .custom_flow_workflow
            .canvas
            .cards
            .iter()
            .any(|c| c.prompt == "loop 3"),
        "Expected flow 3 to contain card 'loop 3'"
    );
}

#[test]
fn test_flow_rename_and_spacebar_collapsible_like_folder() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create 2 saved flows
    plugin.custom_flow_workflow.add_condition_card("flow 1 task", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Python);
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    plugin.custom_flow_workflow.refresh_saved_flows();
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 2);

    // 1. By default, Flow is expanded (like an open folder)
    assert!(plugin.custom_flow_workflow.is_expanded);
    let lines_expanded = plugin.render_lines(40);
    assert!(lines_expanded.iter().any(|l| l.contains("▾") && l.contains("[1] Flow")), "Should show expanded arrow ▾ on [1] Flow");
    assert!(lines_expanded.iter().any(|l| l.contains(&flow1_name)), "Existing flow 1 must be listed");
    assert!(lines_expanded.iter().any(|l| l.contains(&flow2_name)), "Existing flow 2 must be listed");

    // Also verify styled lines show ▾ and [1] Flow
    let styled_lines = plugin.render_styled_lines(40);
    let styled_text: String = styled_lines.iter().map(|l| format!("{:?}", l)).collect::<Vec<_>>().join("\n");
    assert!(styled_text.contains("▾"), "Styled lines should contain ▾ indicator");
    assert!(styled_text.contains("[1] Flow"), "Styled lines should show [1] Flow");

    // 2. Press Spacebar on Flow -> collapses it like a folder!
    let collapse_cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(!plugin.custom_flow_workflow.is_expanded, "Flow must be collapsed");
    assert!(collapse_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Flow collapsed"),
        _ => false,
    }));

    // In collapsed state, arrow changes to ▸ and list of existing flows is hidden
    let lines_collapsed = plugin.render_lines(40);
    assert!(lines_collapsed.iter().any(|l| l.contains("▸") && l.contains("[1] Flow")), "Should show collapsed arrow ▸ on [1] Flow");
    assert!(!lines_collapsed.iter().any(|l| l.contains(&flow1_name)), "Existing flow 1 must be hidden when collapsed");
    assert!(!lines_collapsed.iter().any(|l| l.contains("●") || l.contains("○")), "Flow bullet indicators must be hidden when collapsed");

    // When collapsed, pressing Down arrow moves directly to [2] Summarize
    let _down_collapsed = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Down arrow when collapsed must jump straight to [2] Summarize");
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Pressing Up arrow moves back up to [1] Flow
    let _up_collapsed = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0, "Up arrow when collapsed must return directly to [1] Flow");
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 3. Press Spacebar again -> expands Flow back!
    let expand_cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.is_expanded, "Flow must be expanded again");
    assert!(expand_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Flow expanded"),
        _ => false,
    }));

    // In expanded state, arrow changes back to ▾ and list of existing flows is visible
    let lines_re_expanded = plugin.render_lines(40);
    assert!(lines_re_expanded.iter().any(|l| l.contains("▾") && l.contains("[1] Flow")), "Should show expanded arrow ▾ on [1] Flow");
    assert!(lines_re_expanded.iter().any(|l| l.contains(&flow1_name)));
    assert!(lines_re_expanded.iter().any(|l| l.contains(&flow2_name)));

    // When expanded, pressing Down arrow once selects [+ Flow]
    let _down_to_add_flow = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Pressing Down arrow again switches into first saved flow (flow 2)
    let _down_expanded = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Pressing Down arrow again switches into older saved flow (flow 1)
    let _down_expanded2 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));

    // Pressing Enter on flow 1 sends to Canvas (FocusEditor) to edit it
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.contains(&SidebarCommand::FocusEditor), "Enter must focus Canvas to edit flow");
}

#[test]
fn test_down_arrow_navigates_to_add_flow_and_no_duplicate_below() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create a saved flow so that saved_flows is not empty
    plugin.custom_flow_workflow.add_condition_card("card A", CardPayloadKind::Prompt);
    let initial_flow = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Start at [1] Flow (selected = 0)
    plugin.selected = 0;
    plugin.active_section = AiCoderSection::AddFlow;

    let lines0 = plugin.render_lines(40);
    assert!(lines0.iter().any(|l| l.contains("> ▾ [1] Flow") || l.contains("> [1] Flow")));
    assert!(lines0.iter().any(|l| l.contains("  [+ Flow]")));

    // Verify there is only exactly ONE [+ Flow] rendered anywhere in the entire output!
    let count_add_flow = lines0.iter().filter(|l| l.contains("[+ Flow]")).count();
    assert_eq!(count_add_flow, 1, "There must be exactly ONE [+ Flow] in the sidebar, not a second one below");

    // Press Down arrow -> MUST move cursor to [+ Flow] (selected = 1)
    let _down_cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Down arrow from [1] Flow must move to [+ Flow]");
    let lines1 = plugin.render_lines(40);
    assert!(lines1.iter().any(|l| l.contains(">   [+ Flow]") || l.contains("> [+ Flow]")), "Cursor > must be on [+ Flow]");

    // Pressing Enter while on [+ Flow] -> creates a new flow!
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let new_flow = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(initial_flow, new_flow);

    // From [+ Flow], pressing Down arrow moves to the first saved flow (selected = 2)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2, "Down arrow from [+ Flow] must move to first saved flow");

    // From first saved flow, pressing Up arrow moves back up to [+ Flow] (selected = 1)
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Up arrow from first saved flow must return to [+ Flow]");

    // Pressing Up arrow again moves back up to [1] Flow (selected = 0)
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0, "Up arrow from [+ Flow] must return to [1] Flow");
}

#[test]
fn test_flow_details_removed_below_ask_button() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create a flow with 1 card
    plugin.active_section = AiCoderSection::AddFlow;
    plugin.custom_flow_workflow.add_condition_card("my test card", CardPayloadKind::Prompt);
    let flow_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // 1. Plain text lines verification
    let lines = plugin.render_lines(40);
    let ask_pos = lines.iter().position(|l| l.contains("[5] Ask")).expect("Should find [5] Ask button");

    let lines_above_ask = &lines[..=ask_pos];
    let lines_below_ask = &lines[ask_pos + 1..];

    // Flow filename should appear above Ask (in the flow list under [1] Flow)
    assert!(lines_above_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must appear in the flow list under [1] Flow");

    // Flow filename must NOT appear below Ask button
    assert!(!lines_below_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.starts_with("Flow [")), "Flow [name] must NOT appear below Ask button");

    // Cards, wires count, and status with flow name must NOT appear below Ask
    assert!(!lines_below_ask.iter().any(|l| l.contains("Cards (")), "Cards count must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.contains("Wires (")), "Wires count must NOT appear below Ask button");

    // Active card and connection must NOT appear below Ask
    assert!(!lines_below_ask.iter().any(|l| l.contains("Active Card:")), "Active Card must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.contains("Connection:")), "Connection must NOT appear below Ask button");

    // Card prompt should be visible below Ask
    assert!(lines_below_ask.iter().any(|l| l.contains("Card") && l.contains("Prompt")), "Card Prompt should be visible below Ask button");

    // 2. Styled lines verification
    let styled_lines = plugin.render_styled_lines(40);
    let styled_text: Vec<String> = styled_lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<Vec<_>>()
                .join("")
        })
        .collect();

    let styled_ask_pos = styled_text.iter().position(|l| l.contains("[5] Ask")).expect("Should find [5] Ask in styled lines");
    let styled_below_ask = &styled_text[styled_ask_pos + 1..];

    assert!(!styled_below_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Cards (")), "Cards count must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Wires (")), "Wires count must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Active Card:")), "Active Card must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Connection:")), "Connection must NOT appear below Ask button in styled lines");
}

#[test]
fn aicoder_custom_flow_enforces_dag_and_sanitizes_loaded_cycles() {
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::flow_canvas::FlowEdge;
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.active_section = AiCoderSection::AddFlow;

    let a = plugin.custom_flow_workflow.add_card("A", ExecutionKind::Parallel);
    let b = plugin.custom_flow_workflow.add_card("B", ExecutionKind::Parallel);
    assert!(plugin.custom_flow_workflow.connect(&a, &b).is_some());

    // Connecting B -> A would form a cycle and must be rejected
    assert_eq!(plugin.custom_flow_workflow.connect(&b, &a), None);
    assert!(plugin.custom_flow_workflow.status.contains("cycles are not allowed"));
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 1);

    // Loading a JSON flow containing a cycle from disk drops only the cycle-creating edge
    let bad_flow = SavedFlowData {
        name: "cyclic_json".to_string(),
        created_at_utc: "2026-12-03T00:00:00Z".to_string(),
        updated_at_utc: "2026-12-03T00:00:00Z".to_string(),
        cards: plugin.custom_flow_workflow.canvas.cards.clone(),
        edges: vec![
            FlowEdge::new("e1", &a, &b),
            FlowEdge::new("e_cycle", &b, &a),
        ],
    };
    let bad_path = plugin.custom_flow_workflow.flows_dir().join("cyclic_json.json");
    fs::write(&bad_path, serde_json::to_string_pretty(&bad_flow).unwrap()).unwrap();

    assert!(plugin.custom_flow_workflow.switch_to_flow("cyclic_json.json"));
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 1);
    assert_eq!(plugin.custom_flow_workflow.canvas.edges[0].from_id, a);
    assert_eq!(plugin.custom_flow_workflow.canvas.edges[0].to_id, b);
}

#[test]
fn aicoder_add_flow_link_popup_selects_card_number_and_skips_cycles() {
    use vimai::flow_canvas::card::ExecutionKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.active_section = AiCoderSection::AddFlow;

    let c1 = plugin.custom_flow_workflow.add_card("Card 1", ExecutionKind::Parallel);
    let c2 = plugin.custom_flow_workflow.add_card("Card 2", ExecutionKind::Parallel);
    let c3 = plugin.custom_flow_workflow.add_card("Card 3", ExecutionKind::Parallel);
    let c4 = plugin.custom_flow_workflow.add_card("Card 4", ExecutionKind::Parallel);
    let c5 = plugin.custom_flow_workflow.add_card("Card 5", ExecutionKind::Parallel);

    plugin.custom_flow_workflow.connect(&c1, &c2);
    plugin.custom_flow_workflow.connect(&c2, &c3);
    plugin.custom_flow_workflow.connect(&c2, &c4);
    plugin.custom_flow_workflow.connect(&c2, &c5);

    // Select parallel Card 3 in AddFlow and press 'l'
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(c3.clone());
    let open_cmds = plugin.handle_key(KeyCode::Char('l'), KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.canvas.is_linking());
    assert!(open_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("Select target card number"))));
    let valid_nums: Vec<usize> = plugin
        .custom_flow_workflow
        .canvas
        .link_candidates
        .iter()
        .map(|c| c.number)
        .collect();
    assert_eq!(valid_nums, vec![4, 5]);

    // Type '5' and Enter to pick target Card 5, then ask for New Session or Continue Session
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    let sess_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.canvas.is_selecting_link_session());
    assert!(sess_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("New Session") && m.contains("Continue Session"))));

    // Confirm default Continue Session (Enter) to link Card 3 -> Card 5
    assert_eq!(plugin.custom_flow_workflow.canvas.link_session_index, 0);
    let link_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!plugin.custom_flow_workflow.canvas.is_linking());
    assert!(link_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("Linked") && m.contains("Continue Session"))));
    assert!(plugin.custom_flow_workflow.canvas.edges.iter().any(|e| e.from_id == c3 && e.to_id == c5 && e.session_mode == vimai::flow_canvas::LinkSessionMode::Continue));
}

#[test]
fn aicoder_loop_executes_inner_cards_and_persists_loop_hierarchy() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind};
    use vimai::plugins::aicoder::custom_flow::{AddFlowWorkflow, SavedFlowData};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.active_section = AiCoderSection::AddFlow;
    let openai = DummyOpenAiClient::new(None);

    // 1. Create a Loop configured to run 2 iterations; verify 1st inner card exists
    let loop_id = plugin
        .custom_flow_workflow
        .add_loop_card("Repeat 2 times: validate handlers", CardPayloadKind::Prompt);
    assert_eq!(
        plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap().inner_cards.len(),
        1
    );
    let inner1 = plugin
        .custom_flow_workflow
        .canvas
        .get_card(&loop_id)
        .unwrap()
        .inner_cards[0]
        .id
        .clone();

    // Blocking deletion of last inner card from sidebar 'x'
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(inner1.clone());
    let del_cmds = plugin.handle_key(KeyCode::Char('x'), KeyModifiers::empty(), &cfg);
    assert!(del_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("at least 1 card"))));

    // Pressing 'n' in sidebar while Loop is selected adds a 2nd inner card inside that Loop
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(loop_id.clone());
    let add_n_cmds = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(add_n_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("Added inner card"))));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert_eq!(
        plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap().inner_cards.len(),
        2
    );

    // Pressing 'm' while an inner card is selected adds a 3rd inner card, then 'x' deletes that extra inner card
    let add_cmds = plugin.handle_key(KeyCode::Char('m'), KeyModifiers::empty(), &cfg);
    assert!(add_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("Added inner card"))));
    assert_eq!(
        plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap().inner_cards.len(),
        3
    );
    let _ = plugin.handle_key(KeyCode::Char('x'), KeyModifiers::empty(), &cfg);
    assert_eq!(
        plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap().inner_cards.len(),
        2
    );
    let inner2 = plugin
        .custom_flow_workflow
        .canvas
        .get_card(&loop_id)
        .unwrap()
        .inner_cards[1]
        .id
        .clone();

    // Configure both inner cards with distinct prompts (initially independent/unlinked)
    plugin.custom_flow_workflow.canvas.get_card_mut(&inner1).unwrap().prompt =
        "UNIQUE_ALPHA_TASK".to_string();
    plugin.custom_flow_workflow.canvas.get_card_mut(&inner2).unwrap().prompt =
        "UNIQUE_BETA_TASK".to_string();

    plugin.custom_flow_workflow.execute_pipeline(&openai, None);
    let loop_card = plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap();
    assert_eq!(loop_card.status, CardStatus::Complete);
    assert_eq!(loop_card.summary, "Loop Completed");
    assert!(loop_card.response.contains("Inner Cards (2 runs)"));
    let i1_after = plugin.custom_flow_workflow.canvas.get_card(&inner1).unwrap();
    let i2_after = plugin.custom_flow_workflow.canvas.get_card(&inner2).unwrap();
    assert_eq!(i1_after.status, CardStatus::Complete);
    assert_eq!(i2_after.status, CardStatus::Complete);
    // Independent inner cards stay isolated (BETA does not contain ALPHA)
    assert!(!i2_after.response.contains("UNIQUE_ALPHA_TASK"));

    // 2. Link inner1 -> inner2 inside Loop (now dependent!) and re-execute
    assert!(plugin.custom_flow_workflow.connect(&inner1, &inner2).is_some());
    assert_eq!(
        plugin.custom_flow_workflow.canvas.get_card(&inner2).unwrap().execution_kind,
        ExecutionKind::Sequential
    );
    plugin.custom_flow_workflow.execute_pipeline(&openai, None);
    assert!(plugin.custom_flow_workflow.canvas.get_card(&loop_id).unwrap().inner_edges[0].active);

    // 3. Reload saved JSON in a fresh workflow and verify Loop inner structure is preserved
    let saved_fname = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    let mut reloaded = AddFlowWorkflow::new();
    reloaded.set_cwd(dir.path());
    assert!(reloaded.switch_to_flow(&saved_fname));
    let r_loop = reloaded.canvas.get_card(&loop_id).unwrap();
    assert_eq!(r_loop.inner_cards.len(), 2);
    assert_eq!(r_loop.inner_edges.len(), 1);

    // 4. Loading legacy JSON with a Loop missing `inner_cards` auto-populates 1 default card and migrates Node/Card titles
    let mut legacy_loop = r_loop.clone();
    legacy_loop.title = "Node 1".to_string();
    legacy_loop.card_kind = CardKind::Loop;
    legacy_loop.inner_cards.clear();
    legacy_loop.inner_edges.clear();
    let legacy_data = SavedFlowData {
        name: "legacy_loop".to_string(),
        created_at_utc: "2026-12-03T00:00:00Z".to_string(),
        updated_at_utc: "2026-12-03T00:00:00Z".to_string(),
        cards: vec![legacy_loop],
        edges: Vec::new(),
    };
    let legacy_path = reloaded.flows_dir().join("legacy_loop.json");
    fs::write(&legacy_path, serde_json::to_string_pretty(&legacy_data).unwrap()).unwrap();
    assert!(reloaded.switch_to_flow("legacy_loop.json"));
    let loaded_loop = reloaded.canvas.get_card(&loop_id).unwrap();
    assert_eq!(loaded_loop.title, "Loop 1");
    assert_eq!(loaded_loop.inner_cards.len(), 1);
    assert!(loaded_loop.inner_cards[0].title.starts_with("Task "));
}

#[test]
fn aicoder_flow_link_new_session_vs_continue_session_execution_and_persistence() {
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::flow_canvas::LinkSessionMode;
    use vimai::plugins::aicoder::custom_flow::AddFlowWorkflow;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.active_section = AiCoderSection::AddFlow;
    let openai = DummyOpenAiClient::new(None);

    // c1 --(Continue)--> c2 --(New)--> c3 --(Continue)--> c4
    let c1 = plugin.custom_flow_workflow.add_card("Step 1", ExecutionKind::Parallel);
    let c2 = plugin.custom_flow_workflow.add_card("Step 2", ExecutionKind::Parallel);
    let c3 = plugin.custom_flow_workflow.add_card("Step 3", ExecutionKind::Parallel);
    let c4 = plugin.custom_flow_workflow.add_card("Step 4", ExecutionKind::Parallel);

    // Link c1 -> c2 via 'l' popup (multiple candidates -> '2' + Enter -> default Continue + Enter)
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(c1.clone());
    plugin.handle_key(KeyCode::Char('l'), KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.canvas.is_linking());
    plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.canvas.is_selecting_link_session());
    assert_eq!(plugin.custom_flow_workflow.canvas.link_session_index, 0);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);

    // Link c2 -> c3 with New Session ('1' + Enter)
    plugin.custom_flow_workflow.connect_with_session(&c2, &c3, LinkSessionMode::New);
    // Link c3 -> c4 with Continue Session
    plugin.custom_flow_workflow.connect_with_session(&c3, &c4, LinkSessionMode::Continue);

    plugin.custom_flow_workflow.execute_pipeline(&openai, None);

    let r1 = &plugin.custom_flow_workflow.canvas.get_card(&c1).unwrap().response;
    let r2 = &plugin.custom_flow_workflow.canvas.get_card(&c2).unwrap().response;
    let r3 = &plugin.custom_flow_workflow.canvas.get_card(&c3).unwrap().response;
    let r4 = &plugin.custom_flow_workflow.canvas.get_card(&c4).unwrap().response;

    assert!(r1.contains("Independent Session"));
    assert!(r2.contains("1 prior turn(s)") && r2.contains("Shared Linked Session"));
    // c3 was linked from c2 with New Session -> starts fresh with 0 prior turns!
    assert!(r3.contains("Independent Session"));
    // c4 continues from c3 -> has 1 prior turn (c3 only, not c1 or c2)
    assert!(r4.contains("1 prior turn(s)") && r4.contains("Shared Linked Session"));

    // Reload from disk and verify edge session_mode values survived JSON round-trip
    let fname = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    let mut reloaded = AddFlowWorkflow::new();
    reloaded.set_cwd(dir.path());
    assert!(reloaded.switch_to_flow(&fname));
    let edge_12 = reloaded.canvas.edges.iter().find(|e| e.from_id == c1 && e.to_id == c2).unwrap();
    let edge_23 = reloaded.canvas.edges.iter().find(|e| e.from_id == c2 && e.to_id == c3).unwrap();
    let edge_34 = reloaded.canvas.edges.iter().find(|e| e.from_id == c3 && e.to_id == c4).unwrap();
    assert_eq!(edge_12.session_mode, LinkSessionMode::Continue);
    assert_eq!(edge_23.session_mode, LinkSessionMode::New);
    assert_eq!(edge_34.session_mode, LinkSessionMode::Continue);

    // Mixed diamond merge: d1 --(Continue)--> d_join, d2 --(New)--> d_join -> d_join gets only d1's turn (1 prior turn)
    let d1 = reloaded.add_card("Diamond A", ExecutionKind::Parallel);
    let d2 = reloaded.add_card("Diamond B", ExecutionKind::Parallel);
    let d_join = reloaded.add_card("Diamond Join", ExecutionKind::Parallel);
    reloaded.connect_with_session(&d1, &d_join, LinkSessionMode::Continue);
    reloaded.connect_with_session(&d2, &d_join, LinkSessionMode::New);

    // Loop with inner1 --(New)--> inner2 starts inner2 in an isolated fresh session
    let loop_id = reloaded.add_loop_card("count=2", vimai::flow_canvas::card::CardPayloadKind::Prompt);
    let inner2 = reloaded.add_inner_card_for_selection().unwrap().1;
    let inner1 = reloaded.canvas.get_card(&loop_id).unwrap().inner_cards[0].id.clone();
    reloaded.connect_with_session(&inner1, &inner2, LinkSessionMode::New);

    reloaded.execute_pipeline(&openai, None);
    let r_join = &reloaded.canvas.get_card(&d_join).unwrap().response;
    assert!(r_join.contains("1 prior turn(s)") && r_join.contains("Shared Linked Session"));
    let r_inner2 = &reloaded.canvas.get_card(&inner2).unwrap().response;
    assert!(r_inner2.contains("Independent Session"));

    // Legacy flow JSON without `session_mode` deserializes cleanly defaulting to Continue
    let legacy_json = r#"{
      "name": "legacy_flow.json",
      "created_at_utc": "2026-11-09T00:00:00Z",
      "updated_at_utc": "2026-11-09T00:00:00Z",
      "cards": [],
      "edges": [
        { "id": "e1", "from_id": "c1", "to_id": "c2", "kind": "Sequential", "active": false }
      ]
    }"#;
    let legacy: vimai::plugins::aicoder::custom_flow::SavedFlowData =
        serde_json::from_str(legacy_json).expect("Legacy flow JSON must deserialize");
    assert!(legacy.edges.iter().all(|e| e.session_mode == LinkSessionMode::Continue));
}





