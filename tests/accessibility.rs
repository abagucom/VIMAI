use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::SidebarCommand;

#[test]
fn accessibility_config_defaults() {
    let cfg = Config::default();
    assert!(!cfg.accessibility.enabled);
    assert!(!cfg.accessibility.high_contrast);
    assert!(!cfg.accessibility.screen_reader_mode);
    assert!(cfg.accessibility.show_roles);
    assert!(cfg.accessibility.audio_alerts);
    assert!(cfg.accessibility.status_announcements);
}

#[test]
fn accessibility_shortcuts_registered_in_config() {
    let cfg = Config::default();
    assert!(cfg.shortcuts.accessibility_help.iter().any(|s| s.contains("f1")));
    assert!(cfg.shortcuts.toggle_accessibility.iter().any(|s| s.contains("f1")));
    assert!(cfg.shortcuts.toggle_high_contrast.iter().any(|s| s.contains("f2")));
    assert!(cfg.shortcuts.toggle_screen_reader.iter().any(|s| s.contains("f3")));
}

#[test]
fn toggle_accessibility_modes_in_app() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Accessibility Mode toggle
    assert!(!app.config.accessibility.enabled);
    app.toggle_accessibility_mode();
    assert!(app.config.accessibility.enabled);
    assert_eq!(app.status_message.as_deref(), Some("Accessibility Mode Enabled"));
    app.toggle_accessibility_mode();
    assert!(!app.config.accessibility.enabled);
    assert_eq!(app.status_message.as_deref(), Some("Accessibility Mode Disabled"));

    // 2. High Contrast Mode toggle (WCAG AAA >= 7:1)
    assert!(!app.config.accessibility.high_contrast);
    app.toggle_high_contrast();
    assert!(app.config.accessibility.high_contrast);
    assert!(app.status_message.as_ref().unwrap().contains("High-Contrast Mode Enabled"));
    app.toggle_high_contrast();
    assert!(!app.config.accessibility.high_contrast);

    // 3. Screen Reader Mode toggle
    assert!(!app.config.accessibility.screen_reader_mode);
    app.toggle_screen_reader();
    assert!(app.config.accessibility.screen_reader_mode);
    assert!(app.status_message.as_ref().unwrap().contains("Screen-Reader Mode Enabled"));
    app.toggle_screen_reader();
    assert!(!app.config.accessibility.screen_reader_mode);
}

#[test]
fn accessibility_help_popup_lifecycle_and_scrolling() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    assert!(!app.accessibility_help_popup.is_visible);

    // Open via helper
    app.show_accessibility_help();
    assert!(app.accessibility_help_popup.is_visible);
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    // Verify 'j' does not scroll (arrow keys used for navigation)
    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    // Scroll down with Down arrow
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 1);
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 2);

    // Scroll down with PageDown
    app.handle_key_event(KeyCode::PageDown, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 12);

    // Verify 'k' does not scroll
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 12);

    // Scroll up with Up arrow
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 11);
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 10);

    // Scroll to top with Home
    app.handle_key_event(KeyCode::Home, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    // Close with Esc (Zero Keyboard Trap verification)
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);

    // Reopen and close with Enter
    app.show_accessibility_help();
    assert!(app.accessibility_help_popup.is_visible);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);
}

#[test]
fn accessibility_help_content_covers_all_wcag_pour_principles() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    let lines = app.build_accessibility_help_lines();

    let full_text = lines.join("\n");
    // Verify WCAG Principles
    assert!(full_text.contains("PERCEIVABLE (WCAG Principle 1)"), "Missing Principle 1");
    assert!(full_text.contains("OPERABLE (WCAG Principle 2)"), "Missing Principle 2");
    assert!(full_text.contains("UNDERSTANDABLE (WCAG Principle 3)"), "Missing Principle 3");
    assert!(full_text.contains("ROBUST (WCAG Principle 4)"), "Missing Principle 4");

    // Verify key compliance points
    assert!(full_text.contains("High-Contrast Mode (WCAG 1.4.3 / 1.4.6)"));
    assert!(full_text.contains("Non-Color Information (WCAG 1.4.1)"));
    assert!(full_text.contains("Screen-Reader Optimization (WCAG 1.3)"));
    assert!(full_text.contains("100% Keyboard Accessible (WCAG 2.1.1)"));
    assert!(full_text.contains("Zero Keyboard Traps (WCAG 2.1.2)"));
    assert!(full_text.contains("Visible Focus (WCAG 2.4.7)"));
    assert!(full_text.contains("Predictable Navigation (WCAG 3.2)"));
    assert!(full_text.contains("Input Assistance (WCAG 3.3)"));
}

#[test]
fn accessibility_shortcuts_handled_in_global_dispatch() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // F1 opens accessibility help
    app.handle_key_event(KeyCode::F(1), KeyModifiers::empty());
    assert!(app.accessibility_help_popup.is_visible);

    // Esc closes it
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);

    // Alt+F1 toggles accessibility mode
    assert!(!app.config.accessibility.enabled);
    app.handle_key_event(KeyCode::F(1), KeyModifiers::ALT);
    assert!(app.config.accessibility.enabled);
    app.handle_key_event(KeyCode::F(1), KeyModifiers::ALT);
    assert!(!app.config.accessibility.enabled);

    // Alt+F2 toggles high contrast
    assert!(!app.config.accessibility.high_contrast);
    app.handle_key_event(KeyCode::F(2), KeyModifiers::ALT);
    assert!(app.config.accessibility.high_contrast);
    app.handle_key_event(KeyCode::F(2), KeyModifiers::ALT);
    assert!(!app.config.accessibility.high_contrast);

    // Alt+F3 toggles screen reader
    assert!(!app.config.accessibility.screen_reader_mode);
    app.handle_key_event(KeyCode::F(3), KeyModifiers::ALT);
    assert!(app.config.accessibility.screen_reader_mode);
    app.handle_key_event(KeyCode::F(3), KeyModifiers::ALT);
    assert!(!app.config.accessibility.screen_reader_mode);
}

#[test]
fn status_bar_displays_accessibility_and_wcag_badges() {
    let mut cfg = Config::default();
    let standard = VimaiApp::build_status_bar_content(&cfg);
    assert!(!standard.contains("[WCAG AAA]"));
    assert!(!standard.contains("[A11y: ON]"));
    assert!(!standard.contains("[ScreenReader]"));

    // Enable high contrast
    cfg.accessibility.high_contrast = true;
    let hc_content = VimaiApp::build_status_bar_content(&cfg);
    assert!(hc_content.contains("[WCAG AAA]"));

    // Enable screen reader
    cfg.accessibility.screen_reader_mode = true;
    let sr_content = VimaiApp::build_status_bar_content(&cfg);
    assert!(sr_content.contains("[ScreenReader]"));

    // Enable general accessibility
    cfg.accessibility.high_contrast = false;
    cfg.accessibility.enabled = true;
    let a11y_content = VimaiApp::build_status_bar_content(&cfg);
    assert!(a11y_content.contains("[A11y: ON]"));
}

#[test]
fn focused_pane_accessible_labels_and_announcements() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.focused = "0".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Navigation (Icon Bar)");

    app.focused = "sidebarNav".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Navigation (Icon Bar)");

    app.focused = "1".to_string();
    assert!(app.focused_pane_accessible_label().contains("Sidebar"));

    app.focused = "2".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Editor/Terminal Pane 2");

    // Test focus traversal announcements with screen reader mode enabled
    app.config.accessibility.screen_reader_mode = true;
    app.focus_next_pane();
    assert!(app.focused != "2");
}

#[test]
fn command_palette_accessibility_sidebar_commands() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // ShowAccessibilityHelp via sidebar command
    assert!(!app.accessibility_help_popup.is_visible);
    app.apply_sidebar_command(SidebarCommand::ShowAccessibilityHelp);
    assert!(app.accessibility_help_popup.is_visible);

    // ToggleAccessibility
    assert!(!app.config.accessibility.enabled);
    app.apply_sidebar_command(SidebarCommand::ToggleAccessibility);
    assert!(app.config.accessibility.enabled);

    // ToggleHighContrast
    assert!(!app.config.accessibility.high_contrast);
    app.apply_sidebar_command(SidebarCommand::ToggleHighContrast);
    assert!(app.config.accessibility.high_contrast);

    // ToggleScreenReader
    assert!(!app.config.accessibility.screen_reader_mode);
    app.apply_sidebar_command(SidebarCommand::ToggleScreenReader);
    assert!(app.config.accessibility.screen_reader_mode);
}

#[test]
fn screen_reader_mode_renders_focused_pane_tags() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.screen_reader_mode = true;

    let line = app.build_tab_bar_line(2, true);
    let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(rendered.contains("[FOCUSED]"), "Expected [FOCUSED] tag in screen reader mode");
}

#[test]
fn reduced_motion_toggle_shortcut_updates_state_and_renders_badge() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend};

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.config.accessibility.reduces_motion());

    app.handle_key_event(KeyCode::F(4), KeyModifiers::ALT);
    assert!(app.config.accessibility.reduces_motion());
    assert!(app.config.accessibility.is_active());

    let backend = TestBackend::new(160, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();

    let buf = terminal.backend().buffer();
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    assert!(
        screen.contains("[ReducedMotion]"),
        "Expected [ReducedMotion] indicator in status bar, got:\n{}",
        screen
    );

    app.handle_key_event(KeyCode::F(4), KeyModifiers::ALT);
    assert!(!app.config.accessibility.reduces_motion());
}

#[test]
fn skip_to_main_landmark_f6_cycles_landmarks_and_logs_announcements() {
    use crossterm::event::{KeyCode, KeyModifiers};

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;

    let initial_count = app.recent_announcements().len();
    app.handle_key_event(KeyCode::F(6), KeyModifiers::NONE);
    let after_first = app.recent_announcements().len();
    assert!(after_first > initial_count, "Expected F6 to record a landmark announcement");

    app.handle_key_event(KeyCode::F(6), KeyModifiers::NONE);
    let announcements = app.recent_announcements();
    assert!(announcements.len() > after_first, "Expected second F6 press to cycle landmark");
    assert_ne!(
        announcements[announcements.len() - 1],
        announcements[announcements.len() - 2],
        "Consecutive F6 presses should move to different landmarks"
    );
}

#[test]
fn wcag_live_region_renders_status_and_alert_announcements_when_a11y_active() {
    use ratatui::{Terminal, backend::TestBackend};

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;

    app.announce_polite("Workspace synced");
    app.status_message = Some("Workspace synced".to_string());
    assert!(
        app.recent_announcements()
            .iter()
            .any(|m| m.contains("[POLITE]") && m.contains("Workspace synced"))
    );

    let backend = TestBackend::new(140, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let mut screen = String::new();
    for y in 0..terminal.backend().buffer().area.height {
        for x in 0..terminal.backend().buffer().area.width {
            screen.push_str(terminal.backend().buffer()[(x, y)].symbol());
        }
        screen.push('\n');
    }
    assert!(screen.contains("[STATUS]") && screen.contains("Workspace synced"));

    app.announce_error("File name cannot be empty");
    app.status_message = Some("Error: File name cannot be empty".to_string());
    assert!(
        app.recent_announcements()
            .iter()
            .any(|m| m.contains("[ASSERTIVE]") && m.contains("File name cannot be empty"))
    );
    terminal.draw(|f| app.render(f)).unwrap();
    let mut alert_screen = String::new();
    for y in 0..terminal.backend().buffer().area.height {
        for x in 0..terminal.backend().buffer().area.width {
            alert_screen.push_str(terminal.backend().buffer()[(x, y)].symbol());
        }
        alert_screen.push('\n');
    }
    assert!(alert_screen.contains("[ALERT]") && alert_screen.contains("File name cannot be empty"));
}

#[test]
fn screen_reader_high_contrast_flow_canvas_and_roles_render_cleanly() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend};

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;
    app.config.accessibility.high_contrast = true;
    app.config.accessibility.screen_reader_mode = true;
    app.config.accessibility.reduced_motion = true;

    // Creating a new flow populates 3 default tasks and switches to Flow Canvas
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    let prompts: Vec<&str> = app
        .active_flow_canvas()
        .cards
        .iter()
        .map(|c| c.prompt.as_str())
        .collect();
    assert_eq!(
        prompts,
        vec![
            "Print hello",
            "Add unit tests for it only if needed",
            "Run unit tests only if needed",
        ]
    );

    let backend = TestBackend::new(160, 45);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();

    let buf = terminal.backend().buffer();
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }

    assert!(
        screen.contains("[CARD 1/3 SELECTED]"),
        "Expected accessible card selection status in Flow Canvas:\n{}",
        screen
    );
    assert!(
        !screen.contains('·'),
        "High-contrast/screen-reader mode should omit decorative dot-grid clutter"
    );
}

#[test]
fn dockerfile_does_not_download_antigravity_or_copilot_clis() {
    let dockerfile = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Dockerfile"))
        .expect("Dockerfile should exist");
    let lower = dockerfile.to_lowercase();
    assert!(
        !lower.contains("antigravity") && !lower.contains("/usr/local/bin/agy") && !lower.contains("copilot"),
        "Dockerfile must not contain Antigravity CLI (agy) or Copilot CLI download/copy steps"
    );
}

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
    use ratatui::{Terminal, backend::TestBackend};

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
    assert!(
        screen.contains(&expected_name),
        "Scrolled Open File popup must display selected 11th suggestion '{}':\n{}",
        expected_name,
        screen
    );
}

#[test]
fn open_folder_popup_filters_and_scrolls_suggestions() {
    use ratatui::{Terminal, backend::TestBackend};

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
    assert!(
        screen.contains(&last_name),
        "Scrolled Open Folder popup must show End-selected folder '{}':\n{}",
        last_name,
        screen
    );

    // Typing filters folder suggestions and clamps selection
    for ch in "folder_07".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let filtered = app.filtered_folder_suggestions();
    assert_eq!(filtered.len(), 1);
    assert!(filtered[0].ends_with("folder_07"));
}

#[test]
fn shortcuts_help_modal_scrolls_and_traps_focus() {
    use ratatui::{Terminal, backend::TestBackend};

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

    // Pressing '1' or Tab inside Help modal must not leak to background sidebar/panes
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
        assert!(
            rendered.contains(icon),
            "Narrow 20-col navigation bar must still show icon '{}' for '{}', got: {:?}",
            icon,
            id,
            rendered
        );
    }

    let first = VimaiApp::sidebar_nav_hit_index(&ids, "explorer", 20, true, &app.config.accessibility, 0);
    let last = VimaiApp::sidebar_nav_hit_index(&ids, "explorer", 20, true, &app.config.accessibility, 17);
    assert_eq!(first, Some(0));
    assert_eq!(last, Some(ids.len() - 1));
}

#[test]
fn tab_click_detection_accounts_for_expanded_and_screen_reader_badges() {
    use ratatui::layout::Rect;
    use vimai::app::{TabClickAction, PRIMARY_PANE_ID};

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;
    app.config.accessibility.screen_reader_mode = true;
    app.focused = PRIMARY_PANE_ID.to_string();
    app.maximized_pane = Some(PRIMARY_PANE_ID);

    let rect = Rect::new(0, 0, 120, 30);
    let role_prefix_len = " [LANDMARK: Main]".chars().count() as u16;
    // Click inside [2: FLOW] after role tag + leading space + [* 1: EDITOR [EXPANDED] [FOCUSED]]
    let tab1_w = "[* 1: EDITOR [EXPANDED] [FOCUSED]]".chars().count() as u16;
    let flow_tab_col = 1 + role_prefix_len + 1 + tab1_w + 2;
    assert_eq!(
        app.find_tab_click_action(PRIMARY_PANE_ID, rect, flow_tab_col),
        Some(TabClickAction::SelectFlowCanvas)
    );
}

#[test]
fn high_contrast_adapts_low_contrast_sidebar_colors_to_wcag_aaa() {
    use ratatui::style::{Color, Style};
    use ratatui::text::{Line, Span};
    use vimai::config::AccessibilityConfig;
    use vimai::plugins::adapt_lines_for_accessibility;
    use vimai::ui::{color_to_rgb, wcag_contrast_ratio};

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
        assert!(
            wcag_contrast_ratio(rgb, (0, 0, 0)) >= 7.0,
            "Adapted HC span '{}' ({:?}) must satisfy WCAG AAA >= 7:1",
            span.content,
            span.style.fg
        );
    }
}

#[test]
fn search_file_search_and_git_render_styled_lines() {
    use vimai::plugins::file_search::FileSearchPlugin;
    use vimai::plugins::git::GitPlugin;
    use vimai::plugins::search::SearchPlugin;
    use vimai::plugins::SidebarPlugin;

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
    let fs_styled = file_search.render_styled_lines(50);
    assert!(fs_styled[0].spans.len() >= 3);
    file_search.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(file_search.query.is_empty());

    let mut git = GitPlugin::new(dir.path());
    let git_styled = git.render_styled_lines(50);
    assert!(git_styled[0].spans.len() >= 2);
    git.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert_eq!(git.selected, git.selectable_count() - 1);
    git.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert_eq!(git.selected, 0);
}

#[test]
fn tall_flow_card_renders_prompt_policy_and_summary_without_duplication() {
    use ratatui::layout::Rect;
    use vimai::flow_canvas::card::ExecutionKind;
    use vimai::flow_canvas::{AgentFlowCanvas, FlowCard};
    use vimai::flow_canvas::render::render_canvas;

    let mut canvas = AgentFlowCanvas::new_empty();
    let mut card = FlowCard::new(
        "c1",
        "Tall Card",
        "",
        "🧩",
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
    assert_eq!(summary_hits, 1, "Tall card must not duplicate summary across two rows: {:?}", card_rows);
    assert!(card_rows.iter().any(|r| r.contains("Run prompt task")));
}
