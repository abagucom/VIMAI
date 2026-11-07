use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, ChatMessage, DummyOpenAiClient};
use vimai::plugins::aicoder::{AddFeatureStage, AiCoderPlugin};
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

    let add_feature_prompt = AiCoderSection::AddFeature.default_copilot_prompt();
    assert!(add_feature_prompt.contains("autonomous AI software engineer"));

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
        AiCoderSection::AddFeature,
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
        AiCoderSection::AddFeature,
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
        AiCoderSection::AddFeature,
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

    // Hotkey '5' switches to Add Feature
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(plugin.is_editing_add_feature);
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
    assert!(lines.iter().any(|l| l.contains("[5] Add Feature")));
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
fn aicoder_add_feature_pipeline_multi_session_and_audit() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("transcriber.rs");
    fs::write(
        &file,
        "pub struct Transcriber;\nimpl Transcriber {\n    pub fn stream_pcm(&self, _data: &[u8]) -> String { String::new() }\n}\n",
    )
    .unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // Verify AddFeature prompt from DummyOpenAiClient
    let add_feature_prompt = AiCoderSection::AddFeature.default_copilot_prompt();
    assert!(add_feature_prompt.contains("autonomous AI software engineer"));
    assert!(add_feature_prompt.contains("300 lines"));

    // 1. Hotkey '5' switches to Add Feature section and enables editing
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(plugin.is_editing_add_feature);

    // 2. Type feature prompt into Add Feature field
    let prompt_text = "Realtime Streaming Audio Transcriber";
    for ch in prompt_text.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.add_feature_input, prompt_text);

    // Backspace test
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(
        plugin.add_feature_input,
        "Realtime Streaming Audio Transcribe"
    );
    plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_input, prompt_text);

    // 3. Verify lines rendered in Add Feature editing mode
    let lines_editing = plugin.render_lines(60);
    assert!(lines_editing.iter().any(|l| l.contains("[5] Add Feature")));
    assert!(lines_editing.iter().any(|l| l.contains("Realtime Streaming Audio Transcriber_")));

    // 4. Press Enter to execute the complete autonomous 3-session pipeline
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Add Feature Pipeline Completed"));

    // 5. Verify the 3 sessions and 4 turns structure in AddFeatureWorkflow
    let wf = &plugin.add_feature_workflow;
    assert_eq!(wf.sessions.len(), 3);
    assert!(wf.is_completed);

    // ── Session 1: Implementation (<300 lines modular breakdown) + Unit Tests in SAME session ──
    let sess1 = &wf.sessions[0];
    assert_eq!(sess1.session_number, 1);
    assert_eq!(sess1.turns.len(), 2);
    assert!(sess1.is_new_session);

    // Session 1, Turn 1: Feature Implementation + 300-line modular breakdown
    let turn1 = &sess1.turns[0];
    assert_eq!(turn1.stage, AddFeatureStage::Implementation);
    assert!(turn1.is_new_session);
    assert!(turn1.prompt.contains("Realtime Streaming Audio Transcriber"));
    assert!(turn1.prompt.contains("300 lines"));
    assert!(turn1.response.contains("300-Line Modular Breakdown"));
    assert!(turn1.response.contains("under 300 lines each"));

    // Session 1, Turn 2: Unit tests in the SAME session
    let turn2 = &sess1.turns[1];
    assert_eq!(turn2.stage, AddFeatureStage::UnitTestsInSession);
    assert!(!turn2.is_new_session); // Must be same session
    assert!(turn2.prompt.contains("same session"));
    assert!(turn2.prompt.contains("unit tests"));
    assert!(turn2.response.contains("Unit Tests (Generated in Same Session)"));
    assert!(turn2.response.contains("Unit tests added and verified within the active session"));

    // ── Session 2: Completeness & Standards Verification in a NEW session ──
    let sess2 = &wf.sessions[1];
    assert_eq!(sess2.session_number, 2);
    assert_eq!(sess2.turns.len(), 1);
    assert!(sess2.is_new_session); // Must be a new session

    let turn3 = &sess2.turns[0];
    assert_eq!(turn3.stage, AddFeatureStage::CompletenessVerification);
    assert!(turn3.is_new_session);
    assert!(turn3.prompt.contains("new session"));
    assert!(turn3.prompt.contains("really complete"));
    assert!(turn3.prompt.contains("existing coding standard"));
    assert!(turn3.response.contains("Completeness & Coding Standards Audit (New Session)"));
    assert!(turn3.response.contains("Existing Coding Standards Compliance"));
    assert!(turn3.response.contains("completely fulfilled and complies 100% with existing codebase standards"));

    // ── Session 3: Branch Coverage & Resource-Intensive Mocking Audit in a NEW session ──
    let sess3 = &wf.sessions[2];
    assert_eq!(sess3.session_number, 3);
    assert_eq!(sess3.turns.len(), 1);
    assert!(sess3.is_new_session); // Must be a new session

    let turn4 = &sess3.turns[0];
    assert_eq!(turn4.stage, AddFeatureStage::TestCoverageAudit);
    assert!(turn4.is_new_session);
    assert!(turn4.prompt.contains("new session"));
    assert!(turn4.prompt.contains("every function/method and every branch"));
    assert!(turn4.prompt.contains("RAM, CPU, VRAM, and bandwidth must be mocked"));
    assert!(turn4.response.contains("Test Coverage & Resource-Intensive Mocking Audit (New Session)"));
    assert!(turn4.response.contains("Branch & Execution Path Coverage"));
    assert!(turn4.response.contains("MOCK VERIFIED - RAM"));
    assert!(turn4.response.contains("MOCK VERIFIED - CPU"));
    assert!(turn4.response.contains("MOCK VERIFIED - VRAM"));
    assert!(turn4.response.contains("MOCK VERIFIED - Bandwidth"));
    assert!(turn4.response.contains("Ample test cases exist for every function, method, and branch"));

    // 6. Test isolated single-session tab navigation:
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);
    let lines_s1 = plugin.render_lines(60);
    assert!(lines_s1.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    assert!(lines_s1.iter().any(|l| l.contains("Realtime Streaming Audio Transcriber")));
    assert!(!lines_s1.iter().any(|l| l.contains("Copilot")));
    assert!(!lines_s1.iter().any(|l| l.contains("Assistant")));
    assert!(!lines_s1.iter().any(|l| l.contains("### ")));

    // Switch to Tab 2 (Session 2 only) via Tab key
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 2);
    let lines_s2 = plugin.render_lines(60);
    assert!(!lines_s2.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(lines_s2.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(!lines_s2.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    assert!(!lines_s2.iter().any(|l| l.contains("### ")));

    // Switch to Tab 3 (Session 3 only) via Tab key
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 3);
    let lines_s3 = plugin.render_lines(60);
    assert!(!lines_s3.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(!lines_s3.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(lines_s3.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    assert!(!lines_s3.iter().any(|l| l.contains("### ")));

    // Tab wraps around from 3 back to 1
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);

    // BackTab wraps around from 1 to 3
    plugin.handle_key(KeyCode::BackTab, KeyModifiers::SHIFT, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 3);

    // 7. Test mouse click on session tabs bar
    // Tab 1: col 15
    plugin.handle_click_at(9, 15, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);

    // Tab 2: col 30
    plugin.handle_click_at(9, 30, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 2);

    // Tab 3: col 45
    plugin.handle_click_at(9, 45, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 3);

    // Direct tab switch
    plugin.add_feature_workflow.set_tab(1);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);

    // Press Esc to exit editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_add_feature);

    // Press 'i' to re-enter editing mode
    plugin.handle_key(KeyCode::Char('i'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_add_feature);

    // 8. Styled lines rendering verification
    let styled = plugin.render_styled_lines(60);
    assert!(!styled.is_empty());
    let styled_str: String = styled
        .iter()
        .flat_map(|line| line.spans.iter().map(|s| s.content.as_ref()))
        .collect();
    assert!(styled_str.contains("Add Feature"));
    assert!(styled_str.contains("SESSION 1"));
    assert!(!styled_str.contains("Copilot"));
    assert!(!styled_str.contains("### "));

    // 9. Mouse click handling:
    // Switch to another section (e.g. Summarize)
    plugin.execute_by_index(0, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Click on row 7 ([5] Add Feature) selects AddFeature section
    plugin.handle_click_at(7, 5, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
}

#[test]
fn aicoder_add_feature_flow_canvas_and_island_inspection() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("pipeline.rs");
    fs::write(&file, "pub fn run_pipeline() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // 1. Switch to AddFeature and execute a prompt
    plugin.execute_by_index(4, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    plugin.add_feature_input = "Distributed Stream Aggregator".to_string();
    plugin.run_active_section();
    assert!(plugin.add_feature_workflow.is_completed);

    // 2. Toggle to Flow Canvas mode and verify Pipeline Flow Canvas is rendered
    plugin.add_feature_workflow.view_mode = vimai::plugins::aicoder::AddFeatureViewMode::Flow;
    let lines = plugin.render_lines(70);
    assert!(lines.iter().any(|l| l.contains("PIPELINE FLOW CANVAS")));
    assert!(lines.iter().any(|l| l.contains("DAG Flow: [1: Impl] ──► [2: Tests] ══► [3: Verify] ══► [4: Mock Audit]")));
    assert!(lines.iter().any(|l| l.contains("Progress: [") && l.contains("100% [✔ Pipeline Complete]")));

    // 3. Verify all 4 Process Islands exist in the canvas
    assert!(lines.iter().any(|l| l.contains("Stage-01 [Impl]") && l.contains("[✔ COMPLETE]")));
    assert!(lines.iter().any(|l| l.contains("Stage-02 [Tests]") && l.contains("[✔ COMPLETE]")));
    assert!(lines.iter().any(|l| l.contains("Stage-03 [Verify]") && l.contains("[✔ COMPLETE]")));
    assert!(lines.iter().any(|l| l.contains("Stage-04 [MockAudit]") && l.contains("[✔ COMPLETE]")));

    // 4. Verify flowing connectors exist with data bus and handshake labels
    assert!(lines.iter().any(|l| l.contains("Same Session Active Bus") || l.contains("In-Transit Data")));
    assert!(lines.iter().any(|l| l.contains("NEW SESSION HANDSHAKE") || l.contains("Transfer: Code Context")));

    // 5. Verify initial Inspector focuses Island 0
    assert_eq!(plugin.add_feature_workflow.selected_island, 0);
    assert!(lines.iter().any(|l| l.contains("INSPECTOR: Stage-01 [Impl]")));

    // Exit editing mode with Esc to enter Flow Canvas normal mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_add_feature);

    // 6. Navigation: Right arrow advances selected island
    plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 1);
    let lines_i1 = plugin.render_lines(70);
    assert!(lines_i1.iter().any(|l| l.contains("INSPECTOR: Stage-02 [Tests]")));

    // 'l' does not advance island
    plugin.handle_key(KeyCode::Char('l'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 1);

    // Right arrow advances to island 2
    plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 2);
    let lines_i2 = plugin.render_lines(70);
    assert!(lines_i2.iter().any(|l| l.contains("INSPECTOR: Stage-03 [Verify]")));

    // 'h' does not move backward
    plugin.handle_key(KeyCode::Char('h'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 2);

    // Left arrow moves backward
    plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 1);

    // Direct selection via set_island
    plugin.add_feature_workflow.set_island(3);
    assert_eq!(plugin.add_feature_workflow.selected_island, 3);
    let lines_i3 = plugin.render_lines(70);
    assert!(lines_i3.iter().any(|l| l.contains("INSPECTOR: Stage-04 [MockAudit]")));

    // 7. Mouse click on Island region selects island
    plugin.handle_click_at(22, 10, &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 0);

    plugin.handle_click_at(30, 10, &cfg);
    assert_eq!(plugin.add_feature_workflow.selected_island, 1);

    // 8. View mode toggle with 'v'
    assert_eq!(plugin.add_feature_workflow.view_mode, vimai::plugins::aicoder::AddFeatureViewMode::Flow);
    plugin.handle_key(KeyCode::Char('v'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.view_mode, vimai::plugins::aicoder::AddFeatureViewMode::Transcript);
    plugin.handle_key(KeyCode::Char('v'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.view_mode, vimai::plugins::aicoder::AddFeatureViewMode::Flow);

    // 9. Styled lines rendering contains styled spans
    let styled = plugin.render_styled_lines(70);
    let styled_str: String = styled
        .iter()
        .flat_map(|line| line.spans.iter().map(|s| s.content.as_ref()))
        .collect();
    assert!(styled_str.contains("PIPELINE FLOW CANVAS"));
    assert!(styled_str.contains("Stage-01 [Impl]"));
    assert!(styled_str.contains("NEW SESSION HANDSHAKE"));

    // 10. Verify clean modern stream rendering
    assert!(lines.iter().any(|l| l.contains("Distributed Stream Aggregator")));
    assert!(!lines.iter().any(|l| l.contains("Copilot")));
    assert!(!lines.iter().any(|l| l.contains("Delivered")));
    assert!(!lines.iter().any(|l| l.contains("✔✔ Read")));
    assert!(!styled_str.contains("Delivered"));
}

#[test]
fn aicoder_add_feature_empty_prompt_after_rtrim_does_not_send_request() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Switch to AddFeature
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(plugin.is_editing_add_feature);

    // 2. Type only whitespace / trailing spaces
    for ch in "   \t   ".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.add_feature_input, "   \t   ");
    assert!(plugin.add_feature_input.trim_end().is_empty());

    // 3. Press Enter - request MUST NOT be sent!
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.add_feature_workflow.sessions.is_empty());
    assert!(!plugin.add_feature_workflow.is_completed);
    assert!(plugin.add_feature_workflow.prompt.is_empty());
    let status_cmd_str = format!("{:?}", cmds);
    assert!(status_cmd_str.contains("Prompt cannot be empty"));

    // 4. Now type valid text and send
    plugin.add_feature_input.clear();
    let valid_text = "Realtime Audio Streaming";
    for ch in valid_text.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert!(!plugin.add_feature_input.trim_end().is_empty());

    let send_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!send_cmds.is_empty());
    assert_eq!(plugin.add_feature_workflow.sessions.len(), 3);
    assert!(plugin.add_feature_workflow.is_completed);
    assert!(plugin.status.contains("Add Feature Pipeline Completed"));
}

#[test]
fn aicoder_add_feature_single_session_whatsapp_bubbles_and_markdown_rendering() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Switch to AddFeature mode
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(plugin.is_editing_add_feature);

    // 2. Type "hi" as prompt and submit
    for ch in "hi".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.add_feature_input, "hi");
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.add_feature_workflow.is_completed);

    // 3. Add Feature auto-scrolls to bottom on completion, input is cleared, active_tab is Session 1
    assert_eq!(plugin.add_feature_input, "");
    assert_eq!(plugin.selected, plugin.total_lines_count(0).saturating_sub(1));
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);

    // 4. Render lines for Session 1:
    let lines_s1 = plugin.render_lines(60);

    // The user's typed "hi" is immediately visible in modern stream format
    assert!(lines_s1.iter().any(|l| l.contains("> hi")));
    assert!(!lines_s1.iter().any(|l| l.contains("┌─")));
    assert!(!lines_s1.iter().any(|l| l.contains("Copilot")));
    assert!(!lines_s1.iter().any(|l| l.contains("Assistant")));
    assert!(!lines_s1.iter().any(|l| l.contains("Delivered")));
    assert!(!lines_s1.iter().any(|l| l.contains("✔✔ Read")));

    // Markdown headers are rendered cleanly with icons (NO raw "###"!)
    assert!(!lines_s1.iter().any(|l| l.contains("### ")));
    assert!(lines_s1.iter().any(|l| l.contains("📌 Feature Implementation for: \"hi\"")));

    // Strictly isolated: Session 2 and Session 3 are NOT rendered in Session 1
    assert!(lines_s1.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));

    // 5. Switch to Session 2 via Tab: ONLY Session 2 is rendered
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 2);
    let lines_s2 = plugin.render_lines(60);
    assert!(!lines_s2.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(lines_s2.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(!lines_s2.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    assert!(!lines_s2.iter().any(|l| l.contains("### ")));
    assert!(lines_s2.iter().any(|l| l.contains("📌 Completeness & Coding Standards Audit")));

    // 6. Switch to Session 3 via Tab: ONLY Session 3 is rendered
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 3);
    let lines_s3 = plugin.render_lines(60);
    assert!(!lines_s3.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(!lines_s3.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(lines_s3.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    assert!(!lines_s3.iter().any(|l| l.contains("### ")));
    assert!(lines_s3.iter().any(|l| l.contains("📌 Test Coverage & Resource-Intensive Mocking Audit")));

    // 7. Verify Styled lines
    let styled = plugin.render_styled_lines(60);
    let styled_str: String = styled
        .iter()
        .flat_map(|line| line.spans.iter().map(|s| s.content.as_ref()))
        .collect();
    assert!(!styled_str.contains("Assistant"));
    assert!(!styled_str.contains("### "));
    assert!(!styled_str.contains("Copilot"));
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
fn aicoder_add_feature_selection_indicator_and_clean_chat_view() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Switch to Add Feature
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert_eq!(plugin.selected, 4);

    // 2. Active section is clearly indicated in menu
    let lines = plugin.render_lines(50);
    assert!(lines.iter().any(|l| l.contains("> [5] Add Feature*")));

    // Even if scrolled down into content (selected > 4), Add Feature remains marked active
    plugin.selected = 25;
    let lines_scrolled = plugin.render_lines(50);
    assert!(lines_scrolled.iter().any(|l| l.contains("> [5] Add Feature*")));

    // 3. Default view does NOT contain useless progress bars or DAG Flow Canvas
    assert!(!lines.iter().any(|l| l.contains("PIPELINE FLOW CANVAS")));
    assert!(!lines.iter().any(|l| l.contains("Progress: [░")));
}

#[test]
fn aicoder_click_stages_tab_3_tests_works() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert_eq!(plugin.selected, 4);

    let lines = plugin.render_lines(40);
    let stages_row = lines.iter().position(|l| l.contains("Stages:")).expect("Stages line exists");

    // Click on "3. Tests" (cols 32..40)
    plugin.handle_click_at(stages_row, 35, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 3);
    assert_eq!(plugin.selected, 4); // AddFeature stays selected, never reset to 0!

    // Click on "2. Standards" (cols 17..31)
    plugin.handle_click_at(stages_row, 22, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 2);
    assert_eq!(plugin.selected, 4);

    // Click on "1. Code" (cols 8..16)
    plugin.handle_click_at(stages_row, 12, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);
    assert_eq!(plugin.selected, 4);

    // Verify only ONE '>' arrow exists in the top menu
    let rendered = plugin.render_lines(40);
    let arrow_count = rendered[0..=7].iter().filter(|l| l.starts_with("> ")).count();
    assert_eq!(arrow_count, 1);
}

#[test]
fn aicoder_add_feature_consecutive_requests_not_concatenated_and_auto_scrolls_to_bottom() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Switch to AddFeature
    plugin.handle_key(KeyCode::Char('5'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);

    // 2. Type "hi"
    for ch in "hi".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.add_feature_input, "hi");

    // Submit "hi"
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_input, ""); // Input cleared!
    let bottom_1 = plugin.total_lines_count(0).saturating_sub(1);
    assert_eq!(plugin.selected, bottom_1); // Auto-scrolled to bottom!

    // Verify Session 1 has the "hi" turn
    let sess1 = &plugin.add_feature_workflow.sessions[0];
    assert!(sess1.turns.iter().any(|t| t.prompt.contains("hi")));

    // 3. Type second request "hello"
    for ch in "hello".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    // Must be "hello", NOT "hihello"!
    assert_eq!(plugin.add_feature_input, "hello");

    // Submit "hello"
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.add_feature_input, ""); // Input cleared!
    let bottom_2 = plugin.total_lines_count(0).saturating_sub(1);
    assert_eq!(plugin.selected, bottom_2); // Auto-scrolled to new bottom!

    // Both "hi" AND "hello" are in Session 1 turns as separate requests!
    let sess1_after = &plugin.add_feature_workflow.sessions[0];
    assert!(sess1_after.turns.len() >= 3);
    assert_eq!(sess1_after.turns[0].user_display_text, "hi");
    assert_eq!(sess1_after.turns[sess1_after.turns.len() - 1].user_display_text, "hello");

    // Rendered lines contains BOTH "> hi" and "> hello", and NOT "> hihello"
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("> hi")));
    assert!(lines.iter().any(|l| l.contains("> hello")));
    assert!(!lines.iter().any(|l| l.contains("hihello")));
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
    assert!(!plugin.is_editing_add_feature);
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

    // 5. Navigate down to AddFeature (4) WITHOUT clicking
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(!plugin.is_editing_add_feature);
    // AddFeature emits OpenFlowCanvas
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::OpenFlowCanvas));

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
fn test_app_navigation_between_ask_and_add_feature_toggles_flow_canvas() {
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

    // 2. Navigate down to Add Feature (selected 0 -> 1 -> 2 -> 3 -> 4)
    for _ in 0..4 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }

    // Now in Add Feature: Flow Canvas is active!
    assert!(app.is_flow_canvas_active());
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(4));

    // 3. Navigate UP to Ask (selected 4 -> 3)
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());

    // Flow Canvas MUST be closed when navigating away from Add Feature to Ask!
    assert!(!app.is_flow_canvas_active(), "Flow canvas must close when navigating to Ask");
    let aicoder = app.sidebar_host.get_plugin("aicoder").unwrap();
    assert_eq!(aicoder.selected_index(), Some(3));

    // Sidebar rendered lines under Ask must NOT show summary
    let lines = app.sidebar_host.render_active_lines(50);
    assert!(lines.iter().any(|l| l.contains("> [4] Ask*")));
    assert!(lines.iter().any(|l| l.contains("Ask a question...")));
    assert!(!lines.iter().any(|l| l.contains("### Summary for")));

    // 4. Navigate DOWN back to Add Feature (selected 3 -> 4)
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());

    // Flow Canvas MUST be open when navigating to Add Feature!
    assert!(app.is_flow_canvas_active(), "Flow canvas must open when navigating to Add Feature");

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
fn test_add_feature_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Add Feature (selected: 4)
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(!plugin.is_editing_add_feature);

    // 2. Press Enter to enter prompt editing mode
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_add_feature);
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

    assert!(plugin.is_editing_add_feature);
    assert_eq!(plugin.selected, 4);

    // 4. Press Up: navigates up through prompt without exiting or jumping to summary
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_add_feature, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 4, "Selected item must NOT jump away from Add Feature");
        assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    }
    assert_eq!(plugin.add_feature_cursor, 0);

    // 5. Press Down: moves down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_add_feature);
        assert_eq!(plugin.selected, 4);
    }
    assert_eq!(plugin.add_feature_cursor, plugin.add_feature_input.chars().count());

    // 6. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_add_feature);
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

    // Navigating down to [6] Custom Flow (selected = 5) via Down arrow
    let mut cmds = Vec::new();
    for _ in 0..5 {
        cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 5);
    assert_eq!(plugin.active_section, AiCoderSection::CustomFlow);
    assert!(!plugin.is_editing_custom_flow);
    // Navigation alone emits OpenCustomFlowCanvas without requiring a click or enter
    assert!(cmds.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));

    // Blank canvas verification: 0 cards, 0 edges
    let canvas = plugin.custom_flow_canvas().expect("Custom flow canvas must exist");
    assert_eq!(canvas.cards.len(), 0, "Custom flow canvas must start completely blank");
    assert_eq!(canvas.edges.len(), 0, "Custom flow canvas must have 0 edges initially");

    // Rendered lines in sidebar show blank canvas notice and guide
    let rendered = plugin.render_lines(60);
    assert!(rendered.iter().any(|l| l.contains("[6] Custom Flow*") || l.contains("[6] Custom Flow")));
    assert!(rendered.iter().any(|l| l.contains("Blank Canvas • 0 Cards")));
    assert!(rendered.iter().any(|l| l.contains("Press <n> to create your first card")));
}

#[test]
fn aicoder_custom_flow_card_creation_and_connections() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Navigate to Custom Flow via Down arrows
    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::CustomFlow);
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

    // 1. Navigate to Custom Flow and add a card
    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::CustomFlow);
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
        assert_eq!(plugin.selected, 5, "Selected section must stay on Custom Flow");
    }

    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Down arrow must remain in prompt editing mode");
        assert_eq!(plugin.selected, 5);
    }

    // 5. Press Esc to exit prompt editing mode back to navigation
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 5);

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
        AiCoderSection::CustomFlow,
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
        AiCoderSection::CustomFlow,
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

    // 1. Navigate to Custom Flow
    for _ in 0..5 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.active_section, AiCoderSection::CustomFlow);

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

    // 5. Now disconnect Card 2!
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card2_id.clone());

    // Disconnect via hotkey 'd'
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Disconnected card") && msg.contains("parallel"),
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


