use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState};
use vimai::flow_canvas::render::render_canvas;

fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

#[test]
fn test_ui_cursor_double_click_card_wire_drag_and_non_shortcut_elements() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    let spec_card = canvas.get_card("spec").expect("spec card exists").clone();
    let card_click_x = spec_card.x + 3;
    let card_click_y = spec_card.y + 2;

    let _click1 = canvas.handle_mouse_down(card_click_x, card_click_y, area);
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));
    assert!(!canvas.is_editing());

    let click2 = canvas.handle_mouse_down(card_click_x, card_click_y, area);
    assert!(canvas.is_editing());
    assert!(matches!(click2, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    let edit_lines = render_to_strings(&canvas, area);
    let card_rendered_area = edit_lines.join("\n");
    assert!(card_rendered_area.contains("> ["), "Inline edit input field missing in rendered UI");
    assert!(card_rendered_area.contains("Editing Card Prompt & Files:"), "Edit hint message missing in UI");

    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let edges_before = canvas.edges.len();
    assert!(!canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit"));

    let spec_card = canvas.get_card("spec").unwrap().clone();
    let audit_card = canvas.get_card("mock_audit").unwrap().clone();
    let out_port_x = spec_card.x + spec_card.width;
    let out_port_y = spec_card.y + spec_card.height / 2;
    let in_port_x = audit_card.x;
    let in_port_y = audit_card.y + audit_card.height / 2;

    let _wire_down = canvas.handle_mouse_down(out_port_x, out_port_y, area);
    assert!(matches!(canvas.drag_state, DragState::Connecting { .. }));
    canvas.handle_mouse_drag(in_port_x, in_port_y, area);

    let wire_up = canvas.handle_mouse_up(in_port_x, in_port_y, area);
    assert!(matches!(wire_up, CanvasAction::StatusMessage(ref msg) if msg.contains("New Session") && msg.contains("Continue Session")));
    assert!(canvas.is_selecting_link_session());
    assert_eq!(canvas.edges.len(), edges_before);
    let wire_confirm = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(wire_confirm, CanvasAction::StatusMessage(ref msg) if msg.contains("Linked")));
    assert!(!canvas.is_linking());
    assert_eq!(canvas.edges.len(), edges_before + 1);
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit"));

    canvas.last_click_time = None;
    let spec_card = canvas.get_card("spec").unwrap().clone();
    let before_drag_x = spec_card.x;
    let before_drag_y = spec_card.y;
    canvas.handle_mouse_down(spec_card.x + 2, spec_card.y + 3, area);
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    canvas.handle_mouse_drag(spec_card.x + 14, spec_card.y + 9, area);
    canvas.handle_mouse_up(spec_card.x + 14, spec_card.y + 9, area);
    let after_drag_spec = canvas.get_card("spec").unwrap();
    assert_ne!(after_drag_spec.x, before_drag_x);
    assert_ne!(after_drag_spec.y, before_drag_y);

    canvas.selected_card_id = Some("spec".to_string());
    assert_eq!(canvas.drag_state, DragState::None);
    let grab_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    assert!(matches!(grab_act, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));
    let drop_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(matches!(drop_act, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));

    let sel1 = canvas.selected_card_id.clone();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    let sel2 = canvas.selected_card_id.clone();
    assert_ne!(sel1, sel2);
    canvas.handle_key(KeyCode::BackTab, KeyModifiers::empty());
    let sel3 = canvas.selected_card_id.clone();
    assert_eq!(sel1, sel3);

    let esc_idle = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_idle, CanvasAction::None);
}
