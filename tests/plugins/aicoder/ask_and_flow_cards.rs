use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use std::fs;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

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
