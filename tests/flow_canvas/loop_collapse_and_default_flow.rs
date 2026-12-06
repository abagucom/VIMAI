use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::engine::CanvasAction;

use vimai::flow_canvas::card::ExecutionKind;
use vimai::flow_canvas::render::render_canvas;
#[test]
fn test_loop_expand_collapse_button_alt_z_and_esc_terminal_toggle() {
    use vimai::flow_canvas::card::CardPayloadKind;
    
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
