use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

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
