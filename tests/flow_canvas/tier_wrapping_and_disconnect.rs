use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::edge::FlowEdge;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

use vimai::flow_canvas::card::ExecutionKind;
#[test]
fn test_rearrange_wraps_sequential_cards_across_multiple_tiers_when_exceeding_canvas_width() {
    
    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    // Create 7 sequential cards: c0 -> c1 -> c2 -> c3 -> c4 -> c5 -> c6
    let mut card_ids = Vec::new();
    for i in 1..=7 {
        let title = format!("Card {}", i);
        let cid = canvas.add_custom_card_with_details(
            &title,
            ExecutionKind::Parallel,
        );
        card_ids.push(cid);
    }

    for i in 0..6 {
        canvas.connect_sequential(&card_ids[i], &card_ids[i + 1]);
    }

    assert_eq!(canvas.cards.len(), 7);
    assert_eq!(canvas.edges.len(), 6);

    // Trigger rearrange
    let action = canvas.rearrange_cards();
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // On a 120-wide canvas, max 3 columns fit per row tier (indices 0, 1, 2)
    // Tier 0: cards 0, 1, 2 (x = 4, 42, 80; y = 4)
    // Tier 1: cards 3, 4, 5 (x = 4, 42, 80; y = 15)
    // Tier 2: card 6 (x = 4; y = 26)
    let c0 = canvas.get_card(&card_ids[0]).unwrap();
    let c1 = canvas.get_card(&card_ids[1]).unwrap();
    let c2 = canvas.get_card(&card_ids[2]).unwrap();
    let c3 = canvas.get_card(&card_ids[3]).unwrap();
    let c4 = canvas.get_card(&card_ids[4]).unwrap();
    let c5 = canvas.get_card(&card_ids[5]).unwrap();
    let c6 = canvas.get_card(&card_ids[6]).unwrap();

    assert_eq!(c0.x, 4);
    assert_eq!(c0.y, 4);
    assert_eq!(c1.x, 42);
    assert_eq!(c1.y, 4);
    assert_eq!(c2.x, 80);
    assert_eq!(c2.y, 4);

    // Tier 1 wraps to start_x = 4 at lower y
    assert_eq!(c3.x, 4);
    assert_eq!(c3.y, 15);
    assert_eq!(c4.x, 42);
    assert_eq!(c4.y, 15);
    assert_eq!(c5.x, 80);
    assert_eq!(c5.y, 15);

    // Tier 2 wraps to start_x = 4 at lower y
    assert_eq!(c6.x, 4);
    assert_eq!(c6.y, 26);

    // Ensure ALL cards stay within canvas width
    for card in &canvas.cards {
        assert!(
            card.x + card.width <= 120,
            "Card [{}] at x={} + width={} exceeds canvas width 120",
            card.title,
            card.x,
            card.width
        );
    }

    // Verify rendering renders without panic and contains all 7 cards
    let area = Rect::new(0, 0, 120, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    for i in 1..=7 {
        assert!(
            combined.contains(&format!("Card {}", i)),
            "Rendered canvas should contain Card {}",
            i
        );
    }
}

#[test]
fn test_rearrange_wraps_disconnected_cards_in_grid() {
    
    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    for i in 1..=7 {
        let title = format!("Task {}", i);
        canvas.add_custom_card_with_details(
            &title,
            ExecutionKind::Parallel,
        );
    }

    assert_eq!(canvas.cards.len(), 7);
    assert_eq!(canvas.edges.len(), 0);

    let action = canvas.rearrange_cards();
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("grid")));

    // 7 cards in 3 columns grid:
    // Row 0: cards 0, 1, 2 (x = 4, 42, 80; y = 4)
    // Row 1: cards 3, 4, 5 (x = 4, 42, 80; y = 12)
    // Row 2: card 6 (x = 4; y = 20)
    assert_eq!(canvas.cards[0].x, 4);
    assert_eq!(canvas.cards[0].y, 4);
    assert_eq!(canvas.cards[1].x, 42);
    assert_eq!(canvas.cards[1].y, 4);
    assert_eq!(canvas.cards[2].x, 80);
    assert_eq!(canvas.cards[2].y, 4);

    assert_eq!(canvas.cards[3].x, 4);
    assert_eq!(canvas.cards[3].y, 12);
    assert_eq!(canvas.cards[4].x, 42);
    assert_eq!(canvas.cards[4].y, 12);
    assert_eq!(canvas.cards[5].x, 80);
    assert_eq!(canvas.cards[5].y, 12);

    assert_eq!(canvas.cards[6].x, 4);
    assert_eq!(canvas.cards[6].y, 20);

    for card in &canvas.cards {
        assert!(card.x + card.width <= 120);
    }
}

#[test]
fn test_wire_path_routing_across_wrapped_tiers() {
    // Edge from c2 (Tier 0 col 2, x1=109, y1=8) to c3 (Tier 1 col 0, x2=4, y2=19)
    let path = FlowEdge::compute_wire_path(109, 8, 4, 19);
    assert!(!path.is_empty());

    let last = path.last().unwrap();
    assert_eq!(last.2, '►');
    assert_eq!(last.1, 19);

    // Midpoint gutter ym must be strictly between y1+1 (9) and y2-3 (16)
    let gutter_ys: Vec<u16> = path.iter().filter(|(_, _, ch)| *ch == '─').map(|(_, y, _)| *y).collect();
    assert!(!gutter_ys.is_empty());
    for ym in gutter_ys {
        if ym != 8 && ym != 19 {
            assert!(ym > 8 && ym < 19, "Gutter y {} must be between 8 and 19", ym);
        }
    }
}

#[test]
fn test_rename_card_via_api_keys_and_toolbar() {
    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card();
    assert_eq!(canvas.get_card(&id1).unwrap().title, "Task 1");

    // 1. Rename via API
    canvas.rename_selected("Data Ingest");
    assert_eq!(canvas.get_card(&id1).unwrap().title, "Data Ingest");

    // 2. Start renaming via KeyCode::F(2)
    let action = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Type new card name")));

    // Type new title "API Parser"
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());

    for ch in "API Parser".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    // Confirm with Enter
    let confirm_action = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(confirm_action, CanvasAction::StatusMessage(msg) if msg.contains("API Parser")));
    assert_eq!(canvas.get_card(&id1).unwrap().title, "API Parser");

    // 3. Rename via toolbar button click
    let area = Rect::new(0, 0, 160, 40);
    let lines = render_canvas(&canvas, area);
    let (rename_x, rename_y) = lines.iter().enumerate().find_map(|(row, l)| {
        l.to_string().find("[Rename Card (F2)]").map(|c| (c as u16 + 2, row as u16))
    }).unwrap();
    let click_rename = canvas.handle_mouse_down(rename_x, rename_y, area);
    assert!(canvas.is_renaming());
    assert!(matches!(click_rename, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert_eq!(canvas.get_card(&id1).unwrap().title, "API Parser");
}

#[test]
fn test_disconnect_only_disconnects_right_side_downstream_cards() {
    
    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_details("Task 1", ExecutionKind::Parallel);
    canvas.rename_selected("Card A");
    let id2 = canvas.add_custom_card_with_details("Task 2", ExecutionKind::Parallel);
    canvas.rename_selected("Card B");
    let id3 = canvas.add_custom_card_with_details("Task 3", ExecutionKind::Parallel);
    canvas.rename_selected("Card C");

    // Chain: Card A ──► Card B ──► Card C
    canvas.connect_sequential(&id1, &id2);
    canvas.connect_sequential(&id2, &id3);

    assert_eq!(canvas.edges.len(), 2);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);
    assert_eq!(canvas.get_card(&id3).unwrap().execution_kind, ExecutionKind::Sequential);

    // Select the middle card: Card B
    canvas.selected_card_id = Some(id2.clone());

    // Disconnect: should ONLY disconnect right-side cards (Card B ──► Card C)
    // and MUST PRESERVE incoming left-side card connection (Card A ──► Card B)
    let action = canvas.handle_key(KeyCode::Char('d'), KeyModifiers::empty());
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Unlinked right-side cards from [Card B]")));

    // 1 edge left: Card A ──► Card B
    assert_eq!(canvas.edges.len(), 1);
    let remaining_edge = &canvas.edges[0];
    assert_eq!(remaining_edge.from_id, id1);
    assert_eq!(remaining_edge.to_id, id2);

    // Card B still has incoming connection, so it remains Sequential
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);

    // Card C lost its incoming connection from Card B, so it reverts to Parallel
    assert_eq!(canvas.get_card(&id3).unwrap().execution_kind, ExecutionKind::Parallel);
}
