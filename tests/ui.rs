/// Integration tests for src/ui.rs
/// Covers: contains_point, centered_rect, cursor_position_in_area,
///         vt100_color_to_ratatui, vt100_cell_style, render_screen_lines.
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use vimai::ui::{
    centered_rect, contains_point, cursor_position_in_area, render_screen_lines, vt100_cell_style,
    vt100_color_to_ratatui,
};

#[path = "ui/theme_and_scroll.rs"]
mod theme_and_scroll;

// ──── contains_point ─────────────────────────────────────────────────────────

#[test]
fn contains_point_inside_area() {
    let area = Rect::new(5, 3, 4, 2);
    assert!(contains_point(area, 5, 3));
    assert!(contains_point(area, 8, 4));
}

#[test]
fn contains_point_outside_area() {
    let area = Rect::new(5, 3, 4, 2);
    assert!(!contains_point(area, 9, 4));
    assert!(!contains_point(area, 8, 5));
    assert!(!contains_point(area, 4, 3));
}

#[test]
fn contains_point_boundary() {
    let area = Rect::new(10, 10, 5, 5);
    // Top-left corner (inclusive)
    assert!(contains_point(area, 10, 10));
    // Bottom-right edge (exclusive)
    assert!(!contains_point(area, 15, 15));
    // One inside the boundary
    assert!(contains_point(area, 14, 14));
}

// ──── centered_rect ──────────────────────────────────────────────────────────

#[test]
fn centered_rect_basic() {
    let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
    assert_eq!(rect, Rect::new(40, 15, 20, 10));
}

#[test]
fn centered_rect_full_width() {
    let area = Rect::new(0, 0, 50, 20);
    let rect = centered_rect(50, 20, area);
    assert_eq!(rect, Rect::new(0, 0, 50, 20));
}

#[test]
fn centered_rect_smaller_than_area() {
    let area = Rect::new(0, 0, 80, 24);
    let rect = centered_rect(40, 12, area);
    assert_eq!(rect.width, 40);
    assert_eq!(rect.height, 12);
    assert_eq!(rect.x, 20);
    assert_eq!(rect.y, 6);
}

// ──── cursor_position_in_area ─────────────────────────────────────────────────

#[test]
fn cursor_position_in_area_basic() {
    let area = Rect::new(2, 3, 80, 24);
    let pos = cursor_position_in_area(area, 5, 0, 0);
    assert!(pos.is_some());
    let p = pos.unwrap();
    // x offset = area.x + col = 2 + 5 = 7
    assert_eq!(p.x, 7);
    // y offset = area.y + visible_row = 3 + 0 = 3
    assert_eq!(p.y, 3);
}

#[test]
fn cursor_position_in_area_with_scroll() {
    let area = Rect::new(0, 0, 80, 24);
    // row=5, scroll=3 → visible_row=2
    let pos = cursor_position_in_area(area, 0, 5, 3);
    assert!(pos.is_some());
    assert_eq!(pos.unwrap().y, 2);
}

#[test]
fn cursor_position_in_area_row_above_scroll_returns_none() {
    let area = Rect::new(0, 0, 80, 24);
    // row=2 < scroll=5 → None
    let pos = cursor_position_in_area(area, 0, 2, 5);
    assert!(pos.is_none());
}

#[test]
fn cursor_position_in_area_row_below_visible_height_returns_none() {
    let area = Rect::new(0, 0, 80, 10);
    // visible_row = 10 – scroll=0 = 10, but area.height = 10 → out of bounds
    let pos = cursor_position_in_area(area, 0, 10, 0);
    assert!(pos.is_none());
}

#[test]
fn cursor_position_in_area_zero_width_returns_none() {
    let area = Rect::new(0, 0, 0, 24);
    let pos = cursor_position_in_area(area, 0, 0, 0);
    assert!(pos.is_none());
}

#[test]
fn cursor_position_in_area_zero_height_returns_none() {
    let area = Rect::new(0, 0, 80, 0);
    let pos = cursor_position_in_area(area, 0, 0, 0);
    assert!(pos.is_none());
}

#[test]
fn cursor_position_in_area_column_clamped_to_width() {
    let area = Rect::new(0, 0, 10, 24);
    // col=100 should be clamped to max = 9
    let pos = cursor_position_in_area(area, 100, 0, 0);
    assert!(pos.is_some());
    assert_eq!(pos.unwrap().x, 9); // 0 + 9
}

// ──── vt100_color_to_ratatui ──────────────────────────────────────────────────

#[test]
fn vt100_color_to_ratatui_default_is_none() {
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Default), None);
}

#[test]
fn vt100_color_to_ratatui_rgb() {
    let result = vt100_color_to_ratatui(vt100::Color::Rgb(255, 128, 0));
    assert_eq!(result, Some(Color::Rgb(255, 128, 0)));
}

#[test]
fn vt100_color_to_ratatui_named_indices() {
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(0)), Some(Color::Black));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(1)), Some(Color::Red));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(2)), Some(Color::Green));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(3)), Some(Color::Yellow));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(4)), Some(Color::Blue));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(5)), Some(Color::Magenta));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(6)), Some(Color::Cyan));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(7)), Some(Color::Gray));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(8)), Some(Color::DarkGray));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(9)), Some(Color::LightRed));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(10)), Some(Color::LightGreen));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(11)), Some(Color::LightYellow));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(12)), Some(Color::LightBlue));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(13)), Some(Color::LightMagenta));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(14)), Some(Color::LightCyan));
    assert_eq!(vt100_color_to_ratatui(vt100::Color::Idx(15)), Some(Color::White));
}

#[test]
fn vt100_color_to_ratatui_high_index_becomes_indexed() {
    assert_eq!(
        vt100_color_to_ratatui(vt100::Color::Idx(200)),
        Some(Color::Indexed(200))
    );
}

// ──── vt100_cell_style ────────────────────────────────────────────────────────

/// Build a vt100::Parser with a given ANSI sequence, then return it.
fn parse_cell(ansi: &[u8]) -> vt100::Parser {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(ansi);
    parser
}

#[test]
fn vt100_cell_style_default_cell_has_default_style() {
    let parser = parse_cell(b" ");
    let screen = parser.screen();
    let cell = screen.cell(0, 0).unwrap();
    let style = vt100_cell_style(cell);
    // No colors set, no modifiers
    assert_eq!(style, ratatui::style::Style::default());
}

#[test]
fn vt100_cell_style_bold_sets_bold_modifier() {
    // ESC[1m = bold, 'A', then reset
    let parser = parse_cell(b"\x1b[1mA\x1b[m");
    let screen = parser.screen();
    let cell = screen.cell(0, 0).unwrap();
    let style = vt100_cell_style(cell);
    assert!(style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn vt100_cell_style_foreground_color() {
    // ESC[31m = red foreground
    let parser = parse_cell(b"\x1b[31mA");
    let screen = parser.screen();
    let cell = screen.cell(0, 0).unwrap();
    let style = vt100_cell_style(cell);
    assert_eq!(style.fg, Some(Color::Red));
}

#[test]
fn vt100_cell_style_background_color() {
    // ESC[42m = green background
    let parser = parse_cell(b"\x1b[42mA");
    let screen = parser.screen();
    let cell = screen.cell(0, 0).unwrap();
    let style = vt100_cell_style(cell);
    assert_eq!(style.bg, Some(Color::Green));
}

#[test]
fn vt100_cell_style_underline_sets_underlined_modifier() {
    // ESC[4m = underline
    let parser = parse_cell(b"\x1b[4mA");
    let screen = parser.screen();
    let cell = screen.cell(0, 0).unwrap();
    let style = vt100_cell_style(cell);
    assert!(style.add_modifier.contains(Modifier::UNDERLINED));
}

// ──── render_screen_lines ─────────────────────────────────────────────────────

#[test]
fn render_screen_lines_returns_one_line_per_row() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(b"hello");
    let lines = render_screen_lines(parser.screen());
    assert_eq!(lines.len(), 24, "should return one Line per screen row");
}

#[test]
fn render_screen_lines_first_line_non_empty_after_text() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(b"hello");
    let lines = render_screen_lines(parser.screen());
    let first_line = &lines[0];
    let combined: String = first_line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(combined.contains("hello"), "first line should contain 'hello'");
}

#[test]
fn render_screen_lines_empty_screen_all_whitespace() {
    let parser = vt100::Parser::new(5, 10, 0);
    let lines = render_screen_lines(parser.screen());
    assert_eq!(lines.len(), 5);
    for line in &lines {
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            text.chars().all(|c| c == ' ' || c == '\0'),
            "empty screen cells should be spaces/null"
        );
    }
}

#[test]
fn render_screen_lines_styled_text_produces_spans() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    // Bold red 'X'
    parser.process(b"\x1b[1;31mX\x1b[m");
    let lines = render_screen_lines(parser.screen());
    let first = &lines[0];
    let styled_x = first.spans.iter().find(|s| s.content.contains('X'));
    assert!(styled_x.is_some(), "styled 'X' span should be present");
    assert_eq!(styled_x.unwrap().style.fg, Some(Color::Red));
}
