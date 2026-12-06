use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::edge::LinkSessionMode;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

use vimai::flow_canvas::card::ExecutionKind;
#[test]
fn test_dag_prevents_cycles_and_allows_diamonds() {
    
    let mut canvas = AgentFlowCanvas::new_empty();
    let a = canvas.add_custom_card_with_details("A", ExecutionKind::Parallel);
    let b = canvas.add_custom_card_with_details("B", ExecutionKind::Parallel);
    let c = canvas.add_custom_card_with_details("C", ExecutionKind::Parallel);
    let d = canvas.add_custom_card_with_details("D", ExecutionKind::Parallel);

    // Self-loop rejected
    assert_eq!(canvas.connect(&a, &a), None);

    // Valid chain A -> B -> C
    assert!(canvas.connect(&a, &b).is_some());
    assert!(canvas.connect(&b, &c).is_some());

    // Direct back-edge (B -> A) and transitive back-edge (C -> A) rejected
    assert_eq!(canvas.connect(&b, &a), None);
    assert_eq!(canvas.connect(&c, &a), None);
    assert_eq!(canvas.edges.len(), 2);

    // Valid DAG shortcuts & diamond merges are allowed (A -> D, B -> D, C -> D)
    assert!(canvas.connect(&a, &d).is_some());
    assert!(canvas.connect(&b, &d).is_some());
    assert!(canvas.connect(&c, &d).is_some());
    assert_eq!(canvas.edges.len(), 5);

    // Keyboard 'l' linking D -> A (since next after D wraps to A) rejects cycle with status and keeps D selected
    canvas.selected_card_id = Some(d.clone());
    let action = canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("cycles are not allowed")));
    assert_eq!(canvas.selected_card_id.as_deref(), Some(d.as_str()));
    assert_eq!(canvas.edges.len(), 5);
}

#[test]
fn test_link_popup_asks_card_number_for_acyclic_targets_only() {
    
    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 140, 40);
    canvas.set_viewport(area.width, area.height);

    // Card 1 -> Card 2 -> parallel Card 3, Card 4, Card 5
    let c1 = canvas.add_custom_card_with_details("Step 1", ExecutionKind::Parallel);
    let c2 = canvas.add_custom_card_with_details("Step 2", ExecutionKind::Parallel);
    let c3 = canvas.add_custom_card_with_details("Step 3", ExecutionKind::Parallel);
    let c4 = canvas.add_custom_card_with_details("Step 4", ExecutionKind::Parallel);
    let c5 = canvas.add_custom_card_with_details("Step 5", ExecutionKind::Parallel);

    canvas.connect(&c1, &c2);
    canvas.connect(&c2, &c3);
    canvas.connect(&c2, &c4);
    canvas.connect(&c2, &c5);

    // Select parallel Card 3 and press 'l' -> opens popup asking card number for valid acyclic targets (4 and 5 only)
    canvas.selected_card_id = Some(c3.clone());
    let open_act = canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_linking());
    assert!(matches!(open_act, CanvasAction::StatusMessage(msg) if msg.contains("Select target card number")));

    let cand_nums: Vec<usize> = canvas.link_candidates.iter().map(|c| c.number).collect();
    assert_eq!(cand_nums, vec![4, 5], "Only acyclic targets 4 and 5 must be numbered");

    let popup_text = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(popup_text.contains("Link Card Target"));
    assert!(popup_text.contains("[4] Task 4"));
    assert!(popup_text.contains("[5] Task 5"));
    assert!(!popup_text.contains("[1] Task 1"));
    assert!(!popup_text.contains("[2] Task 2"));
    assert!(!popup_text.contains("[3] Task 3"));

    // Typing a cycle-forming card number (2) is rejected and keeps popup open
    canvas.handle_key(KeyCode::Char('2'), KeyModifiers::empty());
    let bad_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(canvas.is_linking());
    assert!(matches!(bad_act, CanvasAction::StatusMessage(msg) if msg.contains("cycles are not allowed")));

    // Typing '5' + Enter selects Card 5 and asks New Session or Continue Session
    canvas.handle_key(KeyCode::Char('5'), KeyModifiers::empty());
    let sess_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(canvas.is_linking());
    assert!(canvas.is_selecting_link_session());
    assert!(matches!(sess_act, CanvasAction::StatusMessage(ref msg) if msg.contains("New Session") && msg.contains("Continue Session")));
    let sess_popup = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(sess_popup.contains("Link Session"));
    assert!(sess_popup.contains("▶ [1] Continue Session"));
    assert!(sess_popup.contains("[2] New Session"));

    // Down selects New Session + Enter -> links Card 3 -> Card 5 (not Card 4!) and closes popup
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    let ok_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert!(matches!(ok_act, CanvasAction::StatusMessage(ref msg) if msg.contains("Linked") && msg.contains("New Session")));
    assert!(canvas.edges.iter().any(|e| e.from_id == c3 && e.to_id == c5 && e.session_mode == LinkSessionMode::New));
    assert!(!canvas.edges.iter().any(|e| e.from_id == c3 && e.to_id == c4));

    // Delete Cards 1 & 2, unlink remaining edges -> remaining parallel Cards 3, 4, 5 keep numbers 3, 4, 5
    canvas.selected_card_id = Some(c1.clone());
    canvas.delete_selected();
    canvas.selected_card_id = Some(c2.clone());
    canvas.delete_selected();
    canvas.disconnect_all();

    canvas.selected_card_id = Some(c3.clone());
    canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_linking());
    let rem_nums: Vec<usize> = canvas.link_candidates.iter().map(|c| c.number).collect();
    assert_eq!(rem_nums, vec![4, 5]);

    // Arrow Down selects [5] Card 5, Esc cancels without linking, re-open and click row links Card 4 after clicking session row
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.link_selected_index, 1);
    let cancel_act = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert!(matches!(cancel_act, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    assert_eq!(canvas.edges.len(), 0);

    canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    let lines = render_canvas(&canvas, area);
    let row_4 = lines
        .iter()
        .enumerate()
        .find_map(|(r, l)| l.to_string().find("[4] Task 4").map(|c| (c as u16 + 1, r as u16)))
        .expect("Rendered popup must show [4] Task 4 row");
    let click_target = canvas.handle_mouse_down(row_4.0, row_4.1, area);
    assert!(canvas.is_selecting_link_session());
    assert!(matches!(click_target, CanvasAction::StatusMessage(ref msg) if msg.contains("New Session") && msg.contains("Continue Session")));

    let sess_lines = render_canvas(&canvas, area);
    let cont_row = sess_lines
        .iter()
        .enumerate()
        .find_map(|(r, l)| l.to_string().find("[1] Continue Session").map(|c| (c as u16 + 1, r as u16)))
        .expect("Rendered popup must show [1] Continue Session row");
    let click_act = canvas.handle_mouse_down(cont_row.0, cont_row.1, area);
    assert!(!canvas.is_linking());
    assert!(matches!(click_act, CanvasAction::StatusMessage(ref msg) if msg.contains("Linked") && msg.contains("Continue Session")));
    assert!(canvas.edges.iter().any(|e| e.from_id == c3 && e.to_id == c4 && e.session_mode == LinkSessionMode::Continue));
}
