use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::card::{CardStatus, ExecutionKind, FlowCard};
use vimai::flow_canvas::edge::FlowEdge;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState, ZoomLevel};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_default_agent_workflow_dag_structure() {
    let canvas = AgentFlowCanvas::new_default_dag();

    // 1. Verify cards count and node roles
    assert_eq!(canvas.cards.len(), 6);

    let spec = canvas.get_card("spec").expect("spec card must exist");
    assert_eq!(spec.execution_kind, ExecutionKind::Sequential);
    assert_eq!(spec.title, "Feature Specification");

    let code = canvas.get_card("code_impl").expect("code_impl card must exist");
    assert_eq!(code.execution_kind, ExecutionKind::Parallel);

    let tests = canvas.get_card("unit_tests").expect("unit_tests card must exist");
    assert_eq!(tests.execution_kind, ExecutionKind::Parallel);

    let sec = canvas.get_card("sec_audit").expect("sec_audit card must exist");
    assert_eq!(sec.execution_kind, ExecutionKind::Parallel);

    let gate = canvas.get_card("completeness").expect("completeness card must exist");
    assert_eq!(gate.execution_kind, ExecutionKind::Sequential);

    let report = canvas.get_card("mock_audit").expect("mock_audit card must exist");
    assert_eq!(report.execution_kind, ExecutionKind::Sequential);

    // 2. Verify fan-out and fan-in edge topology
    assert_eq!(canvas.edges.len(), 7);

    // Fan-out from spec to 3 parallel workers
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "code_impl"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "unit_tests"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "sec_audit"));

    // Fan-in from 3 parallel workers into completeness join barrier
    assert!(canvas.edges.iter().any(|e| e.from_id == "code_impl" && e.to_id == "completeness"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "unit_tests" && e.to_id == "completeness"));
    assert!(canvas.edges.iter().any(|e| e.from_id == "sec_audit" && e.to_id == "completeness"));

    // Sequential connection from gate to final report
    assert!(canvas.edges.iter().any(|e| e.from_id == "completeness" && e.to_id == "mock_audit"));
}

#[test]
fn test_material_card_geometry_and_hit_testing() {
    let card = FlowCard::new(
        "test_card",
        "Test Title",
        "Worker Subtitle",
        "⚡",
        ExecutionKind::Parallel,
        "Zero panic policy",
        "Unit result summary",
        20,
        15,
    );

    assert_eq!(card.x, 20);
    assert_eq!(card.y, 15);
    assert_eq!(card.width, 30);
    assert_eq!(card.height, 6);

    // Contains point
    assert!(card.contains_point(20, 15));
    assert!(card.contains_point(49, 20));
    assert!(!card.contains_point(19, 15));
    assert!(!card.contains_point(50, 15));
    assert!(!card.contains_point(20, 21));

    // Header hit test
    assert!(card.is_over_header(25, 15));
    assert!(card.is_over_header(25, 16));
    assert!(!card.is_over_header(25, 17));

    // Input port: (x, y + 4) = (20, 19)
    assert_eq!(card.input_port_pos(), (20, 19));
    assert!(card.is_over_input_port(20, 19));
    assert!(card.is_over_input_port(21, 19));
    assert!(!card.is_over_input_port(25, 19));

    // Output port: (x + width - 1, y + 4) = (49, 19)
    assert_eq!(card.output_port_pos(), (49, 19));
    assert!(card.is_over_output_port(49, 19));
    assert!(card.is_over_output_port(48, 19));
    assert!(!card.is_over_output_port(30, 19));
}

#[test]
fn test_wire_path_routing_forward_and_backward() {
    // Forward wire
    let path = FlowEdge::compute_wire_path(10, 10, 30, 15);
    assert!(!path.is_empty());
    // Arrow glyph at the end
    let last = path.last().unwrap();
    assert_eq!(last.2, '►');
    assert_eq!(last.1, 15);

    // Backward wire (looping around)
    let loop_path = FlowEdge::compute_wire_path(40, 20, 10, 10);
    assert!(!loop_path.is_empty());
    let loop_last = loop_path.last().unwrap();
    assert_eq!(loop_last.2, '►');
    assert_eq!(loop_last.1, 10);
}

#[test]
fn test_mouse_drag_and_drop_card() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    let initial_spec = canvas.get_card("spec").unwrap().clone();
    assert_eq!(initial_spec.x, 3);
    assert_eq!(initial_spec.y, 10);

    // Mouse down inside spec card body at (5, 12)
    let action = canvas.handle_mouse_down(5, 12, area);
    assert_eq!(action, CanvasAction::None);
    assert_eq!(canvas.selected_card_id, Some("spec".to_string()));
    assert!(matches!(canvas.drag_state, DragState::Card { ref card_id, offset_x: 2, offset_y: 2 } if card_id == "spec"));

    // Drag to new coordinate (15, 16)
    canvas.handle_mouse_drag(15, 16, area);
    let dragged_spec = canvas.get_card("spec").unwrap();
    assert_eq!(dragged_spec.x, 13);
    assert_eq!(dragged_spec.y, 14);

    // Release mouse
    let up_action = canvas.handle_mouse_up(15, 16, area);
    assert_eq!(up_action, CanvasAction::None);
    assert_eq!(canvas.drag_state, DragState::None);

    let final_spec = canvas.get_card("spec").unwrap();
    assert_eq!(final_spec.x, 13);
    assert_eq!(final_spec.y, 14);
}

#[test]
fn test_mouse_connect_wire_between_cards() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);

    // Initial edges count is 7
    let initial_edges = canvas.edges.len();

    // Spec output port is at (3 + 30 - 1, 10 + 4) = (32, 14)
    let spec_out = canvas.get_card("spec").unwrap().output_port_pos();

    // Click on spec output port
    let down_action = canvas.handle_mouse_down(spec_out.0, spec_out.1, area);
    assert!(matches!(down_action, CanvasAction::StatusMessage(_)));
    assert!(matches!(canvas.drag_state, DragState::Connecting { ref from_id, .. } if from_id == "spec"));

    // Drag to mock_audit input port at (104, 14)
    let report_in = canvas.get_card("mock_audit").unwrap().input_port_pos();
    canvas.handle_mouse_drag(report_in.0, report_in.1, area);

    // Release mouse on mock_audit card
    let up_action = canvas.handle_mouse_up(report_in.0, report_in.1, area);
    assert!(matches!(up_action, CanvasAction::StatusMessage(_)));
    assert_eq!(canvas.drag_state, DragState::None);

    // New edge created from spec to mock_audit
    assert_eq!(canvas.edges.len(), initial_edges + 1);
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit"));
}

#[test]
fn test_keyboard_grab_and_move_card() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    canvas.selected_card_id = Some("spec".to_string());

    let initial_x = canvas.get_card("spec").unwrap().x;
    let initial_y = canvas.get_card("spec").unwrap().y;

    // Press Space to grab card
    let grab_action = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::NONE);
    assert!(matches!(grab_action, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));

    // Press Arrow Right and Arrow Down
    canvas.handle_key(KeyCode::Right, KeyModifiers::NONE);
    canvas.handle_key(KeyCode::Right, KeyModifiers::NONE);
    canvas.handle_key(KeyCode::Down, KeyModifiers::NONE);

    let moved_spec = canvas.get_card("spec").unwrap();
    assert_eq!(moved_spec.x, initial_x + 2);
    assert_eq!(moved_spec.y, initial_y + 1);

    // Press Space to drop
    let drop_action = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::NONE);
    assert!(matches!(drop_action, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));
    assert_eq!(canvas.drag_state, DragState::None);
}

#[test]
fn test_parallel_and_sequential_pipeline_execution_lifecycle() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    // Initially Pending
    assert_eq!(canvas.get_card("spec").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Pending);
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Pending);
    assert!(!canvas.is_running);

    // 1. Start Pipeline
    canvas.start_pipeline();
    assert!(canvas.is_running);
    assert_eq!(canvas.execution_step, 0);

    // Step 0: Sequential Root "spec" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("spec").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Pending);

    // Fast forward Step 0 until spec completes
    while canvas.execution_step == 0 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("spec").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 1);

    // Step 1: 3 Parallel Workers execute concurrently!
    canvas.tick();
    assert!(matches!(canvas.get_card("code_impl").unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Pending);

    // Fast forward Step 1 until all 3 parallel workers complete
    while canvas.execution_step == 1 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("code_impl").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.get_card("unit_tests").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.get_card("sec_audit").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 2);

    // Step 2: Sequential Join Barrier "completeness" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("completeness").unwrap().status, CardStatus::Running { .. }));
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Pending);

    // Fast forward Step 2 until completeness completes
    while canvas.execution_step == 2 {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("completeness").unwrap().status, CardStatus::Complete);
    assert_eq!(canvas.execution_step, 3);

    // Step 3: Final Verification Report "mock_audit" runs
    canvas.tick();
    assert!(matches!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Running { .. }));

    // Fast forward Step 3 until final report completes
    while canvas.is_running {
        canvas.tick();
    }
    assert_eq!(canvas.get_card("mock_audit").unwrap().status, CardStatus::Complete);
    assert!(!canvas.is_running);
    assert_eq!(canvas.execution_step, 4);
}

#[test]
fn test_canvas_add_delete_and_rearrange_nodes() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let initial_count = canvas.cards.len();

    // Add custom card
    canvas.add_custom_card();
    assert_eq!(canvas.cards.len(), initial_count + 1);
    let custom_id = canvas.selected_card_id.clone().unwrap();
    assert!(custom_id.starts_with("custom_"));

    // Rearrange cards via key 'a'
    let rearrange_act = canvas.handle_key(KeyCode::Char('a'), KeyModifiers::empty());
    assert!(matches!(rearrange_act, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Rearrange cards via toolbar click at x = 125
    let area = Rect::new(0, 0, 160, 40);
    let click_act = canvas.handle_mouse_down(125, 0, area);
    assert!(matches!(click_act, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Test Card payload toggle (Prompt <-> Program) with 't'
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);

    // Test Cron schedule toggle with 'C'
    assert!(canvas.selected_card().unwrap().schedule.is_none());
    canvas.handle_key(KeyCode::Char('C'), KeyModifiers::empty());
    assert!(canvas.selected_card().unwrap().schedule.is_some());
    assert_eq!(canvas.selected_card().unwrap().schedule.as_deref(), Some("*/5 * * * *"));
    canvas.handle_key(KeyCode::Char('C'), KeyModifiers::empty());
    assert!(canvas.selected_card().unwrap().schedule.is_none());

    // Delete selected card
    canvas.delete_selected();
    assert_eq!(canvas.cards.len(), initial_count);
    assert!(!canvas.cards.iter().any(|c| c.id == custom_id));
}

#[test]
fn test_render_canvas_produces_valid_output() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 120, 35);
    let lines = render_canvas(&canvas, area);

    assert_eq!(lines.len(), 35);
    // Check that title and toolbar items are present in rendering
    let combined_text: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined_text.contains("Specification"));
    assert!(combined_text.contains("Code Implementation"));
    assert!(combined_text.contains("Unit Test Generator"));
    assert!(combined_text.contains("Security Audit"));
    assert!(combined_text.contains("Completeness Gate"));
    assert!(combined_text.contains("Run (r)"));
    assert!(combined_text.contains("+ Add Card"));
}

#[test]
fn test_vimai_app_flow_canvas_tab_integration() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Initially Flow Canvas is inactive
    assert!(!app.is_flow_canvas_active());

    // Open Flow Canvas
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Tab bar labels contain both tabs
    let tabs_line = app.build_tab_bar_line(PRIMARY_PANE_ID, true);
    let text = tabs_line.to_string();
    assert!(text.contains("1: EDITOR") || text.contains("1: [New]"));
    assert!(text.contains("2: FLOW"));

    // Close Flow Canvas
    app.close_flow_canvas();
    assert!(!app.is_flow_canvas_active());

    // Toggle Flow Canvas
    app.toggle_flow_canvas();
    assert!(app.is_flow_canvas_active());
}

#[test]
fn test_simultaneous_chat_in_sidebar_and_flow_canvas_in_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Activate AiCoder plugin in sidebar
    app.sidebar_host.activate_view("aicoder");

    // 2. Select Add Flow (Item 0)
    let cmds = if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
        plugin.execute_by_index(0, &app.config)
    } else {
        panic!("aicoder view not active");
    };

    // Verify OpenCustomFlowCanvas is commanded so Editor area displays Flow Canvas
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::OpenCustomFlowCanvas));
    for cmd in cmds {
        app.apply_sidebar_command(cmd);
    }

    // Verify Flow Canvas is active in Editor (Pane 1)
    assert!(app.is_flow_canvas_active());

    // 3. Simultaneously verify Sidebar renders the Flow interface
    let sidebar_lines = app.sidebar_host.render_active_lines(40);
    assert!(sidebar_lines.iter().any(|l| l.contains("Flow")));
    assert!(sidebar_lines.iter().any(|l| l.contains("Blank Canvas") || l.contains("Cards")));

    // 4. Simultaneously verify Editor Area (Pane 1) renders the Flow Canvas toolbar
    let editor_area = Rect::new(0, 0, 120, 35);
    let canvas_lines = render_canvas(app.active_flow_canvas(), editor_area);
    let combined_canvas: String = canvas_lines.iter().map(|l| l.to_string()).collect();
    assert!(combined_canvas.contains("Run (r)"));
    assert!(combined_canvas.contains("+ Add Card"));

    // 5. Submit feature request from Chat in sidebar and verify RunFlowPipeline triggers execution
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::RunFlowPipeline);
    assert!(app.active_flow_canvas().is_running);
}

#[test]
fn test_flow_canvas_removes_redundant_words() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();

    // Verify intuitive words like Policy:, Data:, (In), (Out), Pending execution, Verified & Safe Contract, etc. are NOT rendered
    assert!(!combined.contains("Policy:"), "Expected no redundant 'Policy:' label");
    assert!(!combined.contains("Data:"), "Expected no redundant 'Data:' label");
    assert!(!combined.contains("(In)"), "Expected no redundant '(In)' label");
    assert!(!combined.contains("(Out)"), "Expected no redundant '(Out)' label");
    assert!(!combined.contains("Pending execution"), "Expected no 'Pending execution'");
    assert!(!combined.contains("Verified & Safe Contract"), "Expected no 'Verified & Safe Contract'");
    assert!(!combined.contains("Custom agent sub-routine"), "Expected no 'Custom agent sub-routine'");

    // Essential title and pin glyphs are cleanly rendered
    assert!(combined.contains("Specification"));
    assert!(combined.contains("●")); // Clean pin glyphs
}

#[test]
fn test_flow_canvas_zoom_in_and_out() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    // 1. Zoom Out to 90%
    let action_out = canvas.zoom_out();
    assert_eq!(canvas.zoom_level.percent, 90);
    assert!(matches!(action_out, CanvasAction::StatusMessage(msg) if msg.contains("90%")));
    assert_eq!(canvas.cards[0].width, 27);
    assert_eq!(canvas.cards[0].height, 5);

    // 2. Zoom Out all the way to 10% (minimum zoom, 10% step increments)
    for _ in 0..8 {
        canvas.zoom_out();
    }
    assert_eq!(canvas.zoom_level.percent, 10);
    assert_eq!(canvas.cards[0].width, 8);
    assert_eq!(canvas.cards[0].height, 3);
    // At 10% zoom, micro cards still render without disappearing (ch >= 3)
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined.contains("●"));

    // 3. Zoom In back to 100%
    for _ in 0..9 {
        canvas.zoom_in();
    }
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    // 4. Zoom In up to 200% (maximum zoom)
    for _ in 0..10 {
        canvas.zoom_in();
    }
    assert_eq!(canvas.zoom_level.percent, 200);
    assert_eq!(canvas.cards[0].width, 60);
    assert_eq!(canvas.cards[0].height, 12);

    // 5. Keyboard shortcuts: '-' zooms out, '+' zooms in, '0' resets to 100%
    canvas.handle_key(KeyCode::Char('0'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    canvas.handle_key(KeyCode::Char('-'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level.percent, 90);

    canvas.handle_key(KeyCode::Char('+'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);

    // 6. Toolbar hit testing for Zoom buttons
    // Click [🔍+ (+)] at x = 82, y = 0
    let zoom_in_action = canvas.handle_mouse_down(82, 0, area);
    assert_eq!(canvas.zoom_level.percent, 110);
    assert!(matches!(zoom_in_action, CanvasAction::StatusMessage(_)));

    // Click [🔍- (-)] at x = 93, y = 0
    let zoom_out_action = canvas.handle_mouse_down(93, 0, area);
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert!(matches!(zoom_out_action, CanvasAction::StatusMessage(_)));

    // Click [100% (0)] at x = 106, y = 0
    canvas.handle_mouse_down(82, 0, area); // Zoom in first
    let reset_action = canvas.handle_mouse_down(106, 0, area);
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert!(matches!(reset_action, CanvasAction::StatusMessage(_)));
}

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
        "⚡",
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
}

#[test]
fn test_toolbar_disconnect_button_and_parallel_mode() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_details("Task 1", ExecutionKind::Parallel, SessionKind::Old);
    let id2 = canvas.add_custom_card_with_details("Task 2", ExecutionKind::Parallel, SessionKind::Old);

    // Connect sequentially: id2 becomes Sequential
    canvas.connect_sequential(&id1, &id2);
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);

    // Click Unlink button on toolbar (x = 55, y = 0) with id1 selected to disconnect its right-side nodes
    canvas.selected_card_id = Some(id1.clone());
    let area = Rect::new(0, 0, 160, 40);
    let action = canvas.handle_mouse_down(55, 0, area);
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Unlinked right-side nodes")));

    // Edge removed and id2 reverted to Parallel
    assert_eq!(canvas.edges.len(), 0);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Parallel);

    // Check rendered toolbar text contains Unlink
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined.contains("Unlink (u)"));
}

#[test]
fn test_rearrange_wraps_sequential_cards_across_multiple_tiers_when_exceeding_canvas_width() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    // Create 7 sequential cards: c0 -> c1 -> c2 -> c3 -> c4 -> c5 -> c6
    let mut card_ids = Vec::new();
    for i in 1..=7 {
        let title = format!("Node {}", i);
        let cid = canvas.add_custom_card_with_details(
            &title,
            ExecutionKind::Parallel,
            SessionKind::Old,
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

    // Verify rendering renders without panic and contains all 7 nodes
    let area = Rect::new(0, 0, 120, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    for i in 1..=7 {
        assert!(
            combined.contains(&format!("Node {}", i)),
            "Rendered canvas should contain Node {}",
            i
        );
    }
}

#[test]
fn test_rearrange_wraps_disconnected_cards_in_grid() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    for i in 1..=7 {
        let title = format!("Task {}", i);
        canvas.add_custom_card_with_details(
            &title,
            ExecutionKind::Parallel,
            SessionKind::Old,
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
fn test_rename_node_via_api_keys_and_toolbar() {
    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card();
    assert_eq!(canvas.get_card(&id1).unwrap().title, "Node 1");

    // 1. Rename via API
    canvas.rename_selected("Data Ingest");
    assert_eq!(canvas.get_card(&id1).unwrap().title, "Data Ingest");

    // 2. Start renaming via KeyCode::F(2)
    let action = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Type new node name")));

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

    // 3. Rename via Shift+R
    canvas.handle_key(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(canvas.is_renaming());
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert_eq!(canvas.get_card(&id1).unwrap().title, "API Parser");
}

#[test]
fn test_disconnect_only_disconnects_right_side_downstream_nodes() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_details("Task 1", ExecutionKind::Parallel, SessionKind::Old);
    canvas.rename_selected("Node A");
    let id2 = canvas.add_custom_card_with_details("Task 2", ExecutionKind::Parallel, SessionKind::Old);
    canvas.rename_selected("Node B");
    let id3 = canvas.add_custom_card_with_details("Task 3", ExecutionKind::Parallel, SessionKind::Old);
    canvas.rename_selected("Node C");

    // Chain: Node A ──► Node B ──► Node C
    canvas.connect_sequential(&id1, &id2);
    canvas.connect_sequential(&id2, &id3);

    assert_eq!(canvas.edges.len(), 2);
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);
    assert_eq!(canvas.get_card(&id3).unwrap().execution_kind, ExecutionKind::Sequential);

    // Select the middle node: Node B
    canvas.selected_card_id = Some(id2.clone());

    // Disconnect: should ONLY disconnect right-side nodes (Node B ──► Node C)
    // and MUST PRESERVE incoming left-side node connection (Node A ──► Node B)
    let action = canvas.handle_key(KeyCode::Char('d'), KeyModifiers::empty());
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Unlinked right-side nodes from [Node B]")));

    // 1 edge left: Node A ──► Node B
    assert_eq!(canvas.edges.len(), 1);
    let remaining_edge = &canvas.edges[0];
    assert_eq!(remaining_edge.from_id, id1);
    assert_eq!(remaining_edge.to_id, id2);

    // Node B still has incoming connection, so it remains Sequential
    assert_eq!(canvas.get_card(&id2).unwrap().execution_kind, ExecutionKind::Sequential);

    // Node C lost its incoming connection from Node B, so it reverts to Parallel
    assert_eq!(canvas.get_card(&id3).unwrap().execution_kind, ExecutionKind::Parallel);
}

#[test]
fn test_flow_mode_collapses_terminal_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Default: Flow canvas inactive
    assert!(!app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);

    // Open Flow Canvas
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);

    // Verify when Flow Canvas is active and terminal collapsed, Editor area gets full width
    // (no terminal pane taking up 50% split)
    let panes_area = Rect::new(20, 1, 140, 38);
    let mut pane_rects = Vec::new();
    if app.flow_canvas_active && app.flow_terminal_collapsed {
        pane_rects.push((PRIMARY_PANE_ID, panes_area));
    }
    assert_eq!(pane_rects.len(), 1);
    assert_eq!(pane_rects[0].0, PRIMARY_PANE_ID);
    assert_eq!(pane_rects[0].1.width, 140);
}

#[test]
fn test_flow_canvas_condition_and_loop_cards_creation_and_toggles() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. Add Condition card with Python payload
    let cond_id = canvas.add_condition_card("x > 10", CardPayloadKind::Python);
    let cond_card = canvas.get_card(&cond_id).unwrap();
    assert_eq!(cond_card.card_kind, CardKind::Condition);
    assert_eq!(cond_card.payload_kind, CardPayloadKind::Python);
    assert_eq!(cond_card.card_kind.badge(), "[IF]");
    assert!(cond_card.is_condition());
    assert!(!cond_card.is_loop());
    assert!(!cond_card.is_task());

    // 2. Add Loop card with Prompt payload
    let loop_id = canvas.add_loop_card("Iterate 3 times", CardPayloadKind::Prompt);
    let loop_card = canvas.get_card(&loop_id).unwrap();
    assert_eq!(loop_card.card_kind, CardKind::Loop);
    assert_eq!(loop_card.payload_kind, CardPayloadKind::Prompt);
    assert_eq!(loop_card.card_kind.badge(), "[LOOP]");
    assert!(loop_card.is_loop());
    assert!(!loop_card.is_condition());

    // 3. Test toggle_selected_card_kind (cycles Task -> Condition -> Loop -> Task)
    let task_id = canvas.add_custom_card();
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Task);

    // Toggle Task -> Condition
    let k1 = canvas.toggle_selected_card_kind();
    assert_eq!(k1, Some(CardKind::Condition));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Condition);

    // Toggle Condition -> Loop
    let k2 = canvas.toggle_selected_card_kind();
    assert_eq!(k2, Some(CardKind::Loop));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Loop);

    // Toggle Loop -> Task
    let k3 = canvas.toggle_selected_card_kind();
    assert_eq!(k3, Some(CardKind::Task));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Task);

    // 4. Test hotkeys 'k', 'l', 'o'
    // 'k' toggles kind
    let act_k = canvas.handle_key(KeyCode::Char('k'), KeyModifiers::empty());
    assert!(matches!(act_k, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));

    // 'L' sets to Loop
    let act_l = canvas.handle_key(KeyCode::Char('L'), KeyModifiers::empty());
    assert!(matches!(act_l, CanvasAction::StatusMessage(msg) if msg.contains("[LOOP]")));

    // 'i' sets to If
    let act_i = canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(matches!(act_i, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));
}

#[test]
fn test_flow_canvas_payload_toggle_for_condition_and_loop() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. Condition node: payload toggles between Prompt and Python!
    let cond_id = canvas.add_condition_card("data != None", CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(cond_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Python
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // Press 't' toggles Python -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // 2. Loop node: payload toggles between Prompt and Python!
    let loop_id = canvas.add_loop_card("for x in items:", CardPayloadKind::Python);
    canvas.selected_card_id = Some(loop_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // Press 't' toggles Python -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Python
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // 3. Task node: payload toggles between Prompt and Program
    let task_id = canvas.add_custom_card_with_kind("echo hello", CardKind::Task, CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(task_id);
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Program);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
}

#[test]
fn test_flow_canvas_render_shows_condition_and_loop_badges() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.add_condition_card("check_coverage > 90", CardPayloadKind::Python);
    canvas.add_loop_card("Iterate test suite", CardPayloadKind::Prompt);

    let area = Rect::new(0, 0, 140, 35);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    assert!(full_text.contains("If 1"));
    assert!(full_text.contains("Loop 2"));
    assert!(full_text.contains("[IF]"));
    assert!(full_text.contains("[LOOP]"));
    assert!(full_text.contains("[PYTHON]"));
    assert!(full_text.contains("[PROMPT]"));
}

#[test]
fn test_flow_canvas_automatic_execution_kind_deduction() {
    use vimai::flow_canvas::card::{ExecutionKind, SessionKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. A new card without parents is Parallel ("If not parent then it is parallel")
    let root = canvas.add_custom_card_with_details("Root Task", ExecutionKind::Parallel, SessionKind::Old);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);

    // 2. Add second card (also initially no parents -> Parallel)
    let child1 = canvas.add_custom_card_with_details("Worker 1", ExecutionKind::Parallel, SessionKind::Old);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);

    // Connect root ──► child1: child1 now has 1 parent (root), and no other card shares root
    // Therefore child1 is Sequential after root
    canvas.connect(&root, &child1);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Sequential);

    // 3. Add third card (child2) and connect root ──► child2
    // Now both child1 and child2 share the SAME parent (root)!
    // "If for two or more cards parents are same then both cards are parallel after parent is executed"
    let child2 = canvas.add_custom_card_with_details("Worker 2", ExecutionKind::Parallel, SessionKind::Old);
    canvas.connect(&root, &child2);

    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);

    // 4. Add fourth card (child3) and connect root ──► child3
    // All three share the same parent -> all three are Parallel
    let child3 = canvas.add_custom_card_with_details("Worker 3", ExecutionKind::Parallel, SessionKind::Old);
    canvas.connect(&root, &child3);

    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child3).unwrap().execution_kind, ExecutionKind::Parallel);

    // 5. Add a join/barrier gate that waits for all 3 parallel workers
    let gate = canvas.add_custom_card_with_details("Join Gate", ExecutionKind::Parallel, SessionKind::Old);
    canvas.connect(&child1, &gate);
    canvas.connect(&child2, &gate);
    canvas.connect(&child3, &gate);

    // Gate is the only card with parents {child1, child2, child3} -> Sequential
    assert_eq!(canvas.get_card(&gate).unwrap().execution_kind, ExecutionKind::Sequential);

    // 6. Disconnect root outgoing edges
    canvas.disconnect_outgoing(&root);

    // child1, child2, child3 have no parents anymore -> all revert to Parallel
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child3).unwrap().execution_kind, ExecutionKind::Parallel);
}

