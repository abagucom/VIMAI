use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::flow_canvas::card::{ExecutionKind, SessionKind};
use vimai::plugins::aicoder::{AiCoderPlugin, AiCoderSection};
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_aicoder_ui_arrow_keys_navigation_and_clamping() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);

    // Initial selected index
    let start_idx = plugin.selected_index().unwrap_or(0);

    // ── 1. Down Arrow Navigation ──────────────────────────────────────────────
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(start_idx + 1));

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(start_idx + 2));

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(start_idx + 1));

    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(0), "Up arrow clamps at 0");
}

#[test]
fn test_nav_aicoder_ui_enter_executes_action_and_visual_render() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);

    // ── 1. Enter on Summarize section generates summary ───────────────────────
    let sum_idx = plugin.index_for_section(AiCoderSection::Summarize);
    plugin.set_selected_index(sum_idx);
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("summary"))),
        "Enter on Summarize generates summary"
    );

    // ── 2. Enter on Explain section generates explanation ─────────────────────
    let exp_idx = plugin.index_for_section(AiCoderSection::Explain);
    plugin.set_selected_index(exp_idx);
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(
        cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("explanation"))),
        "Enter on Explain generates explanation"
    );

    // ── 3. Rendered lines verification ────────────────────────────────────────
    let lines = plugin.render_lines(60);
    assert!(lines.iter().any(|l| l.contains("Explain") || l.contains("Summarize")));
}

#[test]
fn test_nav_aicoder_ui_enter_flow_rename_and_arrow_navigation() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = AiCoderPlugin::new(root, &cfg);
    plugin.active_section = AiCoderSection::AddFlow;
    plugin.custom_flow_workflow.add_card("build model", ExecutionKind::Parallel, SessionKind::Old);

    // Start renaming flow via F2 on selected flow or F3
    plugin.start_renaming_flow("initial_flow.json");
    assert!(plugin.is_renaming_flow);

    // Type new flow name
    while !plugin.flow_rename_input.is_empty() {
        plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    }
    for ch in "enterprise_pipeline".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    // Press <Enter> to save
    let save_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_renaming_flow);
    assert!(save_cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(s) if s.contains("enterprise_pipeline"))));
    assert_eq!(plugin.custom_flow_workflow.canvas.flow_name, "enterprise_pipeline");

    // Navigate with Down and Up arrow keys through saved flows
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
}
