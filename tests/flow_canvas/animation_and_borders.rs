use ratatui::layout::Rect;

use vimai::flow_canvas::card::{CardStatus, ExecutionKind, FlowCard};
use vimai::flow_canvas::edge::LinkSessionMode;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_cloned_dual_balls_travel_top_and_bottom_of_active_card() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    // Make spec card active / running
    let spec = canvas.get_card_mut("spec").unwrap();
    spec.status = CardStatus::Running { progress: 50 };
    let cx = spec.x as usize;
    let cy = spec.y as usize;
    let cw = spec.width as usize;
    let ch = spec.height as usize;

    // Advance anim_tick to mid-transit (1 <= offset < cw - 1)
    let offset = 4;
    assert!(offset < cw.saturating_sub(1));
    canvas.anim_tick = offset;

    let lines = render_canvas(&canvas, area);

    let get_char_at = |x: usize, y: usize| -> Option<char> {
        if y >= lines.len() {
            return None;
        }
        let line = &lines[y];
        let mut cur_x = 0;
        for span in &line.spans {
            for ch in span.content.chars() {
                let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
                if cur_x <= x && x < cur_x + w {
                    return Some(ch);
                }
                cur_x += w;
            }
        }
        None
    };

    let top_y = cy;
    let bot_y = cy + ch - 1;
    let ball_x = cx + offset;

    // Both top border line and bottom border line must simultaneously contain the cloned ball '●'
    let top_char = get_char_at(ball_x, top_y);
    let bot_char = get_char_at(ball_x, bot_y);

    assert_eq!(top_char, Some('●'), "Top border line should contain the animated ball '●'");
    assert_eq!(bot_char, Some('●'), "Bottom border line should simultaneously contain the cloned ball '●'");
}

#[test]
fn test_card_border_colors_by_status_and_disabled() {
    use ratatui::style::Color;

    let mut card = FlowCard::new(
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

    // 1. In queue (Pending / Queued) -> Blue
    card.status = CardStatus::Pending;
    assert_eq!(card.border_color(), Color::Blue);
    card.status = CardStatus::Queued;
    assert_eq!(card.border_color(), Color::Blue);

    // 2. In progress (Running) -> Yellow
    card.status = CardStatus::Running { progress: 42 };
    assert_eq!(card.border_color(), Color::Yellow);

    // 3. Done (Complete) -> Green
    card.status = CardStatus::Complete;
    assert_eq!(card.border_color(), Color::Green);

    // 4. Failed -> Red
    card.status = CardStatus::Failed;
    assert_eq!(card.border_color(), Color::Red);

    // 5. Disabled (CardStatus::Disabled or is_disabled = true) -> Green
    card.status = CardStatus::Disabled;
    assert_eq!(card.border_color(), Color::Green);

    card.status = CardStatus::Running { progress: 50 };
    card.is_disabled = true;
    assert_eq!(card.border_color(), Color::Green);

    // Verify rendered border styling in canvas
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    // Spec card starts as Pending (In queue) -> border should be Blue
    let lines = render_canvas(&canvas, area);
    let spec = canvas.get_card("spec").unwrap();
    let top_y = spec.y as usize;
    let left_x = spec.x as usize;

    let span_at = |lines: &[ratatui::text::Line], x: usize, y: usize| -> Option<ratatui::style::Style> {
        if y >= lines.len() { return None; }
        let mut cur_x = 0;
        for span in &lines[y].spans {
            let w = unicode_width::UnicodeWidthStr::width(span.content.as_ref());
            if cur_x <= x && x < cur_x + w {
                return Some(span.style);
            }
            cur_x += w;
        }
        None
    };

    let style = span_at(&lines, left_x, top_y).expect("top-left border span must exist");
    assert_eq!(style.fg, Some(Color::Blue), "In-queue card border should be Blue");

    // Spec card running -> border should be Yellow
    canvas.get_card_mut("spec").unwrap().status = CardStatus::Running { progress: 50 };
    let lines_running = render_canvas(&canvas, area);
    let style_running = span_at(&lines_running, left_x, top_y).expect("running border span must exist");
    assert_eq!(style_running.fg, Some(Color::Yellow), "Running card border should be Yellow");

    // Spec card complete -> border should be Green
    canvas.get_card_mut("spec").unwrap().status = CardStatus::Complete;
    let lines_complete = render_canvas(&canvas, area);
    let style_complete = span_at(&lines_complete, left_x, top_y).expect("complete border span must exist");
    assert_eq!(style_complete.fg, Some(Color::Green), "Complete card border should be Green");

    // Spec card failed -> border should be Red
    canvas.get_card_mut("spec").unwrap().status = CardStatus::Failed;
    let lines_failed = render_canvas(&canvas, area);
    let style_failed = span_at(&lines_failed, left_x, top_y).expect("failed border span must exist");
    assert_eq!(style_failed.fg, Some(Color::Red), "Failed card border should be Red");

    // Spec card disabled -> border should be Green
    canvas.get_card_mut("spec").unwrap().is_disabled = true;
    let lines_disabled = render_canvas(&canvas, area);
    let style_disabled = span_at(&lines_disabled, left_x, top_y).expect("disabled border span must exist");
    assert_eq!(style_disabled.fg, Some(Color::Green), "Disabled card border should be Green");

    // Independent (unlinked or fresh-linked) pending cards have Blue borders; shared-linked pending cards have Cyan borders
    let mut sess_canvas = AgentFlowCanvas::new_empty();
    let s1 = sess_canvas.add_custom_card_with_details("Root", ExecutionKind::Parallel);
    let s2 = sess_canvas.add_custom_card_with_details("Shared Child", ExecutionKind::Parallel);
    let s3 = sess_canvas.add_custom_card_with_details("Fresh Child", ExecutionKind::Parallel);
    let s4 = sess_canvas.add_custom_card_with_details("Unlinked", ExecutionKind::Parallel);
    sess_canvas.connect_with_session(&s1, &s2, LinkSessionMode::Continue);
    sess_canvas.connect_with_session(&s2, &s3, LinkSessionMode::New);
    sess_canvas.selected_card_id = None;
    let sess_lines = render_canvas(&sess_canvas, area);

    let border_fg = |id: &str| {
        let c = sess_canvas.get_card(id).unwrap();
        span_at(&sess_lines, c.x as usize, c.y as usize).and_then(|s| s.fg)
    };
    assert_eq!(border_fg(&s1), Some(Color::Blue), "Root independent card border should be Blue");
    assert_eq!(border_fg(&s2), Some(Color::Cyan), "Shared-session linked card border should be Cyan");
    assert_eq!(border_fg(&s3), Some(Color::Blue), "Fresh-session linked card border should be Blue");
    assert_eq!(border_fg(&s4), Some(Color::Blue), "Unlinked independent card border should be Blue");

    // Status colors still override idle border color on shared cards when running
    sess_canvas.get_card_mut(&s2).unwrap().status = CardStatus::Running { progress: 50 };
    let running_lines = render_canvas(&sess_canvas, area);
    let s2_card = sess_canvas.get_card(&s2).unwrap();
    let s2_running_fg = span_at(&running_lines, s2_card.x as usize, s2_card.y as usize).and_then(|s| s.fg);
    assert_eq!(s2_running_fg, Some(Color::Yellow));
}

#[test]
fn test_toolbar_disconnect_button_and_parallel_mode() {
    use vimai::flow_canvas::card::ExecutionKind;

    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_details("Task 1", ExecutionKind::Parallel);
    let id2 = canvas.add_custom_card_with_details("Task 2", ExecutionKind::Parallel);

    // Connect sequentially: id2 becomes Sequential
    canvas.connect_sequential(&id1, &id2);
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);

    // Click Unlink button on toolbar with id1 selected to disconnect its right-side cards
    canvas.selected_card_id = Some(id1.clone());
    let area = Rect::new(0, 0, 160, 40);
    let lines = render_canvas(&canvas, area);
    let (unlink_x, unlink_y) = lines.iter().enumerate().find_map(|(row, l)| {
        l.to_string().find("[Unlink (u)]").map(|c| (c as u16 + 2, row as u16))
    }).unwrap();
    let action = canvas.handle_mouse_down(unlink_x, unlink_y, area);
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Unlinked right-side cards")));

    // Edge removed and id2 reverted to Parallel
    assert_eq!(canvas.edges.len(), 0);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Parallel);

    // Check rendered toolbar text contains Unlink
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined.contains("Unlink (u)"));
}
