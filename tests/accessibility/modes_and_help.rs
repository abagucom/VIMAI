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

    assert!(!app.config.accessibility.enabled);
    app.toggle_accessibility_mode();
    assert!(app.config.accessibility.enabled);
    assert_eq!(app.status_message.as_deref(), Some("Accessibility Mode Enabled"));
    app.toggle_accessibility_mode();
    assert!(!app.config.accessibility.enabled);
    assert_eq!(app.status_message.as_deref(), Some("Accessibility Mode Disabled"));

    assert!(!app.config.accessibility.high_contrast);
    app.toggle_high_contrast();
    assert!(app.config.accessibility.high_contrast);
    assert!(app.status_message.as_ref().unwrap().contains("High-Contrast Mode Enabled"));
    app.toggle_high_contrast();
    assert!(!app.config.accessibility.high_contrast);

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
    app.show_accessibility_help();
    assert!(app.accessibility_help_popup.is_visible);
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    app.handle_key_event(KeyCode::Char('j'), KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 1);
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 2);

    app.handle_key_event(KeyCode::PageDown, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 12);

    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 12);

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 11);
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 10);

    app.handle_key_event(KeyCode::Home, KeyModifiers::empty());
    assert_eq!(app.accessibility_help_popup.scroll_offset, 0);

    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);

    app.show_accessibility_help();
    assert!(app.accessibility_help_popup.is_visible);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);
}

#[test]
fn accessibility_help_content_covers_all_wcag_pour_principles() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    let full_text = app.build_accessibility_help_lines().join("\n");

    assert!(full_text.contains("PERCEIVABLE (WCAG Principle 1)"));
    assert!(full_text.contains("OPERABLE (WCAG Principle 2)"));
    assert!(full_text.contains("UNDERSTANDABLE (WCAG Principle 3)"));
    assert!(full_text.contains("ROBUST (WCAG Principle 4)"));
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

    app.handle_key_event(KeyCode::F(1), KeyModifiers::empty());
    assert!(app.accessibility_help_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.accessibility_help_popup.is_visible);

    app.handle_key_event(KeyCode::F(1), KeyModifiers::ALT);
    assert!(app.config.accessibility.enabled);
    app.handle_key_event(KeyCode::F(1), KeyModifiers::ALT);
    assert!(!app.config.accessibility.enabled);

    app.handle_key_event(KeyCode::F(2), KeyModifiers::ALT);
    assert!(app.config.accessibility.high_contrast);
    app.handle_key_event(KeyCode::F(2), KeyModifiers::ALT);
    assert!(!app.config.accessibility.high_contrast);

    app.handle_key_event(KeyCode::F(3), KeyModifiers::ALT);
    assert!(app.config.accessibility.screen_reader_mode);
    app.handle_key_event(KeyCode::F(3), KeyModifiers::ALT);
    assert!(!app.config.accessibility.screen_reader_mode);
}

#[test]
fn command_palette_accessibility_sidebar_commands() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    assert!(!app.accessibility_help_popup.is_visible);
    app.apply_sidebar_command(SidebarCommand::ShowAccessibilityHelp);
    assert!(app.accessibility_help_popup.is_visible);

    assert!(!app.config.accessibility.enabled);
    app.apply_sidebar_command(SidebarCommand::ToggleAccessibility);
    assert!(app.config.accessibility.enabled);

    assert!(!app.config.accessibility.high_contrast);
    app.apply_sidebar_command(SidebarCommand::ToggleHighContrast);
    assert!(app.config.accessibility.high_contrast);

    assert!(!app.config.accessibility.screen_reader_mode);
    app.apply_sidebar_command(SidebarCommand::ToggleScreenReader);
    assert!(app.config.accessibility.screen_reader_mode);
}
