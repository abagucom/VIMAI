use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::CardPayloadKind;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState};
use vimai::flow_canvas::render::render_canvas;

/// Helper: render canvas to a vector of plain text lines.
fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

/// Helper: locate needle in rendered lines for a card header (excluding bottom panel), returning (col, row).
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

    // Right moves selection from spec to unit_tests without altering spec coordinates
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(
        (
            canvas.get_card("spec").unwrap().x,
            canvas.get_card("spec").unwrap().y,
        ),
        spec_orig
    );

    // Up / Down navigate vertically among parallel workers
    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("code_impl"));
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("sec_audit"));

    // Rendered output places bold selection corner ┏━ at the newly selected card row
    let sec_y = canvas.get_card("sec_audit").unwrap().y as usize;
    let lines = render_to_strings(&canvas, area);
    assert!(lines[sec_y].contains("┏━"), "Newly navigated card must render highlighted border");

    // Left navigates back to spec
    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));
}

#[test]
fn test_ui_arrow_keys_card_movement_and_rendered_displacement() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 50);

    // Initial render to set canvas viewport and verify baseline layout
    let initial_lines = render_to_strings(&canvas, area);
    let (orig_title_x, orig_title_y) = find_card_header_coords(&initial_lines, "Feature Specification")
        .expect("Card title 'Feature Specification' must be visible in rendered output");

    let spec_card = canvas.get_card("spec").expect("spec card exists").clone();
    let orig_x = spec_card.x;
    let orig_y = spec_card.y;

    // Select and grab 'spec' card with Space so arrow keys reposition it
    canvas.selected_card_id = Some("spec".to_string());
    canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());

    // ── 1. Single Arrow Key Movements ─────────────────────────────────────────
    // Right:
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 1);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);

    // Down:
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 1);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 1);

    // Left:
    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 1);

    // Up:
    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y);

    // ── 2. Multi-Step Arrow Keys Movement & Visual Displacement on Render Grid ─
    // Move Right by 8 steps and Down by 5 steps
    for _ in 0..8 {
        canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    }
    for _ in 0..5 {
        canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    }

    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 8);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 5);

    // Render canvas and verify the title string shifted by exact deltas (+8 col, +5 row)
    let moved_lines = render_to_strings(&canvas, area);
    let (new_title_x, new_title_y) = find_card_header_coords(&moved_lines, "Feature Specification")
        .expect("Card title 'Feature Specification' must be visible after movement");

    assert_eq!(new_title_x, orig_title_x + 8, "Rendered column must shift by exact +8 offset");
    assert_eq!(new_title_y, orig_title_y + 5, "Rendered row must shift by exact +5 offset");

    // Also verify the card's top-left corner glyph ┏━ shifted by exact deltas
    let corner_row = (canvas.get_card("spec").unwrap().y) as usize;
    assert!(moved_lines[corner_row].contains("┏━"), "Bold border ┏━ must be at shifted row");

    // Move Left by 8 and Up by 5 to restore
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

    // ── 3. Shift + Arrow Keys Fast Movement (Delta = 3) ───────────────────────
    // Shift + Right: moves by +3
    canvas.handle_key(KeyCode::Right, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x + 3);

    // Shift + Down: moves by +3
    canvas.handle_key(KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().y, orig_y + 3);

    // Shift + Left: moves by -3
    canvas.handle_key(KeyCode::Left, KeyModifiers::SHIFT);
    assert_eq!(canvas.get_card("spec").unwrap().x, orig_x);

    // Shift + Up: moves by -3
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

    // ── 1. Top Boundary Clamping ──────────────────────────────────────────────
    // Press Up 100 times to drive card into the top toolbar
    for _ in 0..100 {
        canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    }
    let card_top = canvas.get_card("spec").unwrap().y;
    assert!(card_top >= 2, "Card Y cannot move past top boundary (expected >= 2, got {})", card_top);

    // ── 2. Left Boundary Clamping ─────────────────────────────────────────────
    // Press Left 100 times to drive card into the left margin
    for _ in 0..100 {
        canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    }
    let card_left = canvas.get_card("spec").unwrap().x;
    assert!(card_left >= 1, "Card X cannot move past left boundary (expected >= 1, got {})", card_left);

    // ── 3. Right & Bottom Boundary Clamping ───────────────────────────────────
    // Press Right 200 times and Down 200 times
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

#[test]
fn test_ui_enter_key_inline_prompt_and_file_editing() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    canvas.selected_card_id = Some("spec".to_string());

    // ── 1. Enter edit mode via 'e' ────────────────────────────────────────────
    let edit_act = canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    assert!(matches!(edit_act, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    // Verify rendered output in edit mode displays the edit prompt
    let edit_lines = render_to_strings(&canvas, area);
    let edit_text = edit_lines.join("\n");
    assert!(edit_text.contains("Editing Card Prompt & Files:"));

    // Clear initial input (which contains the card's policy by default)
    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }

    // Type a python filename "workflow_task.py"
    for ch in "workflow_task.py".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    // Verify input appears in rendered card
    let typing_lines = render_to_strings(&canvas, area);
    let typing_text = typing_lines.join("\n");
    assert!(typing_text.contains("workflow_task.py"));

    // Press <Enter> to confirm and save
    let confirm_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing(), "Edit mode must close on <Enter>");
    assert!(matches!(confirm_act, CanvasAction::StatusMessage(msg) if msg.contains("workflow_task.py")));

    // When only a file is entered, prompt defaults to "Run <filename>" and files contains it
    let updated_spec = canvas.get_card("spec").unwrap();
    assert_eq!(updated_spec.prompt, "Run workflow_task.py");
    assert_eq!(updated_spec.files, vec!["workflow_task.py"]);
    assert_eq!(updated_spec.payload_kind, CardPayloadKind::Python);

    // ── 2. Custom Prompt with Multiple Files Across Languages ─────────────────
    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    // Clear input
    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    // Enter custom prompt containing node and shell scripts
    let custom_input = "Verify performance server.js benchmark.sh config.json";
    for ch in custom_input.chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let save_custom = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    assert!(matches!(save_custom, CanvasAction::StatusMessage(msg) if msg.contains("server.js")));

    let updated_custom = canvas.get_card("spec").unwrap();
    assert_eq!(updated_custom.prompt, custom_input);
    assert_eq!(updated_custom.files, vec!["server.js", "benchmark.sh", "config.json"]);

    // ── 3. Multiple Files without Prompt defaults to "Run file1 file2" ────────
    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    let only_files = "main.py test.js script.sh";
    for ch in only_files.chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated_files = canvas.get_card("spec").unwrap();
    assert_eq!(updated_files.prompt, "Run main.py test.js script.sh");
    assert_eq!(updated_files.files, vec!["main.py", "test.js", "script.sh"]);
}

#[test]
fn test_ui_enter_key_rename_card_and_flow() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    // ── 1. Rename Card with Enter ─────────────────────────────────────────────
    canvas.selected_card_id = Some("spec".to_string());
    let rename_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(rename_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));

    // Verify rendered output in rename mode shows the prompt
    let rename_lines = render_to_strings(&canvas, area);
    let bottom_text = &rename_lines[area.height.saturating_sub(2) as usize];
    assert!(bottom_text.contains("Renaming Card:"));

    // Clear existing name and type "Neural Inference Engine"
    while !canvas.rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Neural Inference Engine".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    // Press <Enter> to save
    let confirm_card = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(confirm_card, CanvasAction::StatusMessage(msg) if msg.contains("Neural Inference Engine")));
    assert_eq!(canvas.get_card("spec").unwrap().title, "Neural Inference Engine");

    // Verify the new title is rendered on the canvas
    let updated_lines = render_to_strings(&canvas, area);
    let rendered_text = updated_lines.join("\n");
    assert!(rendered_text.contains("Neural Inference Engine"), "Renamed card title must appear in rendered output");

    // ── 2. Rename Flow with Enter ─────────────────────────────────────────────
    let flow_rename_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(flow_rename_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));

    // Verify status bar displays flow renaming state
    let flow_lines = render_to_strings(&canvas, area);
    let full_flow_text = flow_lines.join("\n");
    assert!(full_flow_text.contains("Renaming Flow:"), "Status bar must show 'Renaming Flow:'");
    assert!(!full_flow_text.contains("[Flow:"), "Flow Bar must not show '[Flow: ..._]' button");

    // Clear flow name and type "Multi-Agent Codeflow"
    while !canvas.flow_rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Multi-Agent Codeflow".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    // Press <Enter> to save
    let confirm_flow = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert!(matches!(confirm_flow, CanvasAction::StatusMessage(msg) if msg.contains("Multi-Agent Codeflow")));
    assert_eq!(canvas.flow_name, "Multi-Agent Codeflow");
}

#[test]
fn test_ui_enter_key_grab_drop_and_idle_safety() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    canvas.selected_card_id = Some("spec".to_string());

    // ── 1. Enter Key Drops Grabbed Card ───────────────────────────────────────
    // Grab card via Space
    let grab_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    assert!(matches!(grab_act, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));

    // Move with arrow keys while grabbed
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());

    // Press <Enter> to drop card
    let drop_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(matches!(drop_act, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));

    // ── 2. Enter Key when Idle runs the selected card cleanly without entering edit/rename ──
    let idle_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(idle_act, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));
    assert!(!canvas.is_editing());
    assert!(!canvas.is_renaming());
    assert!(!canvas.is_renaming_flow());
}
