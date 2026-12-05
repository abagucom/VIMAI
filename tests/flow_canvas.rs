use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::card::{CardStatus, ExecutionKind, FlowCard};
use vimai::flow_canvas::edge::{FlowEdge, LinkSessionMode};
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState, ZoomLevel};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_default_agent_workflow_dag_structure() {
    let canvas = AgentFlowCanvas::new_default_dag();

    // 1. Verify cards count and card roles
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
        "✶",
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

    // Release mouse on mock_audit card -> asks for Continue Session or New Session (defaults to Continue Session)
    let up_action = canvas.handle_mouse_up(report_in.0, report_in.1, area);
    assert!(matches!(up_action, CanvasAction::StatusMessage(ref msg) if msg.contains("New Session") && msg.contains("Continue Session")));
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(canvas.is_selecting_link_session());
    assert_eq!(canvas.link_session_index, 0);
    assert_eq!(canvas.edges.len(), initial_edges);

    // Confirm default selection (Continue Session) with Enter
    let confirm_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(confirm_act, CanvasAction::StatusMessage(ref msg) if msg.contains("Linked") && msg.contains("Continue Session")));
    assert!(!canvas.is_linking());

    // New edge created from spec to mock_audit
    assert_eq!(canvas.edges.len(), initial_edges + 1);
    assert!(canvas.edges.iter().any(|e| e.from_id == "spec" && e.to_id == "mock_audit" && e.session_mode == LinkSessionMode::Continue));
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
fn test_canvas_add_delete_and_rearrange_cards() {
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

    // Rearrange cards via toolbar click
    let area = Rect::new(0, 0, 160, 40);
    let lines = render_canvas(&canvas, area);
    let (rearrange_x, rearrange_y) = (0..5).find_map(|row| {
        lines[row].to_string().find("Rearrange").map(|c| (c as u16, row as u16))
    }).unwrap();
    let click_act = canvas.handle_mouse_down(rearrange_x, rearrange_y, area);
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
    assert!(combined_text.contains("Run Flow (r)"));
    assert!(combined_text.contains("New Card"));
}

#[test]
fn test_vimai_app_flow_canvas_tab_integration() {
    use vimai::app::TabClickAction;

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Initially Flow Canvas is inactive -> shows both EDITOR and FLOW tabs
    assert!(!app.is_flow_canvas_active());
    let inactive_tabs = app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string();
    assert!(inactive_tabs.contains("1: EDITOR"));
    assert!(inactive_tabs.contains("2: FLOW"));

    // Open Flow Canvas -> hides EDITOR tab, shows only FLOW tab and [+]
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let tabs_line = app.build_tab_bar_line(PRIMARY_PANE_ID, true);
    let text = tabs_line.to_string();
    assert!(!text.contains("EDITOR"), "Editor tab must be hidden in flow mode: {}", text);
    assert!(text.contains("* 1: FLOW"));
    assert!(text.contains("[+]"));

    // Click hit-testing matches [* 1: FLOW] and [+]
    let rect = Rect::new(20, 0, 80, 20);
    assert_eq!(app.find_tab_click_action(PRIMARY_PANE_ID, rect, 24), Some(TabClickAction::SelectFlowCanvas));
    assert_eq!(app.find_tab_click_action(PRIMARY_PANE_ID, rect, 35), Some(TabClickAction::NewTab(PRIMARY_PANE_ID)));

    // Close Flow Canvas -> EDITOR tab returns
    app.close_flow_canvas();
    assert!(!app.is_flow_canvas_active());
    assert!(app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("1: EDITOR"));

    // Toggle Flow Canvas
    app.toggle_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(!app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("EDITOR"));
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
    assert!(sidebar_lines
        .iter()
        .any(|l| l.contains("3 cards") || l.to_lowercase().contains("cards")));

    // 4. Simultaneously verify Editor Area (Pane 1) renders the Flow Canvas toolbar
    let editor_area = Rect::new(0, 0, 120, 35);
    let canvas_lines = render_canvas(app.active_flow_canvas(), editor_area);
    let combined_canvas: String = canvas_lines.iter().map(|l| l.to_string()).collect();
    assert!(combined_canvas.contains("Run Flow (r)"));
    assert!(combined_canvas.contains("New Card"));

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
    let lines = render_canvas(&canvas, area);
    let (zin_x, zin_y) = (0..5).find_map(|row| lines[row].to_string().find("Zoom+").map(|c| (c as u16, row as u16))).unwrap();
    let (zout_x, zout_y) = (0..5).find_map(|row| lines[row].to_string().find("Zoom-").map(|c| (c as u16, row as u16))).unwrap();
    let (z100_x, z100_y) = (0..5).find_map(|row| lines[row].to_string().find("100%").map(|c| (c as u16, row as u16))).unwrap();

    let zoom_in_action = canvas.handle_mouse_down(zin_x, zin_y, area);
    assert_eq!(canvas.zoom_level.percent, 110);
    assert!(matches!(zoom_in_action, CanvasAction::StatusMessage(_)));

    let zoom_out_action = canvas.handle_mouse_down(zout_x, zout_y, area);
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert!(matches!(zoom_out_action, CanvasAction::StatusMessage(_)));

    canvas.handle_mouse_down(zin_x, zin_y, area); // Zoom in first
    let reset_action = canvas.handle_mouse_down(z100_x, z100_y, area);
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

#[test]
fn test_rearrange_wraps_sequential_cards_across_multiple_tiers_when_exceeding_canvas_width() {
    use vimai::flow_canvas::card::ExecutionKind;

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
    use vimai::flow_canvas::card::ExecutionKind;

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
    use vimai::flow_canvas::card::ExecutionKind;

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

#[test]
fn test_flow_mode_hides_terminal_by_default_and_alt_z_shows_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Default: Flow canvas inactive, terminal not collapsed
    assert!(!app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);

    let render_screen = |app: &mut VimaiApp| -> String {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        terminal.draw(|f| app.render(f)).unwrap();
        let buf = terminal.backend().buffer();
        let mut rendered = String::new();
        for y in 0..40 {
            for x in 0..140 {
                rendered.push_str(buf[(x, y)].symbol());
            }
            rendered.push('\n');
        }
        rendered
    };

    // Open Flow Canvas -> terminal is hidden by default
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let rendered_hidden = render_screen(&mut app);
    assert!(rendered_hidden.contains("Flow Bar:"), "Expected Flow Canvas rendered");
    assert!(!rendered_hidden.contains("TERMINAL"), "Expected Terminal hidden in flow mode");
    assert!(!rendered_hidden.contains("EDITOR"), "Editor must not be shown in flow mode");

    // Pressing Alt+z shows the terminal again
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    assert_eq!(app.maximized_pane, None);

    let rendered_shown = render_screen(&mut app);
    assert!(rendered_shown.contains("Flow Bar:"), "Expected Flow Canvas rendered in top pane");
    assert!(rendered_shown.contains("TERMINAL"), "Expected Terminal pane shown after Alt+z");
    assert!(!rendered_shown.contains("EDITOR"), "Editor must not be shown in flow mode");

    // Calling open_custom_flow_canvas while already in flow mode preserves user's Alt+z toggle
    app.open_custom_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);

    // Pressing Alt+z again hides the terminal again
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.flow_terminal_collapsed);

    let rendered_rehidden = render_screen(&mut app);
    assert!(rendered_rehidden.contains("Flow Bar:"));
    assert!(!rendered_rehidden.contains("TERMINAL"));

    // Closing flow mode and re-entering hides terminal by default again
    app.close_flow_canvas();
    assert!(!app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);
    app.open_custom_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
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

    // 'f' sets to Loop
    let act_l = canvas.handle_key(KeyCode::Char('f'), KeyModifiers::empty());
    assert!(matches!(act_l, CanvasAction::StatusMessage(msg) if msg.contains("[LOOP]")));

    // 'i' sets to If
    let act_i = canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(matches!(act_i, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));
}

#[test]
fn test_flow_canvas_payload_toggle_for_condition_and_loop() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. Condition card: payload toggles between Prompt and Python!
    let cond_id = canvas.add_condition_card("data != None", CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(cond_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Python
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // Press 't' toggles Python -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // 2. Loop card: payload toggles between Prompt and Python!
    let loop_id = canvas.add_loop_card("for x in items:", CardPayloadKind::Python);
    canvas.selected_card_id = Some(loop_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // Press 't' toggles Python -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Python
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // 3. Task card: payload toggles between Prompt and Program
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
fn test_task_omitted_and_if_loop_rendered_beside_node_number() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_kind("Step 1", CardKind::Task, CardPayloadKind::Prompt);
    let id2 = canvas.add_custom_card_with_kind("Check", CardKind::Task, CardPayloadKind::Prompt);
    let id3 = canvas.add_custom_card_with_kind("Repeat", CardKind::Task, CardPayloadKind::Prompt);

    canvas.get_card_mut(&id1).unwrap().title = "Node 1".to_string();
    canvas.get_card_mut(&id1).unwrap().subtitle = "[TASK]".to_string(); // simulate legacy JSON subtitle
    canvas.get_card_mut(&id2).unwrap().title = "Node 2".to_string();
    canvas.get_card_mut(&id2).unwrap().set_card_kind(CardKind::Condition);
    canvas.get_card_mut(&id3).unwrap().title = "Node 3".to_string();
    canvas.get_card_mut(&id3).unwrap().set_card_kind(CardKind::Loop);
    canvas.rearrange_cards();

    let area = Rect::new(0, 0, 140, 35);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // Task is default so neither [TASK] nor Task appears anywhere
    assert!(!full_text.contains("[TASK]"));
    assert!(!full_text.contains("Task"));

    // [IF] and [LOOP] are rendered on Row 0 directly beside the node number/title
    let c2_y = canvas.get_card(&id2).unwrap().y as usize;
    let c3_y = canvas.get_card(&id3).unwrap().y as usize;
    assert!(lines[c2_y].to_string().contains("Node 2 [IF]"));
    assert!(lines[c3_y].to_string().contains("Node 3 [LOOP]"));

    // Row 1 does not repeat [IF], [LOOP], or [TASK]
    assert!(!lines[c2_y + 1].to_string().contains("[IF]"));
    assert!(!lines[c3_y + 1].to_string().contains("[LOOP]"));
    assert!(!lines[canvas.get_card(&id1).unwrap().y as usize + 1].to_string().contains("[TASK]"));
}

#[test]
fn test_flow_canvas_automatic_execution_kind_deduction() {
    use vimai::flow_canvas::card::ExecutionKind;

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. A new card without parents is Parallel ("If not parent then it is parallel")
    let root = canvas.add_custom_card_with_details("Root Task", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);

    // 2. Add second card (also initially no parents -> Parallel)
    let child1 = canvas.add_custom_card_with_details("Worker 1", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);

    // Connect root ──► child1: child1 now has 1 parent (root), and no other card shares root
    // Therefore child1 is Sequential after root
    canvas.connect(&root, &child1);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Sequential);

    // 3. Add third card (child2) and connect root ──► child2
    // Now both child1 and child2 share the SAME parent (root)!
    // "If for two or more cards parents are same then both cards are parallel after parent is executed"
    let child2 = canvas.add_custom_card_with_details("Worker 2", ExecutionKind::Parallel);
    canvas.connect(&root, &child2);

    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);

    // 4. Add fourth card (child3) and connect root ──► child3
    // All three share the same parent -> all three are Parallel
    let child3 = canvas.add_custom_card_with_details("Worker 3", ExecutionKind::Parallel);
    canvas.connect(&root, &child3);

    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child3).unwrap().execution_kind, ExecutionKind::Parallel);

    // 5. Add a join/barrier gate that waits for all 3 parallel workers
    let gate = canvas.add_custom_card_with_details("Join Gate", ExecutionKind::Parallel);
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

#[test]
fn test_render_cards_do_not_contain_sequential_or_parallel_labels() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // Verify neither lowercase nor uppercase sequential/parallel appear inside rendered card boxes
    assert!(!full_text.contains("Sequential"));
    assert!(!full_text.contains("Parallel"));
    assert!(!full_text.contains("SEQUENTIAL"));
    assert!(!full_text.contains("PARALLEL"));

    // Verify card titles are still properly rendered
    assert!(full_text.contains("Feature Specification"));
    assert!(full_text.contains("Code Implementation"));
    assert!(full_text.contains("Unit Test Generator"));
    assert!(full_text.contains("Security Audit"));
}

#[test]
fn test_toolbar_word_wrapping_in_narrow_viewport() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    // In a narrow viewport of width 60, toolbar buttons cannot fit on a single line
    let area = Rect::new(0, 0, 60, 40);
    let lines = render_canvas(&canvas, area);

    // Verify Flow Bar: prefix and buttons are distributed across multiple rows
    let line0 = lines[0].to_string();
    assert!(line0.contains("Flow Bar:"));
    assert!(line0.contains("Run Flow (r)"));
    assert!(line0.contains("New Card"));

    let combined_top = lines.iter().take(6).map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(combined_top.contains("Rearrange"));
    assert!(!combined_top.contains("Rename Flow"));
    assert!(!combined_top.contains("Del (x)"));
    assert!(!combined_top.contains("New Flow"));
    assert!(!combined_top.contains("Esc"));

    // Also verify mouse click hit testing matches wrapped layout
    // Click on Rearrange button which wrapped
    let found_rearrange = (0..5).find_map(|row| {
        let text = lines[row].to_string();
        text.find("Rearrange").map(|col| (col as u16, row as u16))
    });
    assert!(found_rearrange.is_some(), "Rearrange button must be visible in wrapped toolbar");
    let (rearrange_x, rearrange_y) = found_rearrange.unwrap();

    let action = canvas.handle_mouse_down(rearrange_x, rearrange_y, area);
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Esc key when idle does not close flow canvas
    let esc_action = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_action, CanvasAction::None);
}

#[test]
fn test_flow_canvas_user_customizations_suite() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // 1. Bottom bar where Flow Pipeline was written is now renamed to Card Bar:
    let info_line = lines[area.height as usize - 2].to_string();
    assert!(info_line.contains("Card Bar:"));
    assert!(!info_line.contains("Flow Pipeline:"));
    assert!(info_line.contains("[Edit (e)]"));
    assert!(info_line.contains("[Rename Card (F2)]"));
    assert!(info_line.contains("[Delete Card (x)]"));
    assert!(info_line.contains("[Kind (k)]"));
    assert!(info_line.contains("[Link (l)]"));
    assert!(info_line.contains("[Unlink (u)]"));
    assert!(info_line.contains("[Run Card (Enter)]"));

    // Removed if, add, loop, session from card bar
    assert!(!info_line.contains("[If (i)]"));
    assert!(!info_line.contains("[Add (n)]"));
    assert!(!info_line.contains("[Loop (f)]"));
    assert!(!info_line.contains("[Session (s)]"));

    // 2. Top bar is prefixed as Flow Bar: and has no icons
    let top_lines = lines.iter().take(4).map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
    assert!(top_lines.contains("Flow Bar:"));
    assert!(top_lines.contains("[Run Flow (r)]"));
    assert!(top_lines.contains("[New Card (n)]"));
    assert!(top_lines.contains("[If (i)]"));
    assert!(top_lines.contains("[Loop (f)]"));
    assert!(!top_lines.contains("[Rename Flow (F3)]"));
    assert!(top_lines.contains("[Delete Flow (disabled)]"));

    // Removed edit, session, link, unlink, Del, New Flow, and Esc from flow bar
    assert!(!top_lines.contains("[Edit (e)]"));
    assert!(!top_lines.contains("[Session (s)]"));
    assert!(!top_lines.contains("[Link (l)]"));
    assert!(!top_lines.contains("[Unlink (u)]"));
    assert!(!top_lines.contains("[Del (x)]"));
    assert!(!top_lines.contains("[New Flow (N)]"));
    assert!(!top_lines.contains("[Esc]"));
    assert!(!top_lines.contains("▶"));
    assert!(!top_lines.contains("⊕"));
    assert!(!top_lines.contains("✂"));
    assert!(!top_lines.contains("🗑"));
    assert!(!top_lines.contains("⌕"));
    assert!(!top_lines.contains("⇄"));
    assert!(!top_lines.contains("↻"));
    assert!(!top_lines.contains("✏"));
    assert!(!top_lines.contains("✕"));

    // 3. Icon left of name (say Card 1 / Specification) is removed
    assert!(!full_text.contains("◎ Feature Specification"));
    assert!(!full_text.contains("▣ Code Implementation"));
    assert!(full_text.contains("Feature Specification"));
    assert!(full_text.contains("Code Implementation"));

    // 4. Card does NOT have phrase "In Queue"
    assert!(!full_text.contains("IN QUEUE"));
    assert!(!full_text.contains("In Queue"));

    // 5. Selected card is highlighted with bold box border glyphs
    let spec_y = canvas.get_card("spec").unwrap().y as usize;
    let spec_top = lines[spec_y].to_string();
    assert!(spec_top.contains("┏━"), "Selected card must use bold corner ┏━");
    assert!(spec_top.contains("━┓"), "Selected card must use bold corner ━┓");

    // 6. Arrow keys navigate between cards without moving their positions
    let initial_x = canvas.get_card("spec").unwrap().x;
    let initial_y = canvas.get_card("spec").unwrap().y;
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(canvas.get_card("spec").unwrap().x, initial_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, initial_y);
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("sec_audit"));
    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));

    // 7. Double click on card triggers inline prompt/python file edit
    let card_x = initial_x + 2;
    let card_y = initial_y + 2;
    canvas.handle_mouse_down(card_x, card_y, area);
    // Click again immediately -> double click!
    let edit_action = canvas.handle_mouse_down(card_x, card_y, area);
    assert!(canvas.is_editing());
    assert!(matches!(edit_action, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    // When editing, typing updates edit_input and rendered card displays > [input_]
    canvas.edit_input.clear();
    canvas.handle_key(KeyCode::Char('m'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('y'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('.'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('p'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('y'), KeyModifiers::empty());

    let edit_lines = render_canvas(&canvas, area);
    let edit_text: String = edit_lines.iter().map(|l| l.to_string()).collect();
    assert!(edit_text.contains("> ["));
    assert!(edit_text.contains("my.py_]"));

    // Enter confirms edit and automatically sets prompt to "Run my.py" by default with file attached
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    let updated_spec = canvas.get_card("spec").unwrap();
    assert_eq!(updated_spec.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Python);
    assert_eq!(updated_spec.prompt, "Run my.py");
    assert_eq!(updated_spec.files, vec!["my.py"]);

    // 8. Edit shortcut 'e' triggers inline edit as well
    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    // 9. Esc key does not close flow canvas
    let esc_action = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_action, CanvasAction::None);
}

#[test]
fn test_flow_canvas_separate_rename_card_and_flow() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 160, 40);

    // Initial default flow name
    assert_eq!(canvas.flow_name, "Agent Workflow");

    // 1. Flow Bar does NOT contain Rename Flow
    let lines = render_canvas(&canvas, area);
    let top_bar = lines.iter().take(5).map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
    assert!(!top_bar.contains("Rename Flow"), "Flow Bar must not contain Rename Flow");

    let flow_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(flow_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));

    // Type new flow name "My New Pipeline"
    while !canvas.flow_rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "My New Pipeline".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let confirm_flow = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert_eq!(canvas.flow_name, "My New Pipeline");
    assert!(matches!(confirm_flow, CanvasAction::StatusMessage(msg) if msg.contains("My New Pipeline")));

    // 2. Rename card via bottom bar click
    let bottom_row = area.height - 2;
    let b_text = lines[bottom_row as usize].to_string();
    let card_rx = b_text.find("Rename Card").expect("Rename Card button in bottom bar") as u16;

    let card_act = canvas.handle_mouse_down(card_rx, bottom_row, area);
    assert!(canvas.is_renaming());
    assert!(matches!(card_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));

    // Type new card title "Architecture Spec"
    while !canvas.rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Architecture Spec".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let confirm_card = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert_eq!(canvas.selected_card().unwrap().title, "Architecture Spec");
    assert!(matches!(confirm_card, CanvasAction::StatusMessage(msg) if msg.contains("Architecture Spec")));

    // 3. F3 triggers Flow rename
    let f3_flow_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(f3_flow_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    let esc_flow = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert!(matches!(esc_flow, CanvasAction::StatusMessage(msg) if msg.contains("Flow rename cancelled")));

    // Shift+F2 also triggers Flow rename as alias
    let shift_f2_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::SHIFT);
    assert!(canvas.is_renaming_flow());
    assert!(matches!(shift_f2_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    let _ = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());

    // 4. F2 with card selected triggers Card rename
    let f2_card_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(f2_card_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    let esc_card = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(esc_card, CanvasAction::StatusMessage(msg) if msg.contains("Card rename cancelled")));
}

#[test]
fn test_double_click_card_add_prompt_and_multiple_files_across_languages() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 160, 40);

    // 1. Double click to edit card
    let spec_card = canvas.get_card("spec").unwrap();
    let cx = spec_card.x + 2;
    let cy = spec_card.y + 2;
    canvas.handle_mouse_down(cx, cy, area);
    canvas.handle_mouse_down(cx, cy, area);
    assert!(canvas.is_editing());

    // 2. Add multiple files without prompt: e.g. "server.js client.ts"
    canvas.edit_input = "server.js client.ts".to_string();
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated = canvas.get_card("spec").unwrap();
    // Default prompt is "Run <filename...>"
    assert_eq!(updated.prompt, "Run server.js client.ts");
    assert_eq!(updated.files, vec!["server.js", "client.ts"]);
    assert_eq!(updated.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);

    // 3. Edit with custom prompt and multiple files
    canvas.start_editing_selected();
    canvas.edit_input = "Refactor database queries in db.py and routes.js".to_string();
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated2 = canvas.get_card("spec").unwrap();
    assert_eq!(updated2.prompt, "Refactor database queries in db.py and routes.js");
    assert_eq!(updated2.files, vec!["db.py", "routes.js"]);
    assert_eq!(updated2.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);

    // 4. Tab cycling is not restricted to Python; it cycles available workspace files
    canvas.start_editing_selected();
    canvas.edit_input.clear();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    assert!(canvas.edit_input.starts_with("Run "));
    let first_tab = canvas.edit_input.clone();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    let second_tab = canvas.edit_input.clone();
    // Cycling changes the file
    assert_ne!(first_tab, second_tab);
    assert!(second_tab.starts_with("Run "));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());
}

#[test]
fn test_vimai_app_tab_navigates_panes_and_arrows_navigate_cards() {
    use vimai::app::types::SECONDARY_PANE_ID;

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());

    // Enter Flow Canvas forward from sidebar via Tab -> goes straight to pane 1
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));

    // Terminal is hidden by default in flow mode, so Tab skips hidden terminal -> sidebarNav
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Pressing Alt+z shows the terminal, after which Tab moves directly into terminal
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Shift+Tab (BackTab and Tab+SHIFT) moves back directly between panes
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebar");

    // Re-enter Flow Canvas with Tab and navigate across cards using arrow keys
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let spec_pos = (
        app.active_flow_canvas().get_card("spec").unwrap().x,
        app.active_flow_canvas().get_card("spec").unwrap().y,
    );
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(
        (
            app.active_flow_canvas().get_card("spec").unwrap().x,
            app.active_flow_canvas().get_card("spec").unwrap().y,
        ),
        spec_pos
    );

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("code_impl"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("unit_tests"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("sec_audit"));
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("completeness"));
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("mock_audit"));
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("mock_audit"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));

    // While editing a card in Flow Canvas, Tab cycles files instead of leaving pane
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_editing());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // After leaving edit mode, Tab moves directly from Flow Canvas to terminal even with cards present
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebar");

    // Alt+n / Alt+b are no longer bound to focus_next / focus_previous
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::Char('b'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn test_vimai_app_all_flow_shortcuts_end_to_end() {
    use vimai::app::types::SECONDARY_PANE_ID;
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind};

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Activate AI Coder in sidebar -> opens Custom Flow Canvas with Terminal hidden and no EDITOR tab
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    app.focused = "sidebar".to_string();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
    assert!(!app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("EDITOR"));

    // 2. Sidebar AddFlow shortcuts with Shift modifiers and F2
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);

    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Loop);

    app.handle_key_event(KeyCode::Char('C'), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().selected_card().unwrap().schedule.is_some());

    // Pressing 'n' while on a Loop adds an inner card inside that Loop; 'x' removes it; 'k' toggles back to Task
    let loop_id = app.active_flow_canvas().selected_card_id.clone().unwrap();
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);
    assert_eq!(app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards.len(), 2);
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards.len(), 1);
    app.active_flow_canvas_mut().selected_card_id = Some(loop_id.clone());
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Task);

    // F2 in AddFlow sidebar must NOT open file rename popup
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // Shift+R in AddFlow sidebar enters card rename without opening file rename popup
    app.handle_key_event(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(!app.rename_popup.is_visible);
    assert!(app.active_flow_canvas().is_renaming());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // Shift+N creates a new flow in sidebar with 3 default tasks, Shift+F switches back to saved flow
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    assert_eq!(app.active_flow_canvas().cards.len(), 3);
    app.handle_key_event(KeyCode::Char('F'), KeyModifiers::SHIFT);
    assert!(!app.active_flow_canvas().cards.is_empty());

    // 3. Focus Flow Canvas via Tab -> tests all Flow Canvas shortcuts through VimaiApp::handle_key_event
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Add second card via 'n'
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 2);

    // Edit selected card via 'e', type file, confirm with Enter
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_editing());
    for ch in "script.py".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_editing());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().prompt, "Run script.py");
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Python);

    // Rename selected card via F2 through VimaiApp (must NOT trigger file rename popup)
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
    assert!(app.active_flow_canvas().is_renaming());
    while !app.active_flow_canvas().rename_input.is_empty() {
        app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Runner".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_renaming());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().title, "Runner");

    // Rename Flow via F3 and Shift+F2
    app.handle_key_event(KeyCode::F(3), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_renaming_flow());
    while !app.active_flow_canvas().flow_rename_input.is_empty() {
        app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "My Flow".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().flow_name, "My Flow");

    app.handle_key_event(KeyCode::F(2), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().is_renaming_flow());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_renaming_flow());

    // Card kind / payload / cron toggles: k, i, f, t, C
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Condition);
    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Loop);
    app.handle_key_event(KeyCode::Char('i'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Condition);
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Python);
    app.handle_key_event(KeyCode::Char('C'), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().selected_card().unwrap().schedule.is_some());

    // Unlink ('u'), Link ('l'), DAG cycle rejection, Unlink ('u'), Rearrange ('a')
    // Adding Card 2 via 'n' keeps both Card 1 and Card 2 independent (Parallel, 0 edges).
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().execution_kind, ExecutionKind::Parallel);

    // Move Left to Card 1 and link ('l') -> asks Continue / New Session (default Continue Session)
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_selecting_link_session());
    assert_eq!(app.active_flow_canvas().link_session_index, 0);
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_linking());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);
    assert_eq!(app.active_flow_canvas().edges[0].session_mode, LinkSessionMode::Continue);

    // Move Right to Card 2: pressing 'l' would create a cycle Card 2 -> Card 1 and must be rejected.
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);

    // Move Left to Card 1, unlink ('u') -> 0 edges, then relink ('l' -> '2' + Enter for New Session) -> 1 edge, then unlink again
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_selecting_link_session());
    app.handle_key_event(KeyCode::Char('2'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);
    assert_eq!(app.active_flow_canvas().edges[0].session_mode, LinkSessionMode::New);
    app.handle_key_event(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Char('a'), KeyModifiers::empty());

    // Zoom (+, -, 0, ], [)
    app.handle_key_event(KeyCode::Char('+'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 110);
    app.handle_key_event(KeyCode::Char('-'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);
    app.handle_key_event(KeyCode::Char(']'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 110);
    app.handle_key_event(KeyCode::Char('['), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);
    app.handle_key_event(KeyCode::Char(']'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('0'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);

    // Move card via Arrows / Shift+Arrows and Space grab / Enter drop
    let cur_id = app.active_flow_canvas().selected_card_id.clone().unwrap();
    let x0 = app.active_flow_canvas().get_card(&cur_id).unwrap().x;
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Right, KeyModifiers::SHIFT);
    assert_eq!(app.active_flow_canvas().get_card(&cur_id).unwrap().x, x0 + 3);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    // Run Card (Enter, not R) and Run Flow (r)
    app.handle_key_event(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(!matches!(app.active_flow_canvas().selected_card().unwrap().status, CardStatus::Running { .. }));
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(app.active_flow_canvas().selected_card().unwrap().status, CardStatus::Running { .. }));
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_running);

    // Delete cards ('x') and Delete empty flow ('D')
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 0);
    app.handle_key_event(KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert!(app.status_message.as_deref().unwrap_or_default().contains("deleted"));

    // NewFlow (Shift+N) & SwitchFlow (Shift+F) directly from Flow Canvas
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    assert!(app.is_flow_canvas_active());
    app.handle_key_event(KeyCode::Char('F'), KeyModifiers::SHIFT);
    assert!(app.is_flow_canvas_active());

    // Global Alt+z shows/hides terminal in flow mode & Tab into Terminal pane works when shown
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);

    app.active_flow_canvas_mut().cards.clear();
    app.active_flow_canvas_mut().selected_card_id = None;
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Alt+z on visible Terminal pane maximizes/restores it
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(SECONDARY_PANE_ID));
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, None);
}

#[test]
fn test_auto_rearrange_on_add_link_unlink_and_delete() {
    use vimai::flow_canvas::card::{CardPayloadKind, ExecutionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    // 1. Adding cards automatically arranges them in grid coordinates (x = 4, 42, 80 at y = 4)
    let id1 = canvas.add_custom_card_with_details("A", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id1).unwrap().y, 4);

    // Manually displace id1; adding another card auto-rearranges cleanly
    canvas.get_card_mut(&id1).unwrap().x = 55;
    canvas.get_card_mut(&id1).unwrap().y = 19;
    let id2 = canvas.add_if_card("B", CardPayloadKind::Prompt);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id1).unwrap().y, 4);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().y, 4);

    let id3 = canvas.add_loop_card("C", CardPayloadKind::Prompt);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 80);
    assert_eq!(canvas.get_card(&id3).unwrap().y, 4);

    // 2. Linking rearranges in topological layers (id1 -> id3, id3 -> id2)
    // Put id3 downstream of id1, then id2 downstream of id3:
    canvas.connect(&id1, &id3);
    canvas.connect(&id3, &id2);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 80);

    // Cyclic link (id2 -> id1) is rejected to keep graph a DAG
    assert_eq!(canvas.connect(&id2, &id1), None);
    assert_eq!(canvas.edges.len(), 2);

    // 3. Unlinking via 'u' / disconnect_outgoing auto-rearranges remaining graph cleanly
    canvas.selected_card_id = Some(id3.clone());
    canvas.handle_key(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 4);

    // Unlink everything back to a disconnected grid
    canvas.disconnect_all();
    assert_eq!(canvas.edges.len(), 0);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 80);

    // 4. Deleting a card via 'x' auto-rearranges remaining cards into leading slots
    canvas.selected_card_id = Some(id1.clone());
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(canvas.cards.len(), 2);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id2).unwrap().y, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id3).unwrap().y, 4);

    // Deleting remaining cards until empty succeeds safely
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert!(canvas.cards.is_empty());
}

#[test]
fn test_auto_rearrange_when_navigating_to_flow() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Activate AI Coder sidebar and create two saved flows
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    app.focused = "sidebar".to_string();

    // Flow A with 2 connected cards
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 2);

    // Manually displace cards on Flow A before saving and switching away
    {
        let canvas = app.active_flow_canvas_mut();
        canvas.cards[0].x = 77;
        canvas.cards[0].y = 22;
        canvas.cards[1].x = 99;
        canvas.cards[1].y = 28;
    }

    // Create Flow B (triggers autosave of Flow A with the displaced positions)
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 4);

    // Navigate down in sidebar to reach Flow A (saved flow item)
    // Index 0 = [1] Flow, 1 = [+ Flow], 2.. = saved flows sorted newest-first
    let mut reached_flow_a = false;
    for _ in 0..5 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
        if app.active_flow_canvas().cards.len() == 2 {
            reached_flow_a = true;
            break;
        }
    }
    assert!(reached_flow_a, "Should navigate to 2-card Flow A in sidebar");

    // Navigating to Flow A automatically rearranged it into clean topological layers
    {
        let canvas = app.active_flow_canvas();
        assert_eq!(canvas.cards[0].x, 4);
        assert_eq!(canvas.cards[0].y, 4);
        assert_eq!(canvas.cards[1].x, 42);
        assert_eq!(canvas.cards[1].y, 4);
    }

    // Navigate away to Summarize (closes Flow Canvas), displace card, then navigate back Up
    while app.is_flow_canvas_active() {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    {
        let plugin = app.sidebar_host.get_plugin_mut("aicoder").unwrap();
        let canvas = plugin.custom_flow_canvas_mut().unwrap();
        canvas.cards[0].x = 61;
        canvas.cards[0].y = 19;
    }
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.active_flow_canvas().cards[0].x, 4);
    assert_eq!(app.active_flow_canvas().cards[0].y, 4);

    // Navigating directly via open_flow_canvas() also rearranges displaced cards
    app.close_flow_canvas();
    app.active_flow_canvas_mut().cards[0].x = 55;
    app.open_flow_canvas();
    assert_eq!(app.active_flow_canvas().cards[0].x, 4);
}

#[test]
fn test_dag_prevents_cycles_and_allows_diamonds() {
    use vimai::flow_canvas::card::ExecutionKind;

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
    use vimai::flow_canvas::card::ExecutionKind;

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

#[test]
fn test_loop_always_contains_initial_card_and_blocks_deleting_last() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, ExecutionKind};
    use vimai::flow_canvas::render::render_canvas;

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
    use vimai::flow_canvas::render::render_canvas;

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

#[test]
fn test_rearrange_keeps_connected_dag_and_independent_cards_on_screen() {
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::flow_canvas::render::render_canvas;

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
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::flow_canvas::render::render_canvas;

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

#[test]
fn test_loop_expand_collapse_button_alt_z_and_esc_terminal_toggle() {
    use vimai::flow_canvas::card::CardPayloadKind;
    use vimai::flow_canvas::render::render_canvas;

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Enter Custom Flow Mode via AI Coder
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);

    // Focus Flow Canvas (Pane 1) and add a Task card + a Loop card
    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    let task_id = app.active_flow_canvas().selected_card_id.clone().unwrap();

    // Clear selection via Esc so 'f' adds a separate Loop card (Expanded by default!)
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(app.active_flow_canvas().selected_card_id.is_none());

    let loop_id = app.active_flow_canvas_mut().add_loop_card("Run checks", CardPayloadKind::Prompt);
    let inner1_id = app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards[0].id.clone();
    assert!(!app.active_flow_canvas().get_card(&loop_id).unwrap().is_collapsed, "Loop must be expanded by default");

    // Add a second inner card so Loop box is wide/tall when expanded
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards.len(), 2);
    let inner2_id = app.active_flow_canvas().selected_card_id.clone().unwrap();
    app.active_flow_canvas_mut().selected_card_id = Some(loop_id.clone());

    let area = Rect::new(0, 0, 140, 42);
    let expanded_render: String = render_canvas(app.active_flow_canvas(), area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(expanded_render.contains("[▾ Alt+z]"), "Expanded Loop must show [▾ Alt+z] button");
    let inner1_title = app.active_flow_canvas().get_card(&inner1_id).unwrap().title.clone();
    let inner2_title = app.active_flow_canvas().get_card(&inner2_id).unwrap().title.clone();
    assert!(expanded_render.contains(&inner1_title));
    assert!(expanded_render.contains(&inner2_title));
    let expanded_dims = {
        let lc = app.active_flow_canvas().get_card(&loop_id).unwrap();
        (lc.width, lc.height)
    };

    // Press Alt+z while Loop card is selected -> collapses Loop (and leaves terminal hidden!)
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.active_flow_canvas().get_card(&loop_id).unwrap().is_collapsed);
    assert!(app.flow_terminal_collapsed, "Alt+z on Loop must collapse Loop, not show terminal");
    let collapsed_dims = {
        let lc = app.active_flow_canvas().get_card(&loop_id).unwrap();
        (lc.width, lc.height)
    };
    assert!(collapsed_dims.0 < expanded_dims.0 && collapsed_dims.1 < expanded_dims.1);

    let collapsed_lines: Vec<String> = render_canvas(app.active_flow_canvas(), area)
        .iter()
        .map(|l| l.to_string())
        .collect();
    let collapsed_render = collapsed_lines.join("\n");
    assert!(collapsed_render.contains("[▸ Alt+z]"), "Collapsed Loop must show [▸ Alt+z] button");
    assert!(!collapsed_render.contains(&inner1_title));
    assert!(!collapsed_render.contains(&inner2_title));

    // Clicking [▸ Alt+z] button on the collapsed Loop expands it back
    let (bx, by, _bw, _) = app.active_flow_canvas().get_card(&loop_id).unwrap().loop_toggle_button_rect().unwrap();
    let click_act = app.active_flow_canvas_mut().handle_mouse_down(bx + 2, by, area);
    assert!(matches!(click_act, CanvasAction::StatusMessage(msg) if msg.contains("Expanded Loop")));
    assert!(!app.active_flow_canvas().get_card(&loop_id).unwrap().is_collapsed);

    // Pressing Alt+z while an inner card inside the Loop is selected collapses the Loop and selects the Loop card
    app.active_flow_canvas_mut().selected_card_id = Some(inner2_id.clone());
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.active_flow_canvas().get_card(&loop_id).unwrap().is_collapsed);
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(loop_id.as_str()));
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.active_flow_canvas().get_card(&loop_id).unwrap().is_collapsed);

    // Pressing Esc on any node (Loop, inner card, or Task) leaves NO card selected; then Alt+z toggles terminal!
    for node_id in [loop_id.clone(), inner1_id.clone(), task_id.clone()] {
        app.active_flow_canvas_mut().selected_card_id = Some(node_id);
        app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
        assert_eq!(
            app.active_flow_canvas().selected_card_id,
            None,
            "Esc on any node must clear card selection"
        );
    }

    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed, "After Esc clears selection, Alt+z must show terminal");
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.flow_terminal_collapsed, "Pressing Alt+z again must collapse terminal");
}

#[test]
fn test_aicoder_auto_selects_and_opens_only_or_first_flow_by_default() {
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::plugins::aicoder::{AiCoderNavTarget, AiCoderPlugin};

    // Case 1: Single saved flow exists -> going to aicoder selects and opens it automatically
    let dir_one = tempfile::tempdir().unwrap();
    {
        let cfg = vimai::config::Config::default();
        let mut setup = AiCoderPlugin::new(dir_one.path(), &cfg);
        setup.custom_flow_workflow.add_card("Single Flow Alpha", ExecutionKind::Parallel);
    }
    let only_flow_name = {
        let entries: Vec<_> = std::fs::read_dir(dir_one.path().join("flows"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
            .collect();
        assert_eq!(entries.len(), 1);
        entries[0].file_name().to_string_lossy().to_string()
    };

    let mut app_one = VimaiApp::new(dir_one.path()).unwrap();
    // Simulate starting in Explorer and navigating to AI Coder
    let cmds_exp = app_one.sidebar_host.activate_view("explorer");
    for c in cmds_exp {
        app_one.apply_sidebar_command(c);
    }
    assert!(!app_one.is_flow_canvas_active());

    let cmds_ai = app_one.sidebar_host.activate_view("aicoder");
    for c in cmds_ai {
        app_one.apply_sidebar_command(c);
    }
    assert!(app_one.is_flow_canvas_active(), "Going to aicoder with 1 flow must open Flow Canvas");
    assert_eq!(app_one.active_flow_canvas().cards.len(), 1);
    assert_eq!(app_one.active_flow_canvas().cards[0].prompt, "Single Flow Alpha");
    let aicoder_sidebar = app_one.sidebar_host.render_active_lines(45).join("\n");
    assert!(
        aicoder_sidebar.contains(&format!(">     ● {} ", only_flow_name))
            || aicoder_sidebar.contains(&format!("● {} (1 card) [Active]", only_flow_name)),
        "Sidebar must select and mark the single flow active:\n{}",
        aicoder_sidebar
    );
    assert_eq!(app_one.sidebar_host.get_plugin("aicoder").unwrap().selected_index(), Some(2));

    // Case 2: Multiple saved flows exist -> startup and going to aicoder selects & opens the first flow by default
    let dir_many = tempfile::tempdir().unwrap();
    let (first_flow_name, first_prompt);
    {
        let cfg = vimai::config::Config::default();
        let mut setup = AiCoderPlugin::new(dir_many.path(), &cfg);
        setup.custom_flow_workflow.add_card("First Created", ExecutionKind::Parallel);
        let _ = setup.custom_flow_workflow.rename_flow(
            &setup.custom_flow_workflow.current_flow_filename.clone().unwrap(),
            "alpha_older.json",
        );
        setup.custom_flow_workflow.new_flow();
        setup.custom_flow_workflow.add_card("Newest Top Flow", ExecutionKind::Parallel);
        let _ = setup.custom_flow_workflow.rename_flow(
            &setup.custom_flow_workflow.current_flow_filename.clone().unwrap(),
            "zeta_first.json",
        );
        setup.custom_flow_workflow.refresh_saved_flows();
        first_flow_name = setup.custom_flow_workflow.saved_flows[0].filename.clone();
        first_prompt = "Newest Top Flow";
        assert_eq!(setup.custom_flow_workflow.saved_flows.len(), 2);
        assert_eq!(first_flow_name, "zeta_first.json");
    }

    // Launching VimaiApp directly on aicoder opens & selects first flow immediately
    let mut app_many = VimaiApp::new(dir_many.path()).unwrap();
    assert!(app_many.is_flow_canvas_active(), "Default startup on aicoder with flows must open first flow");
    assert!(
        app_many
            .active_flow_canvas()
            .cards
            .iter()
            .any(|c| c.prompt == first_prompt),
        "Expected auto-opened first flow to contain '{}'",
        first_prompt
    );
    assert_eq!(app_many.sidebar_host.get_plugin("aicoder").unwrap().selected_index(), Some(2));

    // Switching away to explorer and back to aicoder keeps first flow selected & open by default
    let cmds_away = app_many.sidebar_host.activate_view("explorer");
    for c in cmds_away {
        app_many.apply_sidebar_command(c);
    }
    assert!(!app_many.is_flow_canvas_active());

    let cmds_back = app_many.sidebar_host.activate_view("aicoder");
    for c in cmds_back {
        app_many.apply_sidebar_command(c);
    }
    assert!(app_many.is_flow_canvas_active());
    assert!(
        app_many
            .active_flow_canvas()
            .cards
            .iter()
            .any(|c| c.prompt == first_prompt),
        "Expected auto-opened first flow to contain '{}'",
        first_prompt
    );
    assert_eq!(app_many.sidebar_host.get_plugin("aicoder").unwrap().selected_index(), Some(2));
    let _ = AiCoderNavTarget::FlowItem(0);
}

#[test]
fn test_link_always_asks_session_mode_across_single_target_loop_and_wire_drag() {
    use vimai::flow_canvas::card::CardPayloadKind;
    use vimai::flow_canvas::render::render_canvas_with_a11y;

    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 140, 42);
    canvas.set_viewport(area.width, area.height);

    // 1. Two cards (only 1 valid target): pressing 'l' or clicking [Link (l)] still asks New vs Continue Session
    let c1 = canvas.add_custom_card_with_details("First", ExecutionKind::Parallel);
    let c2 = canvas.add_custom_card_with_details("Second", ExecutionKind::Parallel);
    canvas.selected_card_id = Some(c1.clone());

    let act = canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_selecting_link_session());
    assert!(matches!(act, CanvasAction::StatusMessage(ref m) if m.contains("New Session") && m.contains("Continue Session")));
    assert!(canvas.edges.is_empty());

    // Pressing Esc cancels without creating an edge
    let cancel_act = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert!(matches!(cancel_act, CanvasAction::StatusMessage(ref m) if m.contains("cancelled")));
    assert!(canvas.edges.is_empty());

    // Clicking [Link (l)] on Card Bar opens session prompt; pressing 'n' + Enter links with New Session
    let link_btn = render_canvas(&canvas, area)
        .iter()
        .enumerate()
        .find_map(|(r, l)| l.to_string().find("[Link (l)]").map(|c| (c as u16 + 2, r as u16)))
        .unwrap();
    canvas.handle_mouse_down(link_btn.0, link_btn.1, area);
    assert!(canvas.is_selecting_link_session());
    assert_eq!(canvas.link_session_index, 0);
    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 1);
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.edges[0].session_mode, LinkSessionMode::New);

    // Render with New Session edge uses dashed horizontal wire '┄', writes "fresh" over arrow, and Card 2 inspector shows New Session
    canvas.selected_card_id = Some(c2.clone());
    let rendered_lines: Vec<String> = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect();
    let rendered = rendered_lines.join("\n");
    assert!(rendered.contains('┄'));
    assert!(rendered.contains("New Session"));
    let arrow_y = canvas.get_card(&c2).unwrap().input_port_pos().1 as usize;
    assert!(rendered_lines[arrow_y - 1].contains("fresh"), "Expected 'fresh' directly above arrow:\n{}", rendered);

    // 2. Inside a Loop with 2 inner cards (1 valid target): pressing 'l' defaults to Continue Session, 'c' + Enter links Continue Session
    let loop_id = canvas.add_loop_card("count=2", CardPayloadKind::Prompt);
    let inner2 = canvas.add_inner_card_to_loop(&loop_id).unwrap();
    let inner1 = canvas.get_card(&loop_id).unwrap().inner_cards[0].id.clone();
    canvas.selected_card_id = Some(inner1.clone());

    canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_selecting_link_session());
    // Screen-reader / roles accessibility renders [DIALOG] Link Session cleanly
    let mut a11y = vimai::config::AccessibilityConfig::default();
    a11y.enabled = true;
    a11y.screen_reader_mode = true;
    let a11y_popup = render_canvas_with_a11y(&canvas, area, &a11y)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(a11y_popup.contains("[DIALOG] Link Session"));

    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 1);
    canvas.handle_key(KeyCode::Char('c'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 0);
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_edges.len(), 1);
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_edges[0].session_mode, LinkSessionMode::Continue);

    let loop_rendered_lines: Vec<String> = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect();
    let inner_arrow_y = canvas.get_card(&inner2).unwrap().input_port_pos().1 as usize;
    assert!(
        loop_rendered_lines[inner_arrow_y - 1].contains("shared"),
        "Expected 'shared' directly above inner Loop arrow:\n{}",
        loop_rendered_lines.join("\n")
    );

    // 3. Mouse wire drag onto a cycle-forming card rejects immediately without opening session prompt
    let c2_out = canvas.get_card(&c2).unwrap().output_port_pos();
    let c1_in = canvas.get_card(&c1).unwrap().input_port_pos();
    canvas.handle_mouse_down(c2_out.0, c2_out.1, area);
    canvas.handle_mouse_drag(c1_in.0, c1_in.1, area);
    let cycle_up = canvas.handle_mouse_up(c1_in.0, c1_in.1, area);
    assert!(!canvas.is_linking());
    assert!(matches!(cycle_up, CanvasAction::StatusMessage(ref m) if m.contains("cycles are not allowed")));

    // 4. Wrap-around multi-tier wire also writes "fresh" / "shared" over the gutter wire
    let mut wrap_canvas = AgentFlowCanvas::new_empty();
    let wrap_area = Rect::new(0, 0, 120, 40);
    wrap_canvas.set_viewport(wrap_area.width, wrap_area.height);
    let w1 = wrap_canvas.add_custom_card_with_details("W1", ExecutionKind::Parallel);
    let w2 = wrap_canvas.add_custom_card_with_details("W2", ExecutionKind::Parallel);
    let w3 = wrap_canvas.add_custom_card_with_details("W3", ExecutionKind::Parallel);
    let w4 = wrap_canvas.add_custom_card_with_details("W4", ExecutionKind::Parallel);
    wrap_canvas.connect_with_session(&w1, &w2, LinkSessionMode::Continue);
    wrap_canvas.connect_with_session(&w2, &w3, LinkSessionMode::Continue);
    wrap_canvas.connect_with_session(&w3, &w4, LinkSessionMode::New);
    let wrap_render = render_canvas(&wrap_canvas, wrap_area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(wrap_render.contains("shared"));
    assert!(wrap_render.contains("fresh"));
}






