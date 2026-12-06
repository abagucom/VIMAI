use ratatui::layout::Rect;
use vimai::config::AccessibilityConfig;
use vimai::ui::{centered_rect, color_to_rgb, compute_scroll_window, contains_point, wcag_contrast_ratio, UiTheme};

#[test]
fn contains_point_test() {
    let area = Rect::new(5, 3, 4, 2);
    assert!(contains_point(area, 5, 3));
    assert!(contains_point(area, 8, 4));
    assert!(!contains_point(area, 9, 4));
    assert!(!contains_point(area, 8, 5));
}

#[test]
fn centered_rect_test() {
    let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
    assert_eq!(rect, Rect::new(40, 15, 20, 10));
}

#[test]
fn theme_colors_satisfy_wcag_aa_and_aaa() {
    let std_theme = UiTheme::from_config(&AccessibilityConfig::default());
    let bg_elev = color_to_rgb(std_theme.bg_elevated).unwrap();
    let bg_bar = color_to_rgb(std_theme.bg_status_bar).unwrap();
    let bg_sel = color_to_rgb(std_theme.bg_selection).unwrap();

    for fg in [
        std_theme.fg_primary,
        std_theme.fg_muted,
        std_theme.fg_accent,
        std_theme.fg_focus,
        std_theme.fg_success,
        std_theme.fg_warning,
        std_theme.fg_danger,
    ] {
        let fg_rgb = color_to_rgb(fg).unwrap();
        assert!(
            wcag_contrast_ratio(fg_rgb, bg_elev) >= 4.5,
            "Standard fg {:?} must meet WCAG AA >= 4.5:1 on bg_elevated",
            fg
        );
    }
    assert!(wcag_contrast_ratio(color_to_rgb(std_theme.fg_primary).unwrap(), bg_bar) >= 4.5);
    assert!(wcag_contrast_ratio(color_to_rgb(std_theme.fg_focus).unwrap(), bg_bar) >= 4.5);
    assert!(wcag_contrast_ratio(color_to_rgb(std_theme.fg_focus).unwrap(), bg_sel) >= 4.5);

    let hc_cfg = AccessibilityConfig {
        high_contrast: true,
        ..Default::default()
    };
    let hc_theme = UiTheme::from_config(&hc_cfg);
    let hc_bg = color_to_rgb(hc_theme.bg_elevated).unwrap();
    for fg in [
        hc_theme.fg_primary,
        hc_theme.fg_muted,
        hc_theme.fg_accent,
        hc_theme.fg_focus,
        hc_theme.fg_success,
        hc_theme.fg_danger,
    ] {
        let fg_rgb = color_to_rgb(fg).unwrap();
        assert!(
            wcag_contrast_ratio(fg_rgb, hc_bg) >= 7.0,
            "High-contrast fg {:?} must meet WCAG AAA >= 7:1 on black",
            fg
        );
    }
}

#[test]
fn compute_scroll_window_keeps_selected_in_view() {
    assert_eq!(compute_scroll_window(0, 20, 8), 0);
    assert_eq!(compute_scroll_window(7, 20, 8), 0);
    assert_eq!(compute_scroll_window(8, 20, 8), 1);
    assert_eq!(compute_scroll_window(19, 20, 8), 12);
    assert_eq!(compute_scroll_window(5, 6, 8), 0);
}

#[test]
fn sidebar_nav_icons_are_modern_monochrome_single_cell_and_distinct() {
    use std::collections::HashSet;
    use unicode_width::UnicodeWidthStr;
    use vimai::VimaiApp;

    let ids = VimaiApp::builtin_plugin_ids();
    let mut seen = HashSet::new();
    for id in ids {
        let icon = VimaiApp::resolve_sidebar_nav_icon(id);
        assert!(!icon.is_empty(), "icon for {id} must be non-empty");
        assert!(
            !icon.contains('\u{fe0f}'),
            "icon for {id} must not use variation selector"
        );
        assert_eq!(
            icon.width(),
            1,
            "icon '{icon}' for {id} must have monospace cell width 1"
        );
        assert!(seen.insert(icon), "duplicate icon '{icon}' for {id}");
    }
}
