use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn aicoder_renders_lines_and_styled_lines() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Execute summarize to populate response
    plugin.execute_by_index(1, &cfg);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("✦ AI Coder")));
    assert!(lines.iter().any(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")));
    assert!(lines.iter().any(|l| l.contains("[2] Summarize")));
    assert!(lines.iter().any(|l| l.contains("[3] Explain")));
    assert!(lines.iter().any(|l| l.contains("[4] Add Missing Unit Tests")));
    assert!(lines.iter().any(|l| l.contains("[5] Ask")));
    assert!(!lines.iter().any(|l| l.contains("Agent")));
    assert!(lines.iter().any(|l| l.contains("Response:")));

    let styled = plugin.render_styled_lines(40);
    assert!(!styled.is_empty());
}

#[test]
fn aicoder_word_wraps_summary_response_to_width() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Execute summarize (index 1)
    plugin.execute_by_index(1, &cfg);

    // Render with width 40
    let lines = plugin.render_lines(40);
    for line in &lines {
        use unicode_width::UnicodeWidthStr;
        assert!(
            line.width() <= 40,
            "Line exceeds width 40 (width={}): '{}'",
            line.width(),
            line
        );
    }

    // Verify wrapped summary content is present
    assert!(lines.iter().any(|l| l.contains("Overview:")));
    assert!(lines.iter().any(|l| l.contains("Architecture & Key Components:")));
    assert!(lines.iter().any(|l| l.contains("Execution Flow:")));

    let styled = plugin.render_styled_lines(40);
    assert!(!styled.is_empty());
}

#[test]
fn aicoder_wrap_text_line_helper_preserves_indentation() {
    use vimai::plugins::aicoder::wrap_text_line;
    use unicode_width::UnicodeWidthStr;

    // Normal paragraph
    let para = "This module encapsulates the core logic and coordinates subsystem interactions.";
    let wrapped_para = wrap_text_line(para, 40);
    assert!(wrapped_para.len() >= 2);
    for w in &wrapped_para {
        assert!(w.width() <= 40);
    }

    // Bullet point with hanging indent
    let bullet = "• Modular separation of data representation and state management across components.";
    let wrapped_bullet = wrap_text_line(bullet, 40);
    assert!(wrapped_bullet.len() >= 2);
    assert!(wrapped_bullet[0].starts_with("• "));
    assert!(wrapped_bullet[1].starts_with("  "));
    for w in &wrapped_bullet {
        assert!(w.width() <= 40);
    }

    // Numbered item with hanging indent
    let num = "1. Initializes internal state and environment configuration across the system.";
    let wrapped_num = wrap_text_line(num, 40);
    assert!(wrapped_num.len() >= 2);
    assert!(wrapped_num[0].starts_with("1. "));
    assert!(wrapped_num[1].starts_with("   "));
    for w in &wrapped_num {
        assert!(w.width() <= 40);
    }
}

#[test]
fn aicoder_scrolls_down_through_response() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Populate response
    plugin.execute_by_index(1, &cfg);
    assert_eq!(plugin.selected, 1);

    // Scroll down past menu items into response lines
    for _ in 0..10 {
        plugin.scroll_by(1);
    }
    assert!(plugin.selected > 0);

    // Scroll back up
    plugin.scroll_by(-5);
    assert!(plugin.selected <= 10);
}
