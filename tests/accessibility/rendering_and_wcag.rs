use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    backend::TestBackend,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    Terminal,
};
use tempfile::tempdir;
use vimai::app::{TabClickAction, VimaiApp, PRIMARY_PANE_ID};
use vimai::config::{AccessibilityConfig, Config};
use vimai::flow_canvas::card::ExecutionKind;
use vimai::flow_canvas::render::render_canvas;
use vimai::flow_canvas::{AgentFlowCanvas, FlowCard};
use vimai::plugins::{adapt_lines_for_accessibility, file_search::FileSearchPlugin, git::GitPlugin, search::SearchPlugin, SidebarPlugin};
use vimai::ui::{color_to_rgb, wcag_contrast_ratio};

fn buffer_to_string(buf: &ratatui::buffer::Buffer) -> String {
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    screen
}

#[test]
fn open_file_popup_scrolls_selection_past_eighth_item() {
    let dir = tempdir().unwrap();
    for i in 0..15 {
        std::fs::write(dir.path().join(format!("item_{:02}.rs", i)), "").unwrap();
    }
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_file_popup();
    assert!(app.open_file_popup.suggestions.len() >= 15);

    for _ in 0..10 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    assert_eq!(app.open_file_popup.selected_index, 10);
    let expected_name = app.open_file_popup.suggestions[10]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();

    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains(&expected_name));
}

#[test]
fn open_folder_popup_filters_and_scrolls_suggestions() {
    let dir = tempdir().unwrap();
    for i in 0..12 {
        std::fs::create_dir(dir.path().join(format!("folder_{:02}", i))).unwrap();
    }
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    app.handle_key_event(KeyCode::End, KeyModifiers::empty());
    let total = app.filtered_folder_suggestions().len();
    assert!(total >= 12);
    assert_eq!(app.open_folder_popup.selected_index, total - 1);

    let last_name = app.filtered_folder_suggestions()[total - 1]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();

    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains(&last_name));

    for ch in "folder_07".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let filtered = app.filtered_folder_suggestions();
    assert_eq!(filtered.len(), 1);
    assert!(filtered[0].ends_with("folder_07"));
}

#[test]
fn shortcuts_help_modal_scrolls_and_traps_focus() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = "sidebar".to_string();
    let initial_view = app.sidebar_host.get_active_view_id().to_string();

    app.handle_key_event(KeyCode::Char('m'), KeyModifiers::ALT);
    assert!(app.help_visible);

    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    assert!(app.help_visible_height.get() > 0);

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.help_scroll_offset, 1);
    app.handle_key_event(KeyCode::PageDown, KeyModifiers::empty());
    assert!(app.help_scroll_offset > 1);
    app.handle_key_event(KeyCode::Home, KeyModifiers::empty());
    assert_eq!(app.help_scroll_offset, 0);

    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), initial_view);

    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains("Shortcuts Help"));

    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.help_visible);
}

#[test]
fn narrow_sidebar_navigation_shows_all_seven_icons_and_maps_clicks() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    let ids = app.sidebar_host.get_all_plugin_ids();
    assert_eq!(ids.len(), 7);

    let line = VimaiApp::build_sidebar_navigation_spans_with_a11y(
        &ids,
        "explorer",
        20,
        true,
        &app.config.accessibility,
    );
    let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    for id in &ids {
        let icon = VimaiApp::resolve_sidebar_nav_icon(id);
        assert!(rendered.contains(icon));
    }

    assert_eq!(
        VimaiApp::sidebar_nav_hit_index(&ids, "explorer", 20, true, &app.config.accessibility, 0),
        Some(0)
    );
    assert_eq!(
        VimaiApp::sidebar_nav_hit_index(&ids, "explorer", 20, true, &app.config.accessibility, 17),
        Some(ids.len() - 1)
    );
}

#[test]
fn tab_click_detection_accounts_for_expanded_and_screen_reader_badges() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;
    app.config.accessibility.screen_reader_mode = true;
    app.focused = PRIMARY_PANE_ID.to_string();
    app.maximized_pane = Some(PRIMARY_PANE_ID);

    let rect = Rect::new(0, 0, 120, 30);
    let role_prefix_len = " [LANDMARK: Main]".chars().count() as u16;
    let tab1_w = "[* 1: EDITOR [EXPANDED] [FOCUSED]]".chars().count() as u16;
    let flow_tab_col = 1 + role_prefix_len + 1 + tab1_w + 2;
    assert_eq!(
        app.find_tab_click_action(PRIMARY_PANE_ID, rect, flow_tab_col),
        Some(TabClickAction::SelectFlowCanvas)
    );
}

#[test]
fn high_contrast_adapts_low_contrast_sidebar_colors_to_wcag_aaa() {
    let cfg = AccessibilityConfig {
        enabled: true,
        high_contrast: true,
        ..Default::default()
    };
    let input = vec![Line::from(vec![
        Span::styled("muted", Style::default().fg(Color::DarkGray)),
        Span::styled("blue", Style::default().fg(Color::Blue)),
        Span::styled("dimrgb", Style::default().fg(Color::Rgb(60, 70, 85))),
    ])];
    let adapted = adapt_lines_for_accessibility(input, &cfg);
    for span in &adapted[0].spans {
        let rgb = color_to_rgb(span.style.fg.unwrap()).unwrap();
        assert!(wcag_contrast_ratio(rgb, (0, 0, 0)) >= 7.0);
    }
}

#[test]
fn search_file_search_and_git_render_styled_lines() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("alpha.rs"), "fn alpha_fn() {}\n").unwrap();
    std::fs::write(dir.path().join("beta.rs"), "fn beta_fn() {}\n").unwrap();
    let cfg = Config::default();

    let mut search = SearchPlugin::new(dir.path());
    search.query = "alpha_fn".to_string();
    search.execute_search();
    let search_styled = search.render_styled_lines(50);
    assert!(search_styled[0].spans.len() >= 3);
    assert!(search_styled.iter().any(|l| l.spans.len() >= 4));
    search.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert_eq!(search.selected, 2);
    assert_eq!(search.selected_index(), Some(4));

    let mut file_search = FileSearchPlugin::new(dir.path());
    file_search.query = "alpha".to_string();
    file_search.refresh_files();
    assert!(file_search.render_styled_lines(50)[0].spans.len() >= 3);
    file_search.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(file_search.query.is_empty());

    let mut git = GitPlugin::new(dir.path());
    assert!(git.render_styled_lines(50)[0].spans.len() >= 2);
    git.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert_eq!(git.selected, git.selectable_count() - 1);
    git.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert_eq!(git.selected, 0);
}

#[test]
fn tall_flow_card_renders_prompt_policy_and_summary_without_duplication() {
    let mut canvas = AgentFlowCanvas::new_empty();
    let mut card = FlowCard::new(
        "c1",
        "Tall Card",
        "",
        "◈",
        ExecutionKind::Sequential,
        "Policy rule",
        "UniqueSummaryLine",
        2,
        3,
    )
    .with_prompt("Run prompt task");
    card.height = 8;
    card.width = 34;
    canvas.cards.push(card);

    let lines: Vec<String> = render_canvas(&canvas, Rect::new(0, 0, 80, 20))
        .into_iter()
        .map(|l| l.to_string())
        .collect();
    let card_rows = &lines[3..11];
    let summary_hits = card_rows.iter().filter(|r| r.contains("UniqueSummaryLine")).count();
    assert_eq!(summary_hits, 1);
    assert!(card_rows.iter().any(|r| r.contains("Run prompt task")));
}
