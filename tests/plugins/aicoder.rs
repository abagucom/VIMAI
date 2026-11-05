use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::{AddFeatureStage, AgentStatus, AiCoderPlugin};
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
    assert!(plugin.response.contains("I have implemented the changes"));
    assert!(plugin.response.contains("Refactor serve to handle graceful shutdown"));
    assert!(plugin.response.contains("server.rs"));
    assert_eq!(plugin.selected, plugin.total_lines_count(40) - 1);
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
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert!(plugin.selected > 3);

    // Scroll back up
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    let prev = plugin.selected;
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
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
    // Chats row
    assert!(lines.iter().any(|l| l.contains("Chats:")));
    assert!(lines.iter().any(|l| l.contains("1*") || l.contains("2")));
    assert!(lines.iter().any(|l| l.contains("+")));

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

    // UI displays modern stream chat messages (clean text, no "You:" or "Copilot:")
    let lines = plugin.render_lines(45);
    assert!(!lines.iter().any(|l| l.contains("👤 You:")));
    assert!(!lines.iter().any(|l| l.contains("🤖 Copilot:")));
    assert!(lines.iter().any(|l| l.contains("Add health checks to connection pool")));
    assert!(!lines.iter().any(|l| l.contains("Turn #")));
    assert!(!lines.iter().any(|l| l.contains("Response (Agent")));
    assert!(!lines.iter().any(|l| l.contains("### AI Agent Execution")));
    assert!(!lines.iter().any(|l| l.contains("User Task:")));

    // When 2nd request is sent, auto-scrolls to the bottom to show request 2
    assert_eq!(plugin.selected, plugin.total_lines_count(45) - 1);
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

#[test]
fn aicoder_all_old_responses_preserved_and_scrollable_across_multiple_turns() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Turn 1
    plugin.is_editing_agent = true;
    for c in "Add redis connection pool".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agents[0].turns.len(), 1);

    // Turn 2
    for c in "Implement circuit breaker pattern".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agents[0].turns.len(), 2);
    // Auto-scrolls to the bottom to show 2nd request
    assert_eq!(plugin.selected, plugin.total_lines_count(45) - 1);

    // Turn 3
    for c in "Add prometheus metrics endpoint".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agents[0].turns.len(), 3);

    // Verify all 3 turns are present in rendered lines (clean conversation stream)
    let lines = plugin.render_lines(45);
    assert!(lines.iter().any(|l| l.contains("Add redis connection pool")));
    assert!(lines.iter().any(|l| l.contains("Implement circuit breaker pattern")));
    assert!(lines.iter().any(|l| l.contains("Add prometheus metrics endpoint")));
    assert!(!lines.iter().any(|l| l.contains("👤 You:")));
    assert!(!lines.iter().any(|l| l.contains("🤖 Copilot:")));

    // Verify verbose boilerplates and turn labels are absent
    assert!(!lines.iter().any(|l| l.contains("Turn #1")));
    assert!(!lines.iter().any(|l| l.contains("Response (Agent")));
    assert!(!lines.iter().any(|l| l.contains("### AI Agent Execution")));
    assert!(!lines.iter().any(|l| l.contains("User Task:")));

    // Verify styled lines also contain all turns
    let styled = plugin.render_styled_lines(45);
    let styled_str: String = styled.iter().flat_map(|line| line.spans.iter().map(|s| s.content.as_ref())).collect();
    assert!(styled_str.contains("Add redis connection pool"));
    assert!(styled_str.contains("Implement circuit breaker pattern"));
    assert!(styled_str.contains("Add prometheus metrics endpoint"));
    assert!(!styled_str.contains("Copilot"));

    // Verify scrolling behavior
    let total_lines = plugin.total_lines_count(45);
    assert!(total_lines > 30, "total_lines is {}", total_lines);

    // When 3rd request completed, auto-scroll kept the bottom in view
    assert_eq!(plugin.selected, total_lines - 1);

    // Esc exits edit mode, then 'g' jumps to top to view older messages
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_agent);
    plugin.handle_key(KeyCode::Char('g'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // Down arrow moves selection down
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // PageDown scrolls down by 10
    plugin.handle_key(KeyCode::PageDown, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 11);

    // Ctrl+d scrolls down by 10
    plugin.handle_key(KeyCode::Char('d'), KeyModifiers::CONTROL, &cfg);
    assert_eq!(plugin.selected, 21);

    // Ctrl+u scrolls up by 10
    plugin.handle_key(KeyCode::Char('u'), KeyModifiers::CONTROL, &cfg);
    assert_eq!(plugin.selected, 11);

    // Verify 'j' and 'k' do not scroll, Down and Up scroll
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 11);
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 12);
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 12);
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 11);

    // 'G' jumps to the very bottom
    plugin.handle_key(KeyCode::Char('G'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, total_lines - 1);
    assert_eq!(plugin.selected_index(), Some(total_lines - 1));

    // Shift+G also jumps to the bottom
    plugin.handle_key(KeyCode::Char('g'), KeyModifiers::SHIFT, &cfg);
    assert_eq!(plugin.selected, total_lines - 1);

    // 'g' jumps to the top
    plugin.handle_key(KeyCode::Char('g'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // 'i' enters editing mode
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    plugin.handle_key(KeyCode::Char('i'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_agent);
    assert_eq!(plugin.selected, 0);
}

#[test]
fn aicoder_second_request_auto_scrolls_to_bottom_like_whatsapp_chat() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1st request
    plugin.is_editing_agent = true;
    for c in "Analyze database queries".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agents[0].turns.len(), 1);
    let first_scroll_bottom = plugin.total_lines_count(45) - 1;
    assert_eq!(plugin.selected, first_scroll_bottom);

    // 2nd request
    for c in "Add index on user_id".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.agents[0].turns.len(), 2);

    // Auto-scrolls to the 2nd request at the bottom
    let second_scroll_bottom = plugin.total_lines_count(45) - 1;
    assert!(second_scroll_bottom > first_scroll_bottom);
    assert_eq!(plugin.selected, second_scroll_bottom);

    // Check WhatsApp / VS Code Copilot chat styling
    let lines = plugin.render_lines(45);
    assert!(!lines.iter().any(|l| l.contains("👤 You:")));
    assert!(lines.iter().any(|l| l.contains("Analyze database queries")));
    assert!(lines.iter().any(|l| l.contains("Add index on user_id")));
    assert!(!lines.iter().any(|l| l.contains("🤖 Copilot:")));

    // Verify all clutter and boilerplates are absent
    assert!(!lines.iter().any(|l| l.contains("turn #1") || l.contains("Turn #1")));
    assert!(!lines.iter().any(|l| l.contains("turn #2") || l.contains("Turn #2")));
    assert!(!lines.iter().any(|l| l.contains("Response (Agent")));
    assert!(!lines.iter().any(|l| l.contains("### AI Agent Execution")));
    assert!(!lines.iter().any(|l| l.contains("User Task:")));
    assert!(!lines.iter().any(|l| l.contains("Conversation History")));
    assert!(!lines.iter().any(|l| l.contains("turn(s) completed")));
}

#[test]
fn aicoder_scrolled_to_top_shows_cursor_prompt_and_scrollbar_slider_support() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Send a multi-turn conversation
    plugin.is_editing_agent = true;
    for c in "Refactor authentication flow".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);

    // After response, exit editing mode and jump to top with 'g'
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('g'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // When scrolled to top:
    // 1. Selection cursor '> ' points to [1] Agent
    let lines = plugin.render_lines(45);
    assert!(lines.iter().take(8).any(|l| l.starts_with("> [1] Agent")));

    // 2. Modern input field is rendered without ugly 90s Prompt labels
    assert!(!lines.iter().any(|l| l.contains("💬 Prompt:")));
    assert!(!lines.iter().any(|l| l.contains("💬 Ask Copilot:")));

    // 3. Entering edit mode shows active typing cursor '_'
    plugin.handle_key(KeyCode::Char('i'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_agent);
    let editing_lines = plugin.render_lines(45);
    assert!(editing_lines.iter().any(|l| l.ends_with('_') || l.contains("> _")));

    // 4. Styled lines verification
    let styled = plugin.render_styled_lines(45);
    let styled_str: String = styled.iter().flat_map(|line| line.spans.iter().map(|s| s.content.as_ref())).collect();
    assert!(!styled_str.contains("💬 Prompt:"));

    // 5. Test clicking prompt input area enters edit mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_agent);
    let total = plugin.total_lines_count(45);
    let cmds = plugin.handle_click_at(total.saturating_sub(1), 5, &cfg);
    assert!(plugin.is_editing_agent);
    assert!(!cmds.is_empty());

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_agent);
    let total = plugin.total_lines_count(45);
    let cmds_bot = plugin.handle_click_at(total - 1, 5, &cfg);
    assert!(plugin.is_editing_agent);
    assert_eq!(plugin.selected, total - 1);
    assert!(!cmds_bot.is_empty());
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

    // 7. Mouse click on section 4 (row 7) executes Ask
    plugin.execute_by_index(1, &cfg); // switch to Summarize
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
    plugin.handle_click_at(7, 5, &cfg); // click row 7 ([5] Ask)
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

    // 1. Hotkey '6' switches to Add Feature section and enables editing
    plugin.handle_key(KeyCode::Char('6'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 5);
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
    assert!(lines_editing.iter().any(|l| l.contains("[6] Add Feature")));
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
    // Tab 1 (Default): ONLY Session 1 is rendered (no confusing multi-session dump)
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);
    let lines_s1 = plugin.render_lines(60);
    assert!(lines_s1.iter().any(|l| l.contains("SESSION 1 - Implementation")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 2 - Completeness")));
    assert!(!lines_s1.iter().any(|l| l.contains("SESSION 3 - Ample Test Coverage")));
    // User prompt is clearly visible
    assert!(lines_s1.iter().any(|l| l.contains("Realtime Streaming Audio Transcriber")));
    assert!(!lines_s1.iter().any(|l| l.contains("Copilot")));
    assert!(!lines_s1.iter().any(|l| l.contains("Assistant")));
    // Markdown headers are rendered cleanly without raw "###"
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

    // 7. Test mouse click on session tabs bar (row 9)
    // Tab 1 ("1: Impl"): col 15
    plugin.handle_click_at(9, 15, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 1);

    // Tab 2 ("2: Standards"): col 30
    plugin.handle_click_at(9, 30, &cfg);
    assert_eq!(plugin.add_feature_workflow.active_tab, 2);

    // Tab 3 ("3: Mock Audit"): col 45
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
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Click on row 8 ([6] Add Feature) selects AddFeature section
    plugin.handle_click_at(8, 5, &cfg);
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
    plugin.execute_by_index(5, &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    plugin.add_feature_input = "Distributed Stream Aggregator".to_string();
    plugin.run_active_section();
    assert!(plugin.add_feature_workflow.is_completed);

    // 2. Verify Pipeline Flow Canvas is rendered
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

    // 6. Navigation: Right arrow advances selected island ('l' no longer advances)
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
    plugin.handle_key(KeyCode::Char('6'), KeyModifiers::empty(), &cfg);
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
    plugin.handle_key(KeyCode::Char('6'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFeature);
    assert!(plugin.is_editing_add_feature);

    // 2. Type "hi" as prompt and submit
    for ch in "hi".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.add_feature_input, "hi");
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.add_feature_workflow.is_completed);

    // 3. View focus is at the top (selected == 0) and active_tab is Session 1
    assert_eq!(plugin.selected, 0);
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


