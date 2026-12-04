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
