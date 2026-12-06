use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::CardKind;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, ZoomLevel};
use vimai::flow_canvas::render::render_canvas;

fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

fn find_rendered_needle(lines: &[String], needle: &str) -> Option<(u16, u16)> {
    for (row, line) in lines.iter().enumerate() {
        if let Some(col) = line.find(needle) {
            return Some((col as u16, row as u16));
        }
    }
    None
}

fn click_rendered_button(
    canvas: &mut AgentFlowCanvas,
    area: Rect,
    button_text: &str,
) -> CanvasAction {
    let lines = render_to_strings(canvas, area);
    let (col, row) = find_rendered_needle(&lines, button_text)
        .unwrap_or_else(|| panic!("Button '{}' not found in rendered canvas:\n{}", button_text, lines.join("\n")));
    let click_col = col + (button_text.len() as u16).min(3);
    canvas.handle_mouse_down(click_col, row, area)
}

#[test]
fn test_ui_top_bar_all_buttons_render_mouse_clicks_and_shortcuts() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    let initial_lines = render_to_strings(&canvas, area);
    let top_toolbar = initial_lines[..5].join("\n");

    assert!(top_toolbar.contains("Flow Bar:"));
    assert!(top_toolbar.contains("[Run Flow (r)]"));
    assert!(top_toolbar.contains("[New Card (n)]"));
    assert!(top_toolbar.contains("[If (i)]"));
    assert!(top_toolbar.contains("[Loop (f)]"));
    assert!(top_toolbar.contains("[Zoom+ (+)]"));
    assert!(top_toolbar.contains("[Zoom- (-)]"));
    assert!(top_toolbar.contains("[100% (0)]"));
    assert!(top_toolbar.contains("[Rearrange (a)]"));
    assert!(!top_toolbar.contains("[Rename Flow (F3)]"));
    assert!(top_toolbar.contains("[Delete Flow (disabled)]"));
    assert!(!top_toolbar.contains("[Edit (e)]"));
    assert!(!top_toolbar.contains("[Session (s)]"));
    assert!(!top_toolbar.contains("[Link (l)]"));
    assert!(!top_toolbar.contains("[Unlink (u)]"));

    let click_run = click_rendered_button(&mut canvas, area, "[Run Flow (r)]");
    assert!(matches!(click_run, CanvasAction::StatusMessage(msg) if msg.contains("Flow run started")));
    assert!(canvas.is_running);
    canvas.is_running = false;
    let key_run = canvas.handle_key(KeyCode::Char('r'), KeyModifiers::empty());
    assert!(matches!(key_run, CanvasAction::StatusMessage(msg) if msg.contains("Flow run started")));
    assert!(canvas.is_running);
    canvas.is_running = false;

    let before_count = canvas.cards.len();
    let click_add = click_rendered_button(&mut canvas, area, "[New Card (n)]");
    assert!(matches!(click_add, CanvasAction::StatusMessage(msg) if msg.contains("Added new card")));
    assert_eq!(canvas.cards.len(), before_count + 1);
    let key_add = canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert!(matches!(key_add, CanvasAction::StatusMessage(msg) if msg.contains("Added new card")));
    assert_eq!(canvas.cards.len(), before_count + 2);

    let click_if = click_rendered_button(&mut canvas, area, "[If (i)]");
    assert!(matches!(click_if, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));
    assert_eq!(canvas.selected_card().unwrap().card_kind, CardKind::Condition);
    canvas.selected_card_id = None;
    let cards_before_if = canvas.cards.len();
    let key_if = canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(matches!(key_if, CanvasAction::StatusMessage(msg) if msg.contains("If card")));
    assert_eq!(canvas.cards.len(), cards_before_if + 1);

    let click_loop = click_rendered_button(&mut canvas, area, "[Loop (f)]");
    assert!(matches!(click_loop, CanvasAction::StatusMessage(msg) if msg.contains("[LOOP]")));
    assert_eq!(canvas.selected_card().unwrap().card_kind, CardKind::Loop);
    canvas.selected_card_id = None;
    let cards_before_loop = canvas.cards.len();
    let key_loop = canvas.handle_key(KeyCode::Char('f'), KeyModifiers::empty());
    assert!(matches!(key_loop, CanvasAction::StatusMessage(msg) if msg.contains("Loop card")));
    assert_eq!(canvas.cards.len(), cards_before_loop + 1);

    let zoom_before = canvas.zoom_level.percent;
    let click_zoom_in = click_rendered_button(&mut canvas, area, "[Zoom+ (+)]");
    assert!(matches!(click_zoom_in, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 10);
    let key_zoom_in = canvas.handle_key(KeyCode::Char('+'), KeyModifiers::empty());
    assert!(matches!(key_zoom_in, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 20);

    let click_zoom_out = click_rendered_button(&mut canvas, area, "[Zoom- (-)]");
    assert!(matches!(click_zoom_out, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 10);
    let key_zoom_out = canvas.handle_key(KeyCode::Char('-'), KeyModifiers::empty());
    assert!(matches!(key_zoom_out, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before);

    canvas.zoom_in();
    assert_eq!(canvas.zoom_level.percent, 110);
    let click_zoom_reset = click_rendered_button(&mut canvas, area, "[110% (0)]");
    assert!(matches!(click_zoom_reset, CanvasAction::StatusMessage(msg) if msg.contains("Zoom Reset to 100%")));
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    canvas.zoom_out();
    assert_eq!(canvas.zoom_level.percent, 90);
    let key_zoom_reset = canvas.handle_key(KeyCode::Char('0'), KeyModifiers::empty());
    assert!(matches!(key_zoom_reset, CanvasAction::StatusMessage(msg) if msg.contains("Zoom Reset to 100%")));
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);

    let click_rearrange = click_rendered_button(&mut canvas, area, "[Rearrange (a)]");
    assert!(matches!(click_rearrange, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));
    let key_rearrange = canvas.handle_key(KeyCode::Char('a'), KeyModifiers::empty());
    assert!(matches!(key_rearrange, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    let click_del_disabled = click_rendered_button(&mut canvas, area, "[Delete Flow (disabled)]");
    assert!(matches!(click_del_disabled, CanvasAction::StatusMessage(msg) if msg.contains("disabled")));

    canvas.cards.clear();
    let empty_lines = render_to_strings(&canvas, area);
    let empty_toolbar = empty_lines[..5].join("\n");
    assert!(empty_toolbar.contains("[Delete Flow]"));
    assert!(!empty_toolbar.contains("[Delete Flow (disabled)]"));

    let click_del_flow = click_rendered_button(&mut canvas, area, "[Delete Flow]");
    assert!(matches!(click_del_flow, CanvasAction::StatusMessage(msg) if msg.contains("deleted")));
    assert_eq!(canvas.flow_name, "New Flow");
}

#[test]
fn test_ui_card_bar_all_buttons_render_mouse_clicks_and_shortcuts() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    let lines = render_to_strings(&canvas, area);
    let bottom_row = area.height.saturating_sub(2) as usize;
    let card_bar_text = &lines[bottom_row];

    assert!(card_bar_text.contains("Card Bar: "));
    assert!(card_bar_text.contains("[Edit (e)]"));
    assert!(card_bar_text.contains("[Rename Card (F2)]"));
    assert!(card_bar_text.contains("[Delete Card (x)]"));
    assert!(card_bar_text.contains("[Kind (k)]"));
    assert!(card_bar_text.contains("[Link (l)]"));
    assert!(card_bar_text.contains("[Unlink (u)]"));
    assert!(card_bar_text.contains("[Run Card (Enter)]"));

    let click_edit = click_rendered_button(&mut canvas, area, "[Edit (e)]");
    assert!(canvas.is_editing());
    assert!(matches!(click_edit, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));
    let esc_edit = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    assert!(matches!(esc_edit, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    let key_edit = canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    assert!(matches!(key_edit, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let click_rename_card = click_rendered_button(&mut canvas, area, "[Rename Card (F2)]");
    assert!(canvas.is_renaming());
    assert!(matches!(click_rename_card, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    let esc_card = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(esc_card, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    let key_rename_card = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(key_rename_card, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());

    let count_before_del = canvas.cards.len();
    let click_del = click_rendered_button(&mut canvas, area, "[Delete Card (x)]");
    assert!(matches!(click_del, CanvasAction::StatusMessage(msg) if msg.contains("Removed card")));
    assert_eq!(canvas.cards.len(), count_before_del - 1);
    let key_del = canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert!(matches!(key_del, CanvasAction::StatusMessage(msg) if msg.contains("Removed card")));
    assert_eq!(canvas.cards.len(), count_before_del - 2);

    let kind_before = canvas.selected_card().unwrap().card_kind;
    let click_kind = click_rendered_button(&mut canvas, area, "[Kind (k)]");
    assert!(matches!(click_kind, CanvasAction::StatusMessage(msg) if msg.contains("kind toggled")));
    let kind_after_click = canvas.selected_card().unwrap().card_kind;
    assert_ne!(kind_before, kind_after_click);
    let key_kind = canvas.handle_key(KeyCode::Char('k'), KeyModifiers::empty());
    assert!(matches!(key_kind, CanvasAction::StatusMessage(msg) if msg.contains("kind")));
    let kind_after_key = canvas.selected_card().unwrap().card_kind;
    assert_ne!(kind_after_click, kind_after_key);

    let link_col = card_bar_text.find("[Link (l)]").expect("Card bar [Link (l)]") as u16;
    let click_card_link = canvas.handle_mouse_down(link_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_link, CanvasAction::StatusMessage(msg) if msg.contains("Linked") || msg.contains("card")));

    let unlink_col = card_bar_text.find("[Unlink (u)]").expect("Card bar [Unlink (u)]") as u16;
    let click_card_unlink = canvas.handle_mouse_down(unlink_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_unlink, CanvasAction::StatusMessage(msg) if msg.contains("Unlink") || msg.contains("connections")));

    let run_col = card_bar_text.find("[Run Card (Enter)]").expect("Card bar [Run Card (Enter)]") as u16;
    let click_card_run = canvas.handle_mouse_down(run_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_run, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));

    let sel_id = canvas.selected_card_id.clone().unwrap();
    canvas.get_card_mut(&sel_id).unwrap().status = vimai::flow_canvas::card::CardStatus::Pending;
    let key_r_ignored = canvas.handle_key(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert_eq!(key_r_ignored, CanvasAction::None);
    assert_eq!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Pending);

    let key_card_run = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(key_card_run, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));
}
