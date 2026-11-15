use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::CardKind;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState, ZoomLevel};
use vimai::flow_canvas::render::render_canvas;

/// Helper: render canvas to a vector of plain text lines.
fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

/// Helper: search all rendered lines for a substring and return its (col, row) coordinates.
fn find_rendered_needle(lines: &[String], needle: &str) -> Option<(u16, u16)> {
    for (row, line) in lines.iter().enumerate() {
        if let Some(col) = line.find(needle) {
            return Some((col as u16, row as u16));
        }
    }
    None
}

/// Helper: click a rendered button by finding its text in the rendered canvas.
fn click_rendered_button(
    canvas: &mut AgentFlowCanvas,
    area: Rect,
    button_text: &str,
) -> CanvasAction {
    let lines = render_to_strings(canvas, area);
    let (col, row) = find_rendered_needle(&lines, button_text)
        .unwrap_or_else(|| panic!("Button '{}' not found in rendered canvas:\n{}", button_text, lines.join("\n")));
    // Click near the middle of the button text for realistic hit testing
    let click_col = col + (button_text.len() as u16).min(3);
    canvas.handle_mouse_down(click_col, row, area)
}

#[test]
fn test_ui_top_bar_all_buttons_render_mouse_clicks_and_shortcuts() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    // Initial render check
    let initial_lines = render_to_strings(&canvas, area);
    let top_toolbar = initial_lines[..5].join("\n");

    // Verify all Flow Bar buttons appear in the rendered UI
    assert!(top_toolbar.contains("Flow Bar:"), "Flow Bar: prefix missing from flow toolbar");
    assert!(top_toolbar.contains("[Run Flow (r)]"), "Run Flow button missing from flow toolbar");
    assert!(top_toolbar.contains("[Add Card (n)]"), "Add Card button missing from flow toolbar");
    assert!(top_toolbar.contains("[If (i)]"), "If button missing from flow toolbar");
    assert!(top_toolbar.contains("[Loop (L)]"), "Loop button missing from flow toolbar");
    assert!(top_toolbar.contains("[Zoom+ (+)]"), "Zoom+ button missing from flow toolbar");
    assert!(top_toolbar.contains("[Zoom- (-)]"), "Zoom- button missing from flow toolbar");
    assert!(top_toolbar.contains("[100% (0)]"), "100% Zoom button missing from flow toolbar");
    assert!(top_toolbar.contains("[Rearrange (a)]"), "Rearrange button missing from flow toolbar");
    assert!(top_toolbar.contains("[Rename Flow (F3)]"), "Rename Flow button missing from flow toolbar");
    assert!(top_toolbar.contains("[Delete Flow (disabled)]"), "Delete Flow disabled button missing when cards exist");

    // Verify link, unlink, session, and edit are removed from Flow Bar
    assert!(!top_toolbar.contains("[Edit (e)]"), "Edit must be removed from Flow Bar");
    assert!(!top_toolbar.contains("[Session (s)]"), "Session must be removed from Flow Bar");
    assert!(!top_toolbar.contains("[Link (l)]"), "Link must be removed from Flow Bar");
    assert!(!top_toolbar.contains("[Unlink (u)]"), "Unlink must be removed from Flow Bar");

    // ── 1. [Run Flow (r)] ─────────────────────────────────────────────────────
    // Click:
    let click_run = click_rendered_button(&mut canvas, area, "[Run Flow (r)]");
    assert!(matches!(click_run, CanvasAction::StatusMessage(msg) if msg.contains("Flow run started")));
    assert!(canvas.is_running);
    canvas.is_running = false;
    // Shortcut 'r':
    let key_run = canvas.handle_key(KeyCode::Char('r'), KeyModifiers::empty());
    assert!(matches!(key_run, CanvasAction::StatusMessage(msg) if msg.contains("Flow run started")));
    assert!(canvas.is_running);
    canvas.is_running = false;

    // ── 2. [Add Card (n)] ─────────────────────────────────────────────────────
    let before_count = canvas.cards.len();
    // Click:
    let click_add = click_rendered_button(&mut canvas, area, "[Add Card (n)]");
    assert!(matches!(click_add, CanvasAction::StatusMessage(msg) if msg.contains("Added new card")));
    assert_eq!(canvas.cards.len(), before_count + 1);
    // Shortcut 'n':
    let key_add = canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert!(matches!(key_add, CanvasAction::StatusMessage(msg) if msg.contains("Added new card")));
    assert_eq!(canvas.cards.len(), before_count + 2);

    // ── 3. [If (i)] ───────────────────────────────────────────────────────────
    // Click:
    let click_if = click_rendered_button(&mut canvas, area, "[If (i)]");
    assert!(matches!(click_if, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));
    assert_eq!(canvas.selected_card().unwrap().card_kind, CardKind::Condition);
    // Shortcut 'i':
    canvas.selected_card_id = None;
    let cards_before_if = canvas.cards.len();
    let key_if = canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(matches!(key_if, CanvasAction::StatusMessage(msg) if msg.contains("If card")));
    assert_eq!(canvas.cards.len(), cards_before_if + 1);

    // ── 4. [Loop (L)] ─────────────────────────────────────────────────────────
    let click_loop = click_rendered_button(&mut canvas, area, "[Loop (L)]");
    assert!(matches!(click_loop, CanvasAction::StatusMessage(msg) if msg.contains("[LOOP]")));
    assert_eq!(canvas.selected_card().unwrap().card_kind, CardKind::Loop);
    canvas.selected_card_id = None;
    let cards_before_loop = canvas.cards.len();
    let key_loop = canvas.handle_key(KeyCode::Char('L'), KeyModifiers::SHIFT);
    assert!(matches!(key_loop, CanvasAction::StatusMessage(msg) if msg.contains("Loop card")));
    assert_eq!(canvas.cards.len(), cards_before_loop + 1);

    // ── 5. [Zoom+ (+)] ────────────────────────────────────────────────────────
    let zoom_before = canvas.zoom_level.percent;
    // Click:
    let click_zoom_in = click_rendered_button(&mut canvas, area, "[Zoom+ (+)]");
    assert!(matches!(click_zoom_in, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 10);
    // Shortcut '+':
    let key_zoom_in = canvas.handle_key(KeyCode::Char('+'), KeyModifiers::empty());
    assert!(matches!(key_zoom_in, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 20);

    // ── 6. [Zoom- (-)] ────────────────────────────────────────────────────────
    // Click:
    let click_zoom_out = click_rendered_button(&mut canvas, area, "[Zoom- (-)]");
    assert!(matches!(click_zoom_out, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before + 10);
    // Shortcut '-':
    let key_zoom_out = canvas.handle_key(KeyCode::Char('-'), KeyModifiers::empty());
    assert!(matches!(key_zoom_out, CanvasAction::StatusMessage(msg) if msg.contains("Zoom")));
    assert_eq!(canvas.zoom_level.percent, zoom_before);

    // ── 7. [100% (0)] ────────────────────────────────────────────────────────
    canvas.zoom_in();
    assert_eq!(canvas.zoom_level.percent, 110);
    let click_zoom_reset = click_rendered_button(&mut canvas, area, "[110% (0)]");
    assert!(matches!(click_zoom_reset, CanvasAction::StatusMessage(msg) if msg.contains("Zoom Reset to 100%")));
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    // Shortcut '0':
    canvas.zoom_out();
    assert_eq!(canvas.zoom_level.percent, 90);
    let key_zoom_reset = canvas.handle_key(KeyCode::Char('0'), KeyModifiers::empty());
    assert!(matches!(key_zoom_reset, CanvasAction::StatusMessage(msg) if msg.contains("Zoom Reset to 100%")));
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);

    // ── 8. [Rearrange (a)] ───────────────────────────────────────────────────
    // Click:
    let click_rearrange = click_rendered_button(&mut canvas, area, "[Rearrange (a)]");
    assert!(matches!(click_rearrange, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));
    // Shortcut 'a':
    let key_rearrange = canvas.handle_key(KeyCode::Char('a'), KeyModifiers::empty());
    assert!(matches!(key_rearrange, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // ── 9. [Rename Flow (F3)] ────────────────────────────────────────────────
    // Click:
    let click_rename_flow = click_rendered_button(&mut canvas, area, "[Rename Flow (F3)]");
    assert!(canvas.is_renaming_flow());
    assert!(matches!(click_rename_flow, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    // Esc cancels:
    let esc_flow = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert!(matches!(esc_flow, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    // Shortcut F3:
    let key_rename_flow = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(key_rename_flow, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    // Shortcut Shift+F2 alias:
    let shift_f2_flow = canvas.handle_key(KeyCode::F(2), KeyModifiers::SHIFT);
    assert!(canvas.is_renaming_flow());
    assert!(matches!(shift_f2_flow, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());

    // ── 10. [Delete Flow] ─────────────────────────────────────────────────────
    // When flow contains cards, Delete Flow is disabled:
    let click_del_disabled = click_rendered_button(&mut canvas, area, "[Delete Flow (disabled)]");
    assert!(matches!(click_del_disabled, CanvasAction::StatusMessage(msg) if msg.contains("disabled")));

    // When all cards are deleted, Delete Flow is enabled and deletes the flow:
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

    // Verify all Card Bar buttons appear in the rendered UI
    assert!(card_bar_text.contains("Card Bar: "), "Card Bar prefix missing");
    assert!(card_bar_text.contains("[Edit (e)]"), "Edit missing from card bar");
    assert!(card_bar_text.contains("[Rename Card (F2)]"), "Rename Card missing from card bar");
    assert!(card_bar_text.contains("[Delete Card (x)]"), "Delete Card missing from card bar");
    assert!(card_bar_text.contains("[Kind (k)]"), "Kind missing from card bar");
    assert!(card_bar_text.contains("[Link (l)]"), "Link missing from card bar");
    assert!(card_bar_text.contains("[Unlink (u)]"), "Unlink missing from card bar");
    assert!(card_bar_text.contains("[Run Card (R)]"), "Run Card missing from card bar");

    // ── 1. [Edit (e)] ─────────────────────────────────────────────────────────
    // Click:
    let click_edit = click_rendered_button(&mut canvas, area, "[Edit (e)]");
    assert!(canvas.is_editing());
    assert!(matches!(click_edit, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));
    // Esc cancels:
    let esc_edit = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    assert!(matches!(esc_edit, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    // Shortcut 'e':
    let key_edit = canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    assert!(matches!(key_edit, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    // ── 2. [Rename Card (F2)] ─────────────────────────────────────────────────
    // Click:
    let click_rename_card = click_rendered_button(&mut canvas, area, "[Rename Card (F2)]");
    assert!(canvas.is_renaming());
    assert!(matches!(click_rename_card, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    // Esc cancels:
    let esc_card = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(esc_card, CanvasAction::StatusMessage(msg) if msg.contains("cancelled")));
    // Shortcut F2:
    let key_rename_card = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(key_rename_card, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());

    // ── 3. [Delete Card (x)] ──────────────────────────────────────────────────
    let count_before_del = canvas.cards.len();
    // Click:
    let click_del = click_rendered_button(&mut canvas, area, "[Delete Card (x)]");
    assert!(matches!(click_del, CanvasAction::StatusMessage(msg) if msg.contains("Removed card")));
    assert_eq!(canvas.cards.len(), count_before_del - 1);
    // Shortcut 'x':
    let key_del = canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert!(matches!(key_del, CanvasAction::StatusMessage(msg) if msg.contains("Removed card")));
    assert_eq!(canvas.cards.len(), count_before_del - 2);

    // ── 4. [Kind (k)] ─────────────────────────────────────────────────────────
    let kind_before = canvas.selected_card().unwrap().card_kind;
    // Click:
    let click_kind = click_rendered_button(&mut canvas, area, "[Kind (k)]");
    assert!(matches!(click_kind, CanvasAction::StatusMessage(msg) if msg.contains("kind toggled")));
    let kind_after_click = canvas.selected_card().unwrap().card_kind;
    assert_ne!(kind_before, kind_after_click);
    // Shortcut 'k':
    let key_kind = canvas.handle_key(KeyCode::Char('k'), KeyModifiers::empty());
    assert!(matches!(key_kind, CanvasAction::StatusMessage(msg) if msg.contains("kind")));
    let kind_after_key = canvas.selected_card().unwrap().card_kind;
    assert_ne!(kind_after_click, kind_after_key);

    // ── 5. [Link (l)] on Card Bar ─────────────────────────────────────────────
    let link_col = card_bar_text.find("[Link (l)]").expect("Card bar [Link (l)]") as u16;
    let click_card_link = canvas.handle_mouse_down(link_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_link, CanvasAction::StatusMessage(msg) if msg.contains("Linked") || msg.contains("card")));

    // ── 6. [Unlink (u)] on Card Bar ───────────────────────────────────────────
    let unlink_col = card_bar_text.find("[Unlink (u)]").expect("Card bar [Unlink (u)]") as u16;
    let click_card_unlink = canvas.handle_mouse_down(unlink_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_unlink, CanvasAction::StatusMessage(msg) if msg.contains("Unlink") || msg.contains("connections")));

    // ── 7. [Run Card (R)] on Card Bar ─────────────────────────────────────────
    let run_col = card_bar_text.find("[Run Card (R)]").expect("Card bar [Run Card (R)]") as u16;
    let click_card_run = canvas.handle_mouse_down(run_col + 2, bottom_row as u16, area);
    assert!(matches!(click_card_run, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));

    // Reset status and test Shift+R shortcut:
    let sel_id = canvas.selected_card_id.clone().unwrap();
    canvas.get_card_mut(&sel_id).unwrap().status = vimai::flow_canvas::card::CardStatus::Pending;
    let key_card_run = canvas.handle_key(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(matches!(key_card_run, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));
}

#[test]
fn test_ui_cursor_double_click_card_wire_drag_and_non_shortcut_elements() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    // ── 1. Cursor Double-Click on Card initiates inline edit ──────────────────
    let spec_card = canvas.get_card("spec").expect("spec card exists").clone();
    let card_click_x = spec_card.x + 3;
    let card_click_y = spec_card.y + 2;

    // First click selects the card
    let _click1 = canvas.handle_mouse_down(card_click_x, card_click_y, area);
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));
    assert!(!canvas.is_editing());

    // Second click at same coordinates immediately triggers double-click edit
    let click2 = canvas.handle_mouse_down(card_click_x, card_click_y, area);
    assert!(canvas.is_editing());
    assert!(matches!(click2, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    // Verify rendered output in edit mode shows the input field on the card
    let edit_lines = render_to_strings(&canvas, area);
    let card_rendered_area = edit_lines.join("\n");
    assert!(card_rendered_area.contains("> ["), "Inline edit input field missing in rendered UI");
    assert!(card_rendered_area.contains("Editing Card Prompt & Files:"), "Edit hint message missing in UI");

    // Cancel edit
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    // ── 2. Wire Drag from Output Port ● to Input Port ● ───────────────────────
    // Connect "spec" to "mock_audit" directly via mouse drag and drop
    let edges_before = canvas.edges.len();
    assert!(!canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit"));

    let spec_card = canvas.get_card("spec").unwrap().clone();
    let audit_card = canvas.get_card("mock_audit").unwrap().clone();

    // Output port is on right edge of spec card
    let out_port_x = spec_card.x + spec_card.width;
    let out_port_y = spec_card.y + spec_card.height / 2;

    // Input port is on left edge of audit card
    let in_port_x = audit_card.x;
    let in_port_y = audit_card.y + audit_card.height / 2;

    // Mouse down on output port
    let _wire_down = canvas.handle_mouse_down(out_port_x, out_port_y, area);
    assert!(matches!(canvas.drag_state, DragState::Connecting { .. }));

    // Mouse drag to audit card's input port
    canvas.handle_mouse_drag(in_port_x, in_port_y, area);

    // Mouse up to drop and connect
    let wire_up = canvas.handle_mouse_up(in_port_x, in_port_y, area);
    assert!(matches!(wire_up, CanvasAction::StatusMessage(msg) if msg.contains("Linked")));
    assert_eq!(canvas.edges.len(), edges_before + 1);
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit"));

    // ── 3. Cursor Drag & Drop Card Position ───────────────────────────────────
    canvas.last_click_time = None;
    let spec_card = canvas.get_card("spec").unwrap().clone();
    let before_drag_x = spec_card.x;
    let before_drag_y = spec_card.y;
    // Mouse down on card body (row y + 3, below header rows y and y + 1)
    canvas.handle_mouse_down(spec_card.x + 2, spec_card.y + 3, area);
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    // Drag to new coordinate (+12, +6)
    canvas.handle_mouse_drag(spec_card.x + 14, spec_card.y + 9, area);
    // Mouse up to finalize
    canvas.handle_mouse_up(spec_card.x + 14, spec_card.y + 9, area);
    let after_drag_spec = canvas.get_card("spec").unwrap();
    assert_ne!(after_drag_spec.x, before_drag_x);
    assert_ne!(after_drag_spec.y, before_drag_y);

    // ── 4. Spacebar Grab & Drop Mode ──────────────────────────────────────────
    canvas.selected_card_id = Some("spec".to_string());
    assert_eq!(canvas.drag_state, DragState::None);
    // Press Space to grab
    let grab_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    assert!(matches!(grab_act, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));
    // Press Space again to drop
    let drop_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(matches!(drop_act, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));

    // ── 5. Tab / BackTab Navigation Between Cards ─────────────────────────────
    let sel1 = canvas.selected_card_id.clone();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    let sel2 = canvas.selected_card_id.clone();
    assert_ne!(sel1, sel2);
    canvas.handle_key(KeyCode::BackTab, KeyModifiers::empty());
    let sel3 = canvas.selected_card_id.clone();
    assert_eq!(sel1, sel3);

    // ── 6. Esc Key Idle Safety ────────────────────────────────────────────────
    let esc_idle = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_idle, CanvasAction::None);
}
