use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::engine::AgentFlowCanvas;
use vimai::flow_canvas::render::render_canvas;

fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

fn find_card_header_coords(lines: &[String], needle: &str) -> Option<(u16, u16)> {
    for (row, line) in lines.iter().enumerate() {
        if row >= 2 && row < lines.len().saturating_sub(4) {
            if let Some(byte_idx) = line.find(needle) {
                let col = line[..byte_idx].chars().count() as u16;
                return Some((col, row as u16));
            }
        }
    }
    None
}

#[test]
fn test_ui_arrow_keys_navigate_cards_without_moving_them() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 50);

    canvas.selected_card_id = Some("spec".to_string());
    let spec_orig = (
        canvas.get_card("spec").unwrap().x,
        canvas.get_card("spec").unwrap().y,
    );

    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(
        (
            canvas.get_card("spec").unwrap().x,
            canvas.get_card("spec").unwrap().y,
        ),
        spec_orig
    );

    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("code_impl"));
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("sec_audit"));

    let sec_y = canvas.get_card("sec_audit").unwrap().y as usize;
    let lines = render_to_strings(&canvas, area);
    assert!(lines[sec_y].contains("┏━"), "Newly navigated card must render highlighted border");

    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));
}

#[test]
fn test_ui_arrow_keys_card_movement_and_rendered_displacement() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 50);

    let initial_lines = render_to_strings(&canvas, area);
    let (orig_title_x, orig_title_y) = find_card_header_coords(&initial_lines, "Feature Specification")
        .expect("Card title 'Feature Specification' must be visible in rendered output");

    let spec_card = canvas.get_card("spec").expect("spec card exists").clone();
    let orig_x = spec_card.x;
    let orig_y = spec_card.y;

    canvas.selected_card_id = Some("spec".to_string());
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());

    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 1);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);

    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 1);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 1);

    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 1);

    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);

    for _ in 0..8 {
        canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    }
    for _ in 0..5 {
        canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    }

    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 8);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 5);

    let moved_lines = render_to_strings(&canvas, area);
    let (new_title_x, new_title_y) = find_card_header_coords(&moved_lines, "Feature Specification")
        .expect("Card title 'Feature Specification' must be visible after movement");

    assert_eq!(new_title_x, orig_title_x + 8, "Rendered column must shift by exact +8 offset");
    assert_eq!(new_title_y, orig_title_y + 5, "Rendered row must shift by exact +5 offset");

    let corner_row = (canvas.get_card("spec").unwrap().y) as usize;
    assert!(moved_lines[corner_row].contains("┏━"), "Bold border ┏━ must be at shifted row");

    for _ in 0..8 {
        canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    }
    for _ in 0..5 {
        canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    }

    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);

    let restored_lines = render_to_strings(&canvas, area);
    let (res_title_x, res_title_y) = find_card_header_coords(&restored_lines, "Feature Specification")
        .expect("Card title must be visible after restore");
    assert_eq!(res_title_x, orig_title_x);
    assert_eq!(res_title_y, orig_title_y);

    canvas.handle_key(KeyCode::Right, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 3);
    canvas.handle_key(KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 3);
    canvas.handle_key(KeyCode::Left, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    canvas.handle_key(KeyCode::Up, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);
}

#[test]
fn test_ui_arrow_keys_boundary_clamping() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 120, 35);
    let _ = render_to_strings(&canvas, area);

    canvas.selected_card_id = Some("spec".to_string());
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());

    for _ in 0..100 {
        canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    }
    let card_top = canvas.get_card("spec").unwrap().y;
    assert!(card_top >= 2, "Card Y cannot move past top boundary (expected >= 2, got {})", card_top);

    for _ in 0..100 {
        canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    }
    let card_left = canvas.get_card("spec").unwrap().x;
    assert!(card_left >= 1, "Card X cannot move past left boundary (expected >= 1, got {})", card_left);

    for _ in 0..200 {
        canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    }
    for _ in 0..200 {
        canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    }
    let card_right = canvas.get_card("spec").unwrap().x;
    let card_bottom = canvas.get_card("spec").unwrap().y;

    let max_w = canvas.viewport_width.get().saturating_sub(6).max(40);
    let max_h = canvas.viewport_height.get().saturating_sub(6).max(20);

    assert!(card_right <= max_w, "Card X clamped at max_w: {} <= {}", card_right, max_w);
    assert!(card_bottom <= max_h, "Card Y clamped at max_h: {} <= {}", card_bottom, max_h);
}
