use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_loop_always_contains_initial_card_and_blocks_deleting_last() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, ExecutionKind};
    
    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 130, 42);
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

    // 1. Direct Loop creation always populates 1 default inner card
    let loop_id = canvas.add_loop_card("count=2", CardPayloadKind::Prompt);
    assert_eq!(canvas.cards.len(), 1);
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_cards.len(), 1);
    let inner1_id = canvas.get_card(&loop_id).unwrap().inner_cards[0].id.clone();

    // 2. Selecting the last inner card and pressing 'x' MUST block deletion
    canvas.selected_card_id = Some(inner1_id.clone());
    let del_act = canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert!(matches!(del_act, CanvasAction::StatusMessage(msg) if msg.contains("at least 1 card")));
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_cards.len(), 1);

    // 3. Adding inner cards via 'n' works both when Loop is selected and when an inner card is selected, and leaves them independent (Parallel, 0 inner_edges)
    canvas.selected_card_id = Some(loop_id.clone());
    let add_n_loop = canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert!(matches!(add_n_loop, CanvasAction::StatusMessage(msg) if msg.contains("inner card")));
    assert_eq!(canvas.cards.len(), 1);
    assert!(canvas.edges.is_empty());
    let loop_after_n1 = canvas.get_card(&loop_id).unwrap();
    assert_eq!(loop_after_n1.inner_cards.len(), 2);
    assert!(loop_after_n1.inner_edges.is_empty());

    // Selecting an inner card and pressing 'n' also adds an independent Parallel card inside the same Loop
    let inner2_id = canvas.selected_card_id.clone().unwrap();
    assert_eq!(canvas.get_card(&inner2_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert!(canvas.parent_loop_id_of(&inner2_id).as_deref() == Some(loop_id.as_str()));
    let add_n_inner = canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert!(matches!(add_n_inner, CanvasAction::StatusMessage(msg) if msg.contains("inner card")));
    let inner3_id = canvas.selected_card_id.clone().unwrap();
    assert_eq!(canvas.get_card(&inner3_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_cards.len(), 3);
    assert!(canvas.get_card(&loop_id).unwrap().inner_edges.is_empty());

    // Pressing 'm' still adds inside the Loop, and deleting extra inner cards works while >= 1 remain
    let add_act = canvas.handle_key(KeyCode::Char('m'), KeyModifiers::empty());
    assert!(matches!(add_act, CanvasAction::StatusMessage(msg) if msg.contains("inner card")));
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_cards.len(), 4);

    for extra in canvas
        .get_card(&loop_id)
        .unwrap()
        .inner_cards
        .iter()
        .skip(1)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>()
    {
        canvas.selected_card_id = Some(extra);
        let ok_del = canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
        assert!(matches!(ok_del, CanvasAction::StatusMessage(msg) if msg.contains("Removed card from Loop")));
    }
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_cards.len(), 1);

    // Pressing Esc exits Loop context so 'n' adds an outer card again (verified after [+ Card] below)

    // 4. Rendered Loop container must NOT display redundant "cards" count, empty "[PROMPT]", or "[+ Card]"
    let empty_loop_id = canvas.add_loop_card("", CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(empty_loop_id.clone());
    let rendered_text = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!rendered_text.contains("[+ Card]"));
    assert!(!rendered_text.contains("cards"));
    assert!(canvas.get_card(&empty_loop_id).unwrap().title.starts_with("Loop "));
    assert!(canvas.get_card(&empty_loop_id).unwrap().inner_cards[0].title.starts_with("Task "));
    canvas.delete_selected();

    // 5. Pressing Esc exits Loop context so 'n' creates an independent Parallel outer Task; converting it updates title Task -> Loop -> Task -> If
    canvas.selected_card_id = Some(loop_id.clone());
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(canvas.selected_card_id.is_none());
    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.cards.len(), 2);
    assert!(canvas.edges.is_empty());
    let task_id = canvas.selected_card_id.clone().unwrap();
    assert!(canvas.get_card(&task_id).unwrap().title.starts_with("Task "));
    assert_eq!(canvas.get_card(&task_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert!(canvas.parent_loop_id_of(&task_id).is_none());
    assert!(canvas.get_card(&task_id).unwrap().inner_cards.is_empty());

    // Pressing 'n' again while selected on an outer Task card ALSO creates an independent Parallel outer Task (no auto-link)
    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.cards.len(), 3);
    assert!(canvas.edges.is_empty());
    let outer3_id = canvas.selected_card_id.clone().unwrap();
    assert_eq!(canvas.get_card(&outer3_id).unwrap().execution_kind, ExecutionKind::Parallel);
    canvas.delete_selected();

    canvas.selected_card_id = Some(task_id.clone());
    canvas.handle_key(KeyCode::Char('f'), KeyModifiers::empty());
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Loop);
    assert!(canvas.get_card(&task_id).unwrap().title.starts_with("Loop "));
    assert_eq!(canvas.get_card(&task_id).unwrap().inner_cards.len(), 1);
    canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(canvas.get_card(&task_id).unwrap().title.starts_with("If "));

    // 6. Deleting the outer Loop container itself removes the whole Loop
    canvas.selected_card_id = Some(loop_id.clone());
    canvas.delete_selected();
    assert!(canvas.get_card(&loop_id).is_none());
}

#[test]
fn test_loop_inner_cards_independent_vs_dependent_navigation_and_bounds() {
    use vimai::flow_canvas::card::{CardPayloadKind, ExecutionKind};
    
    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 140, 44);
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

    // Outer Task + Outer Loop
    let outer_task = canvas.add_custom_card_with_details("Outer Step", ExecutionKind::Parallel);
    let loop_id = canvas.add_loop_card("count=2", CardPayloadKind::Prompt);
    let inner1 = canvas.get_card(&loop_id).unwrap().inner_cards[0].id.clone();

    // Context-aware Card Bar only shows [+ Inner (m)] for Loop/inner selection, never for regular Task
    canvas.selected_card_id = Some(outer_task.clone());
    let task_render = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(!task_render.contains("[+ Inner (m)]"));

    canvas.selected_card_id = Some(loop_id.clone());
    let loop_render = render_canvas(&canvas, area).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(loop_render.contains("[+ Inner (m)]"));
    assert!(loop_render.contains("[LOOP]"));
    assert!(!loop_render.contains("[+ Card]"));
    assert!(!loop_render.contains("cards"));

    // Add second inner card inside Loop via Card Bar [+ Inner (m)] click
    let inner_btn_pos = render_canvas(&canvas, area)
        .iter()
        .enumerate()
        .find_map(|(r, line)| line.to_string().find("[+ Inner (m)]").map(|c| (c as u16 + 1, r as u16)))
        .expect("Card Bar must render [+ Inner (m)] when Loop selected");
    canvas.handle_mouse_down(inner_btn_pos.0, inner_btn_pos.1, area);
    let loop_card = canvas.get_card(&loop_id).unwrap();
    assert_eq!(loop_card.inner_cards.len(), 2);
    let inner2 = loop_card.inner_cards[1].id.clone();

    // Dragging outer Loop via Space+Arrow translates inner cards along with Loop
    let inner1_before = (
        canvas.get_card(&inner1).unwrap().x,
        canvas.get_card(&inner1).unwrap().y,
    );
    canvas.selected_card_id = Some(loop_id.clone());
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Right, KeyModifiers::SHIFT);
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(canvas.get_card(&inner1).unwrap().x, inner1_before.0 + 3);
    assert_eq!(canvas.get_card(&inner1).unwrap().y, inner1_before.1);

    // Dragging inner card far past Loop edge clamps inner card inside Loop walls
    canvas.selected_card_id = Some(inner1.clone());
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    for _ in 0..20 {
        canvas.handle_key(KeyCode::Right, KeyModifiers::SHIFT);
    }
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    let loop_after = canvas.get_card(&loop_id).unwrap();
    let clamped_inner1 = canvas.get_card(&inner1).unwrap();
    assert!(clamped_inner1.x + clamped_inner1.width < loop_after.x + loop_after.width);
    canvas.rearrange_cards();
    let loop_card = canvas.get_card(&loop_id).unwrap();

    // Independent (unlinked): both inner cards are Parallel and inside Loop geometry
    assert!(loop_card.inner_edges.is_empty());
    assert_eq!(canvas.get_card(&inner1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&inner2).unwrap().execution_kind, ExecutionKind::Parallel);
    for inner in &loop_card.inner_cards {
        assert!(inner.x > loop_card.x);
        assert!(inner.y >= loop_card.y + 2);
        assert!(inner.x + inner.width < loop_card.x + loop_card.width);
        assert!(inner.y + inner.height < loop_card.y + loop_card.height);
    }

    // Cross-boundary linking from inner1 -> outer_task must be rejected
    assert!(canvas.connect(&inner1, &outer_task).is_none());
    let candidates = canvas.valid_link_candidates(&inner1);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].card_id, inner2);

    // Link inner1 -> inner2 -> dependent Sequential inside Loop; cycle inner2 -> inner1 rejected
    assert!(canvas.connect(&inner1, &inner2).is_some());
    assert!(canvas.connect(&inner2, &inner1).is_none());
    assert_eq!(canvas.get_card(&inner1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&inner2).unwrap().execution_kind, ExecutionKind::Sequential);

    // Arrow navigation: Down on Loop enters inner1; Right goes to inner2; Up exits back to Loop
    canvas.selected_card_id = Some(loop_id.clone());
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some(inner1.as_str()));
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some(inner2.as_str()));
    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some(inner1.as_str()));
    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some(loop_id.as_str()));

    // Unlink inner1 separates them back to independent Parallel
    canvas.selected_card_id = Some(inner1.clone());
    canvas.handle_key(KeyCode::Char('u'), KeyModifiers::empty());
    assert!(canvas.get_card(&loop_id).unwrap().inner_edges.is_empty());
    assert_eq!(canvas.get_card(&inner2).unwrap().execution_kind, ExecutionKind::Parallel);
}
