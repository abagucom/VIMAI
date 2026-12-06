use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::CardStatus;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_parallel_and_sequential_pipeline_execution_lifecycle() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    // Initially Pending
    assert_eq!(canvas.get_card("spec").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Pending);
    assert!(!canvas.is_running);

    // 1. Start Pipeline
    canvas.start_pipeline();
    assert!(canvas.is_running);
    assert_eq!(canvas.execution_step, 0);

    // Step 0: Sequential Root "spec" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("spec").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Pending);

    // Fast forward Step 0 until spec completes
    while canvas.execution_step == 0 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("spec").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 1);

    // Step 1: 3 Parallel Workers execute concurrently!
    canvas.tick();
    assert!(matches!(canvas.get_card("code_impl").unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Pending);

    // Fast forward Step 1 until all 3 parallel workers complete
    while canvas.execution_step == 1 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 2);

    // Step 2: Sequential Join Barrier "completeness" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("completeness").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Pending);

    // Fast forward Step 2 until completeness completes
    while canvas.execution_step == 2 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 3);

    // Step 3: Final Verification Report "mock_audit" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Running { .. }));

    // Fast forward Step 3 until final report completes
    while canvas.is_running {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Complete);
    assert!(!canvas.is_running);
    assert_eq!(canvas.execution_step, 4);
}

#[test]
fn test_canvas_add_delete_and_rearrange_cards() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let initial_count = canvas.cards.len();

    // Add custom card
    canvas.add_custom_card();
    assert_eq!(canvas.cards.len(), initial_count + 1);
    let custom_id = canvas.selected_card_id.clone().unwrap();
    assert!(custom_id.starts_with("custom_"));

    // Rearrange cards via key 'a'
    let rearrange_act = canvas.handle_key(KeyCode::Char('a'), KeyModifiers::empty());
    assert!(matches!(rearrange_act, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Rearrange cards via toolbar click
    let area = Rect::new(0, 0, 160, 40);
    let lines = render_canvas(&canvas, area);
    let (rearrange_x, rearrange_y) = (0..5).find_map(|row| {
        lines[row].to_string().find("Rearrange").map(|c| (c as u16, row as u16))
    }).unwrap();
    let click_act = canvas.handle_mouse_down(rearrange_x, rearrange_y, area);
    assert!(matches!(click_act, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Test Card payload toggle (Prompt <-> Program) with 't'
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);

    // Test Cron schedule toggle with 'C'
    assert!(canvas.selected_card().unwrap().schedule.is_none());
    canvas.handle_key(KeyCode::Char('C'), KeyModifiers::empty());
    assert!(canvas.selected_card().unwrap().schedule.is_some());
    assert_eq!(canvas.selected_card().unwrap().schedule.as_deref(), Some("*/5 * * * *"));
    canvas.handle_key(KeyCode::Char('C'), KeyModifiers::empty());
    assert!(canvas.selected_card().unwrap().schedule.is_none());

    // Delete selected card
    canvas.delete_selected();
    assert_eq!(canvas.cards.len(), initial_count);
    assert!(!canvas.cards.iter().any(|c| c.id == custom_id));
}

#[test]
fn test_render_canvas_produces_valid_output() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 120, 35);
    let lines = render_canvas(&canvas, area);

    assert_eq!(lines.len(), 35);
    // Check that title and toolbar items are present in rendering
    let combined_text: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined_text.contains("Specification"));
    assert!(combined_text.contains("Code Implementation"));
    assert!(combined_text.contains("Unit Test Generator"));
    assert!(combined_text.contains("Security Audit"));
    assert!(combined_text.contains("Completeness Gate"));
    assert!(combined_text.contains("Run Flow (r)"));
    assert!(combined_text.contains("New Card"));
}
