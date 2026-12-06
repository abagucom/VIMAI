use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use std::fs;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::SidebarPlugin;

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
