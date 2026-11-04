use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::{AgentStatus, AiCoderPlugin};
use vimai::plugins::SidebarPlugin;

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

    let agent_prompt = AiCoderSection::Agent.default_copilot_prompt();
    assert!(agent_prompt.contains("autonomous AI coding agent") && agent_prompt.contains("execution plan"));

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
fn aicoder_agent_section_accepts_custom_writable_field_and_executes() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("server.rs");
    fs::write(&file, "pub fn serve() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    plugin.set_active_file(Some(&file));

    // 1. Agent section is at index 0 (top section)
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Agent);
    plugin.execute_by_index(0, &cfg);
    assert!(plugin.is_editing_agent);

    // 2. Type custom prompt into the writable field
    let prompt_text = "Refactor serve to handle graceful shutdown";
    for ch in prompt_text.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.agent_input, prompt_text);

    // Backspace test
    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agent_input, "Refactor serve to handle graceful shutdow");
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    // 3. Press Enter to execute the agent task
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Agent Task Completed"));
    assert!(plugin.response.contains("AI Agent Execution"));
    assert!(plugin.response.contains("Refactor serve to handle graceful shutdown"));
    assert!(plugin.response.contains("server.rs"));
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

    // Navigate down with 'j'
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Navigate up with 'k'
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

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

    // Hotkey '1' switches to Agent and enables editing mode
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::Agent);
    assert!(plugin.is_editing_agent);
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
    assert!(lines.iter().any(|l| l.contains("[1] Agent")));
    assert!(lines.iter().any(|l| l.contains("[2] Summarize")));
    assert!(lines.iter().any(|l| l.contains("[3] Explain")));
    assert!(lines.iter().any(|l| l.contains("[4] Add Missing Unit Tests")));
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
        // Unicode display width should not exceed 40 (excluding separator which is clamped to max_w)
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

    // Styled lines should also respect width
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

    // Scroll down past section 3 into response lines
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    }
    assert!(plugin.selected > 3);

    // Scroll back up
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    let prev = plugin.selected;
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, prev - 1);

    // Hotkey '1' resets scroll back to section 0
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
}

#[test]
fn aicoder_multiple_parallel_agents_spawn_and_run_concurrently() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state: 1 default agent
    assert_eq!(plugin.agents.len(), 1);
    assert_eq!(plugin.agents[0].id, 1);

    // 1. Spawn multiple agents
    let id2 = plugin.spawn_agent(Some("Refactor database pooling"));
    let id3 = plugin.spawn_agent(Some("Generate fuzz tests for parser"));
    assert_eq!(id2, 2);
    assert_eq!(id3, 3);
    assert_eq!(plugin.agents.len(), 3);
    assert_eq!(plugin.active_agent_idx, 2); // newest is active

    // 2. Run multiple agents in parallel on background threads
    plugin.run_agent_parallel(1);
    plugin.run_agent_parallel(2);
    plugin.run_agent_parallel(3);

    // All 3 should be in Running status concurrently!
    assert_eq!(plugin.running_agent_count(), 3);
    assert!(plugin.agents[0].status.is_running());
    assert!(plugin.agents[1].status.is_running());
    assert!(plugin.agents[2].status.is_running());

    // 3. Wait for background threads to complete (sleep ~150ms)
    std::thread::sleep(std::time::Duration::from_millis(150));

    // 4. Poll events
    let had_events = plugin.poll_events();
    assert!(had_events);

    // 5. Verify all agents completed in parallel
    assert_eq!(plugin.running_agent_count(), 0);
    assert_eq!(plugin.completed_agent_count(), 3);
    assert!(plugin.agents[0].status.is_completed());
    assert!(plugin.agents[1].status.is_completed());
    assert!(plugin.agents[2].status.is_completed());

    // Verify distinct responses
    assert!(plugin.agents[1].response.contains("Refactor database pooling"));
    assert!(plugin.agents[2].response.contains("Generate fuzz tests for parser"));

    // 6. Test switching between agents
    plugin.select_agent(1);
    assert_eq!(plugin.active_agent_idx, 1);
    assert_eq!(plugin.agent_input, "Refactor database pooling");
    assert!(plugin.response.contains("Refactor database pooling"));

    // Cycle next
    plugin.next_agent();
    assert_eq!(plugin.active_agent_idx, 2);
    assert_eq!(plugin.agent_input, "Generate fuzz tests for parser");

    // Cycle prev
    plugin.prev_agent();
    assert_eq!(plugin.active_agent_idx, 1);

    // 7. Delete agent
    plugin.delete_agent(2);
    assert_eq!(plugin.agents.len(), 2);
    assert!(!plugin.agents.iter().any(|a| a.id == 2));
}

#[test]
fn aicoder_parallel_agents_hotkeys_and_click_navigation() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Activate Agent section (index 0)
    plugin.execute_by_index(0, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Agent);
    plugin.is_editing_agent = false;

    // Hotkey 'n' spawns new agent
    let cmds = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert_eq!(plugin.agents.len(), 2);
    assert_eq!(plugin.active_agent_idx, 1);
    assert!(plugin.is_editing_agent);

    // Type prompt for agent 2
    for c in "Optimize cache".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.agent_input, "Optimize cache");

    // Tab switches agent session
    plugin.handle_key(KeyCode::Tab, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_agent_idx, 0);

    // Run parallel
    plugin.is_editing_agent = false;
    let cmds = plugin.handle_key(KeyCode::Char('p'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.running_agent_count() >= 1);

    // Cancel running agent
    let cmds = plugin.handle_key(KeyCode::Char('c'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(matches!(plugin.agents[plugin.active_agent_idx].status, AgentStatus::Cancelled));

    // Mouse click on session row (row 8)
    // Click col 10 (Agent 1)
    plugin.handle_click_at(8, 10, &cfg);
    assert_eq!(plugin.active_agent_idx, 0);

    // Click [+ New]
    let new_col = 10 + plugin.agents.len() * 8 + 2;
    plugin.handle_click_at(8, new_col, &cfg);
    assert_eq!(plugin.agents.len(), 3);
}

#[test]
fn aicoder_parallel_agents_render_sessions_bar_and_counts() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Activate Agent section (index 0)
    plugin.execute_by_index(0, &cfg);
    plugin.spawn_agent(Some("Audit dependencies"));

    let lines = plugin.render_lines(45);
    // Menu item should indicate parallel count
    assert!(lines.iter().any(|l| l.contains("[1] Agent (2 parallel)")));
    // Sessions row
    assert!(lines.iter().any(|l| l.contains("Sessions:")));
    assert!(lines.iter().any(|l| l.contains("[+ New]")));
    assert!(lines.iter().any(|l| l.contains("Tab: next")));

    let styled = plugin.render_styled_lines(45);
    assert!(!styled.is_empty());
}

#[test]
fn aicoder_multi_turn_conversational_agent_interaction() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial state: turn history is empty
    assert_eq!(plugin.agents[0].turns.len(), 0);

    // Turn 1: user types request and presses Enter
    plugin.is_editing_agent = true;
    for c in "Implement connection pool".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.agent_input, "Implement connection pool");

    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());

    // Response 1 arrived
    assert!(plugin.response.contains("Implement connection pool"));
    assert_eq!(plugin.agents[0].turns.len(), 1);
    assert_eq!(plugin.agents[0].turns[0].prompt, "Implement connection pool");
    assert_eq!(plugin.agent_input, "");

    // Turn 2: User sends follow-up request
    for c in "Add health checks to connection pool".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.agent_input, "Add health checks to connection pool");

    let cmds2 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds2.is_empty());

    // Response 2 arrived
    assert!(plugin.response.contains("Add health checks to connection pool"));
    assert_eq!(plugin.agents[0].turns.len(), 2);
    assert_eq!(plugin.agents[0].turns[1].prompt, "Add health checks to connection pool");

    // UI displays turn count and history
    let lines = plugin.render_lines(45);
    assert!(lines.iter().any(|l| l.contains("Response (Agent #1 - Turn 2):")));
    assert!(lines.iter().any(|l| l.contains("History: 2 turn(s) completed")));
}

#[test]
fn aicoder_enqueue_request_with_enter_key_while_agent_running() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Start running agent 1 in background
    plugin.agents[0].prompt = "Initial task".to_string();
    plugin.run_agent_parallel(1);
    assert!(plugin.agents[0].status.is_running());

    // While agent is running, user types and presses Enter to queue task 1
    plugin.is_editing_agent = true;
    for c in "Queued task 1".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert_eq!(plugin.agents[0].queue.len(), 1);
    assert_eq!(plugin.agents[0].queue[0], "Queued task 1");
    assert!(plugin.status.contains("Request Queued (1)"));

    // User types and presses Enter to queue task 2
    for c in "Queued task 2".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    let cmds2 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds2.is_empty());
    assert_eq!(plugin.agents[0].queue.len(), 2);
    assert_eq!(plugin.agents[0].queue[1], "Queued task 2");
    assert!(plugin.status.contains("Request Queued (2)"));

    // UI displays queue
    let lines = plugin.render_lines(45);
    assert!(lines.iter().any(|l| l.contains("Queue (2): Queued task 1 | Queued task 2")));
}

#[test]
fn aicoder_steer_with_alt_enter() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Start running agent 1 in background
    plugin.agents[0].prompt = "Build parser".to_string();
    plugin.run_agent_parallel(1);
    assert!(plugin.agents[0].status.is_running());

    // User types steering directive and hits Alt+Enter
    plugin.is_editing_agent = true;
    for c in "Prioritize zero-copy nom combinators".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.agent_input, "Prioritize zero-copy nom combinators");

    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::ALT, &cfg);
    assert!(!cmds.is_empty());
    assert!(plugin.status.contains("Agent #1 Steered: Prioritize zero-copy nom combinators"));
    assert!(plugin.agents[0].was_steered);
    assert!(plugin.agent_input.is_empty());
}
