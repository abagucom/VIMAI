use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::SidebarPlugin;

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
