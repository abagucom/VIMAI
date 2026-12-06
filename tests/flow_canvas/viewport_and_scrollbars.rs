use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::engine::AgentFlowCanvas;

use vimai::flow_canvas::card::ExecutionKind;
use vimai::flow_canvas::render::render_canvas;
#[test]
fn test_rearrange_keeps_connected_dag_and_independent_cards_on_screen() {
        
    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 179, 44);
    canvas.set_viewport(area.width, area.height);

    // 6-card connected chain (Node 1 -> ... -> Node 6) + 5 independent cards (Card 7..Card 11)
    let mut chain = Vec::new();
    for i in 1..=6 {
        let id = canvas.add_custom_card_with_details("", ExecutionKind::Parallel);
        canvas.get_card_mut(&id).unwrap().title = format!("Node {}", i);
        chain.push(id);
    }
    for pair in chain.windows(2) {
        canvas.connect_sequential(&pair[0], &pair[1]);
    }
    let mut independents = Vec::new();
    for i in 7..=11 {
        let id = canvas.add_custom_card_with_details("", ExecutionKind::Parallel);
        canvas.get_card_mut(&id).unwrap().title = format!("Card {}", i);
        independents.push(id);
    }

    canvas.rearrange_cards();

    // Connected chain starts at top row (Node 1..Node 4 at y=4, Node 5..Node 6 wrapped below)
    for id in &chain[..4] {
        assert_eq!(canvas.get_card(id).unwrap().y, 4);
    }
    assert_eq!(canvas.get_card(&chain[4]).unwrap().y, canvas.get_card(&chain[5]).unwrap().y);
    assert!(canvas.get_card(&chain[4]).unwrap().y > 10);

    // Independent cards pack horizontally into columns across the grid instead of stacking into Column 0
    assert_eq!(canvas.get_card(&independents[0]).unwrap().y, canvas.get_card(&independents[1]).unwrap().y);
    assert_eq!(canvas.get_card(&independents[0]).unwrap().y, canvas.get_card(&independents[2]).unwrap().y);
    assert_eq!(canvas.get_card(&independents[0]).unwrap().y, canvas.get_card(&independents[3]).unwrap().y);
    assert!(canvas.get_card(&independents[1]).unwrap().x > canvas.get_card(&independents[0]).unwrap().x);

    // Every single card stays completely inside the drawable screen bounds (above Card Bar at height - 3)
    for card in &canvas.cards {
        assert!(
            card.x + card.width <= area.width,
            "Card {} overflows width: {} + {} > {}",
            card.title, card.x, card.width, area.width
        );
        assert!(
            card.y + card.height <= area.height - 3,
            "Card {} overflows height: {} + {} > {}",
            card.title, card.y, card.height, area.height - 3
        );
    }

    let rendered = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    for i in 1..=6 {
        assert!(rendered.contains(&format!("Node {}", i)), "Missing Node {}", i);
    }
    for i in 7..=11 {
        assert!(rendered.contains(&format!("Card {}", i)), "Missing Card {}", i);
    }

    // Tight viewport triggers compact multi-column/vertical packing (5 cols at x = 4, 38, 72, 106, 140)
    for i in 12..=15 {
        let id = canvas.add_custom_card_with_details("", ExecutionKind::Parallel);
        canvas.get_card_mut(&id).unwrap().title = format!("Card {}", i);
        independents.push(id);
    }
    canvas.set_viewport(179, 38);
    canvas.rearrange_cards();
    assert_eq!(canvas.get_card(&chain[4]).unwrap().y, 4, "Compact mode fits 5th chain node onto Tier 0");
    for card in &canvas.cards {
        assert!(
            card.y + card.height <= 35,
            "Compact mode keeps Card {} inside 38-row height (y={}, h={})",
            card.title, card.y, card.height
        );
    }
}

#[test]
fn test_canvas_renders_scrollbars_and_arrow_keys_scroll_offscreen_cards_into_view() {
        
    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 120, 26);
    canvas.set_viewport(area.width, area.height);

    // Create 18 cards so grid spans below height=26, plus move/add one far to the right
    let mut ids = Vec::new();
    for i in 1..=18 {
        let id = canvas.add_custom_card_with_details("", ExecutionKind::Parallel);
        canvas.get_card_mut(&id).unwrap().title = format!("CardTitle {}", i);
        ids.push(id);
    }
    let far_right_id = ids[2].clone();
    canvas.get_card_mut(&far_right_id).unwrap().title = "FarRightNode".to_string();
    canvas.get_card_mut(&far_right_id).unwrap().x = 180;
    canvas.get_card_mut(&far_right_id).unwrap().y = 4;

    let deep_bottom_id = ids[17].clone();
    canvas.get_card_mut(&deep_bottom_id).unwrap().title = "DeepBottomNode".to_string();

    // Start at top-left card
    canvas.selected_card_id = Some(ids[0].clone());
    canvas.ensure_selected_visible();
    assert_eq!(canvas.scroll_x, 0);
    assert_eq!(canvas.scroll_y, 0);

    // Verify BOTH vertical (rightmost col) and horizontal (height - 4 row) scrollbars render
    let lines_initial: Vec<String> = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect();
    let m = canvas.scroll_metrics_for(area.width, area.height);
    assert!(m.max_scroll_x > 0);
    assert!(m.max_scroll_y > 0);
    assert_eq!(lines_initial[m.content_top as usize].chars().last(), Some('▲'));
    assert_eq!(lines_initial[(m.hbar_y - 1) as usize].chars().last(), Some('▼'));
    assert!(lines_initial[m.hbar_y as usize].starts_with('◄'));
    assert!(lines_initial[m.hbar_y as usize].ends_with("►┘"));

    let initial_text = lines_initial.join("\n");
    assert!(initial_text.contains("CardTitle 1"));
    assert!(!initial_text.contains("DeepBottomNode"));
    assert!(!initial_text.contains("FarRightNode"));

    // Navigate using ONLY Right arrow key from top-left to FarRightNode -> auto-scrolls horizontally
    while canvas.selected_card_id.as_deref() != Some(far_right_id.as_str()) {
        canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    }
    assert!(canvas.scroll_x > 0, "Horizontal scroll must advance to reveal FarRightNode");
    let right_text: String = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(right_text.contains("FarRightNode"), "FarRightNode must be visible on screen after Right arrow navigation");

    // Navigate using Down arrows down to DeepBottomNode -> auto-scrolls vertically
    for _ in 0..10 {
        if canvas.selected_card_id.as_deref() == Some(deep_bottom_id.as_str()) {
            break;
        }
        canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    }
    while canvas.selected_card_id.as_deref() != Some(deep_bottom_id.as_str()) {
        canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    }
    assert!(canvas.scroll_y > 0, "Vertical scroll must advance to reveal DeepBottomNode");
    let bottom_text: String = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(bottom_text.contains("DeepBottomNode"), "DeepBottomNode must be visible on screen after Down/Tab navigation");

    // Clicking on DeepBottomNode at its scrolled screen coordinates selects it cleanly
    let deep_screen = {
        let c = canvas.get_card(&deep_bottom_id).unwrap();
        (c.x - canvas.scroll_x + 2, c.y - canvas.scroll_y + 2)
    };
    canvas.selected_card_id = None;
    canvas.handle_mouse_down(deep_screen.0, deep_screen.1, area);
    assert_eq!(canvas.selected_card_id.as_deref(), Some(deep_bottom_id.as_str()));

    // Scroll back up via ▲ / ◄ scrollbar arrows and verify top card returns to view
    for _ in 0..20 {
        canvas.handle_mouse_down(m.vbar_x, m.content_top, area);
        canvas.handle_mouse_down(0, m.hbar_y, area);
    }
    assert_eq!(canvas.scroll_x, 0);
    assert_eq!(canvas.scroll_y, 0);
    let back_top: String = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(back_top.contains("CardTitle 1"));
}
