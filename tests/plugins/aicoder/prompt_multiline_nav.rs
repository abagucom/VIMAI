use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn test_ask_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Navigate to Ask (0 -> 1 -> 2 -> 3 -> 4)
    for _ in 0..4 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.active_section, AiCoderSection::Ask);
    assert!(!plugin.is_editing_ask);

    // 2. Press Enter to enter prompt editing mode
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 4);

    // 3. Type a long multi-line prompt
    let line1 = "How can we optimize database pool latency in high concurrency?";
    let line2 = "Also verify graceful handling of connection timeouts and resets.";
    let line3 = "Provide Rust code examples and benchmarks.";

    for ch in line1.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::SHIFT, &cfg); // Shift+Enter newline
    for ch in line2.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::SHIFT, &cfg); // Shift+Enter newline
    for ch in line3.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 4);
    let total_len = plugin.ask_input.chars().count();
    assert_eq!(plugin.ask_cursor, total_len);

    // 4. Press Up arrow repeatedly to navigate up through the long prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_ask, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 4, "Selected item must NOT jump away from Ask");
        assert_eq!(plugin.active_section, AiCoderSection::Ask);
    }
    assert_eq!(plugin.ask_cursor, 0, "Repeated Up must bring cursor to beginning of prompt");

    // 5. Insert text at the start of the prompt
    for ch in "URGENT: ".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert!(plugin.ask_input.starts_with("URGENT: How can we optimize"));

    // 6. Navigate Down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_ask, "Must remain in prompt editing mode on Down arrow");
        assert_eq!(plugin.selected, 4);
        assert_eq!(plugin.active_section, AiCoderSection::Ask);
    }
    assert_eq!(plugin.ask_cursor, plugin.ask_input.chars().count(), "Repeated Down must bring cursor to end of prompt");

    // 7. Test Home, End, Left, Right
    plugin.handle_key(KeyCode::Home, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);
    assert_eq!(plugin.selected, 4);

    plugin.handle_key(KeyCode::Right, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::Left, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    plugin.handle_key(KeyCode::End, KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_ask);

    // 8. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_ask, "Esc must exit editing mode");
    assert_eq!(plugin.selected, 4, "Must remain on Ask");

    // 9. Now in navigation mode, Up arrow navigates between main sections!
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::UnitTests);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::Explain);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
}

#[test]
fn test_add_flow_long_prompt_arrow_navigation_does_not_jump_to_summary() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Initial state is Add Flow (selected: 0)
    assert_eq!(plugin.selected, 0);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    assert!(!plugin.is_editing_custom_flow);

    // Add a card first
    plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);

    // 2. Press 'e' to enter prompt editing mode
    plugin.handle_key(KeyCode::Char('e'), KeyModifiers::empty(), &cfg);
    assert!(plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

    // 3. Type a long multi-line prompt
    let part1 = "Build an automated audit logging subsystem with encryption.";
    let part2 = "Ensure all file writes are flushed synchronously to disk.";

    for ch in part1.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    plugin.handle_key(KeyCode::Enter, KeyModifiers::ALT, &cfg); // Alt+Enter newline
    for ch in part2.chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }

    assert!(plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

    // 4. Press Up: navigates up through prompt without exiting or jumping to summary
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow, "Must remain in prompt editing mode on Up arrow");
        assert_eq!(plugin.selected, 0, "Selected item must NOT jump away from Add Flow");
        assert_eq!(plugin.active_section, AiCoderSection::AddFlow);
    }
    assert_eq!(plugin.custom_flow_cursor, 0);

    // 5. Press Down: moves down through prompt
    for _ in 0..10 {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert!(plugin.is_editing_custom_flow);
        assert_eq!(plugin.selected, 0);
    }
    assert_eq!(plugin.custom_flow_cursor, plugin.custom_flow_workflow.prompt_input.chars().count());

    // 6. Press Esc to exit prompt editing mode
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.is_editing_custom_flow);
    assert_eq!(plugin.selected, 0);

    // 7. Navigation mode active: Down arrow moves down to [+ Flow], then saved flow, then to Summarize
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);
}
