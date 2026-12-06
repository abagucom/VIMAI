use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use std::fs;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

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
