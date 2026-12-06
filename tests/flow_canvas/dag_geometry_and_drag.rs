use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::{ExecutionKind, FlowCard};
use vimai::flow_canvas::edge::{FlowEdge, LinkSessionMode};
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState};

#[test]
fn test_default_agent_workflow_dag_structure() {
    let canvas = AgentFlowCanvas::new_default_dag();

    // 1. Verify cards count and card roles
    assert_eq!(canvas.cards.len(), 6);

    let spec = canvas.get_card("spec").expect("spec card must exist");
    assert_eq!(spec.execution_kind, ExecutionKind::Sequential);
    assert_eq!(spec.title, "Feature Specification");

    let code = canvas.get_card("code_impl").expect("code_impl card must exist");
    assert_eq!(code.execution_kind, ExecutionKind::Parallel);

    let tests = canvas.get_card("unit_tests").expect("unit_tests card must exist");
    assert_eq!(tests.execution_kind, ExecutionKind::Parallel);

    let sec = canvas.get_card("sec_audit").expect("sec_audit card must exist");
    assert_eq!(sec.execution_kind, ExecutionKind::Parallel);

    let gate = canvas.get_card("completeness").expect("completeness card must exist");
    assert_eq!(gate.execution_kind, ExecutionKind::Sequential);

    let report = canvas.get_card("mock_audit").expect("mock_audit card must exist");
    assert_eq!(report.execution_kind, ExecutionKind::Sequential);

    // 2. Verify fan-out and fan-in edge topology
    assert_eq!(canvas.edges.len(), 7);

    // Fan-out from spec to 3 parallel workers
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "code_impl"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "unit_tests"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "sec_audit"));

    // Fan-in from 3 parallel workers into completeness join barrier
    assert!(canvas.edges.iter().any(|e| e.from_id == "code_impl" && e.to_id == "completeness"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "unit_tests" && e.to_id == "completeness"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "sec_audit" && e.to_id == "completeness"));

    // Sequential connection from gate to final report
    assert!(canvas.edges.iter().any(|e| e.from_id == "completeness" && e.to_id == "mock_audit"));
}

#[test]
fn test_material_card_geometry_and_hit_testing() {
    let card = FlowCard::new(
        "test_card",
        "Test Title",
        "Worker Subtitle",
        "✶",
        ExecutionKind::Parallel,
        "Zero panic policy",
        "Unit result summary",
        20,
        15,
    );

    assert_eq!(card.x, 20);
    assert_eq!(card.y, 15);
    assert_eq!(card.width, 30);
    assert_eq!(card.height, 6);

    // Contains point
    assert!(card.contains_point(20, 15));
    assert!(card.contains_point(49, 20));
    assert!(!card.contains_point(19, 15));
    assert!(!card.contains_point(50, 15));
    assert!(!card.contains_point(20, 21));

    // Header hit test
    assert!(card.is_over_header(25, 15));
    assert!(card.is_over_header(25, 16));
    assert!(!card.is_over_header(25, 17));

    // Input port: (x, y + 4) = (20, 19)
    assert_eq!(card.input_port_pos(), (20, 19));
    assert!(card.is_over_input_port(20, 19));
    assert!(card.is_over_input_port(21, 19));
    assert!(!card.is_over_input_port(25, 19));

    // Output port: (x + width - 1, y + 4) = (49, 19)
    assert_eq!(card.output_port_pos(), (49, 19));
    assert!(card.is_over_output_port(49, 19));
    assert!(card.is_over_output_port(48, 19));
    assert!(!card.is_over_output_port(30, 19));
}

#[test]
fn test_wire_path_routing_forward_and_backward() {
    // Forward wire
    let path = FlowEdge::compute_wire_path(10, 10, 30, 15);
    assert!(!path.is_empty());
    // Arrow glyph at the end
    let last = path.last().unwrap();
    assert_eq!(last.2, '►');
    assert_eq!(last.1, 15);

    // Backward wire (looping around)
    let loop_path = FlowEdge::compute_wire_path(40, 20, 10, 10);
    assert!(!loop_path.is_empty());
    let loop_last = loop_path.last().unwrap();
    assert_eq!(loop_last.2, '►');
    assert_eq!(loop_last.1, 10);
}

#[test]
fn test_mouse_drag_and_drop_card() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    let initial_spec = canvas.get_card("spec").unwrap().clone();
    assert_eq!(initial_spec.x, 3);
    assert_eq!(initial_spec.y, 10);

    // Mouse down inside spec card body at (5, 12)
    let action = canvas.handle_mouse_down(5, 12, area);
    assert_eq!(action, CanvasAction::None);
    assert_eq!(canvas.selected_card_id, Some("spec".to_string()));
    assert!(matches!(canvas.drag_state, DragState::Card { ref card_id, offset_x: 2, offset_y: 2 } if card_id == "spec"));

    // Drag to new coordinate (15, 16)
    canvas.handle_mouse_drag(15, 16, area);
    let dragged_spec = canvas.get_card("spec").unwrap();
    assert_eq!(dragged_spec.x, 13);
    assert_eq!(dragged_spec.y, 14);

    // Release mouse
    let up_action = canvas.handle_mouse_up(15, 16, area);
    assert_eq!(up_action, CanvasAction::None);
    assert_eq!(canvas.drag_state, DragState::None);

    let final_spec = canvas.get_card("spec").unwrap();
    assert_eq!(final_spec.x, 13);
    assert_eq!(final_spec.y, 14);
}

#[test]
fn test_mouse_connect_wire_between_cards() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    // Initial edges count is 7
    let initial_edges = canvas.edges.len();

    // Spec output port is at (3 + 30 - 1, 10 + 4) = (32, 14)
    let spec_out = canvas.get_card("spec").unwrap().output_port_pos();

    // Click on spec output port
    let down_action = canvas.handle_mouse_down(spec_out.0, spec_out.1, area);
    assert!(matches!(down_action, CanvasAction::StatusMessage(_)));
    assert!(matches!(canvas.drag_state, DragState::Connecting { ref from_id, .. } if from_id == "spec"));

    // Drag to mock_audit input port at (104, 14)
    let report_in = canvas.get_card("mock_audit").unwrap().input_port_pos();
    canvas.handle_mouse_drag(report_in.0, report_in.1, area);

    // Release mouse on mock_audit card -> asks for Continue Session or New Session (defaults to Continue Session)
    let up_action = canvas.handle_mouse_up(report_in.0, report_in.1, area);
    assert!(matches!(up_action, CanvasAction::StatusMessage(ref msg) if msg.contains("New Session") && msg.contains("Continue Session")));
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(canvas.is_selecting_link_session());
    assert_eq!(canvas.link_session_index, 0);
    assert_eq!(canvas.edges.len(), initial_edges);

    // Confirm default selection (Continue Session) with Enter
    let confirm_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(confirm_act, CanvasAction::StatusMessage(ref msg) if msg.contains("Linked") && msg.contains("Continue Session")));
    assert!(!canvas.is_linking());

    // New edge created from spec to mock_audit
    assert_eq!(canvas.edges.len(), initial_edges + 1);
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit" && e.session_mode == LinkSessionMode::Continue));
}

#[test]
fn test_keyboard_grab_and_move_card() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    canvas.selected_card_id = Some("spec".to_string());

    let initial_x = canvas.get_card("spec").unwrap().x;
    let initial_y = canvas.get_card("spec").unwrap().y;

    // Press Space to grab card
    let grab_action = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::NONE);
    assert!(matches!(grab_action, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));

    // Press Arrow Right and Arrow Down
    canvas.handle_key(KeyCode::Right, KeyModifiers::NONE);
    canvas.handle_key(KeyCode::Right, KeyModifiers::NONE);
    canvas.handle_key(KeyCode::Down, KeyModifiers::NONE);

    let moved_spec = canvas.get_card("spec").unwrap();
    assert_eq!(moved_spec.x, initial_x + 2);
    assert_eq!(moved_spec.y, initial_y + 1);

    // Press Space to drop
    let drop_action = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::NONE);
    assert!(matches!(drop_action, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));
    assert_eq!(canvas.drag_state, DragState::None);
}
