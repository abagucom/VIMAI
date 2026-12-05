use ratatui::{
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{BorderType, Borders},
};

use crate::config::AccessibilityConfig;

/// Unified palette and styling tokens across standard and WCAG AAA high-contrast modes.
#[derive(Debug, Clone, Copy)]
pub struct UiTheme {
    pub high_contrast: bool,
    pub screen_reader: bool,
    pub a11y_active: bool,
    pub uses_roles: bool,
    pub bg_elevated: Color,
    pub bg_selection: Color,
    pub bg_status_bar: Color,
    pub bg_status_badge: Color,
    pub bg_live_info: Color,
    pub bg_live_alert: Color,
    pub fg_primary: Color,
    pub fg_muted: Color,
    pub fg_accent: Color,
    pub fg_focus: Color,
    pub fg_focus_pane: Color,
    pub fg_border: Color,
    pub fg_success: Color,
    pub fg_warning: Color,
    pub fg_danger: Color,
    pub fg_info: Color,
    pub fg_sep: Color,
}

impl UiTheme {
    /// Builds theme tokens tailored to the active `AccessibilityConfig`.
    pub fn from_config(a11y: &AccessibilityConfig) -> Self {
        let hc = a11y.high_contrast;
        let sr = a11y.screen_reader_mode;
        let a11y_active = a11y.is_active();
        let uses_roles = a11y.uses_roles();

        if hc {
            Self {
                high_contrast: true,
                screen_reader: sr,
                a11y_active,
                uses_roles,
                bg_elevated: Color::Black,
                bg_selection: Color::Yellow,
                bg_status_bar: Color::Black,
                bg_status_badge: Color::Black,
                bg_live_info: Color::Black,
                bg_live_alert: Color::Black,
                fg_primary: Color::White,
                fg_muted: Color::White,
                fg_accent: Color::LightCyan,
                fg_focus: Color::Yellow,
                fg_focus_pane: Color::Yellow,
                fg_border: Color::White,
                fg_success: Color::LightGreen,
                fg_warning: Color::Yellow,
                fg_danger: Color::LightRed,
                fg_info: Color::LightCyan,
                fg_sep: Color::White,
            }
        } else {
            Self {
                high_contrast: false,
                screen_reader: sr,
                a11y_active,
                uses_roles,
                bg_elevated: Color::Rgb(22, 27, 38),
                bg_selection: Color::Rgb(38, 66, 108),
                bg_status_bar: Color::Rgb(19, 36, 62),
                bg_status_badge: Color::Rgb(34, 92, 168),
                bg_live_info: Color::Rgb(20, 28, 42),
                bg_live_alert: Color::Rgb(46, 20, 26),
                fg_primary: Color::Rgb(236, 241, 248),
                fg_muted: Color::Rgb(148, 160, 180),
                fg_accent: Color::Rgb(102, 217, 239),
                fg_focus: Color::Rgb(255, 213, 90),
                fg_focus_pane: Color::Rgb(98, 216, 148),
                fg_border: Color::Rgb(92, 106, 132),
                fg_success: Color::Rgb(102, 217, 142),
                fg_warning: Color::Rgb(255, 203, 107),
                fg_danger: Color::Rgb(247, 118, 142),
                fg_info: Color::Rgb(130, 170, 255),
                fg_sep: Color::Rgb(118, 152, 198),
            }
        }
    }

    pub fn borders(&self) -> Borders {
        if self.screen_reader {
            Borders::TOP
        } else {
            Borders::ALL
        }
    }

    pub fn panel_border_type(&self, is_focused: bool) -> BorderType {
        if is_focused {
            BorderType::Thick
        } else if self.high_contrast || self.screen_reader {
            BorderType::Plain
        } else {
            BorderType::Rounded
        }
    }

    pub fn modal_border_type(&self) -> BorderType {
        if self.a11y_active || self.high_contrast {
            BorderType::Double
        } else {
            BorderType::Rounded
        }
    }

    pub fn modal_surface_style(&self) -> Style {
        Style::default().bg(self.bg_elevated).fg(self.fg_primary)
    }

    pub fn selected_list_row_style(&self) -> Style {
        if self.high_contrast {
            Style::default()
                .bg(Color::Yellow)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .bg(self.bg_selection)
                .fg(self.fg_focus)
                .add_modifier(Modifier::BOLD)
        }
    }

    pub fn separator_char(&self) -> char {
        if self.screen_reader { '-' } else { '─' }
    }
}

/// Computes the 0-based start offset so `selected` stays visible in a window of `max_visible`.
pub fn compute_scroll_window(selected: usize, total: usize, max_visible: usize) -> usize {
    if max_visible == 0 || total <= max_visible {
        return 0;
    }
    let clamped = selected.min(total - 1);
    let max_scroll = total - max_visible;
    clamped.saturating_sub(max_visible - 1).min(max_scroll)
}

/// Strips ASCII control characters from terminal notification payloads to avoid breaking OSC sequences.
pub fn sanitize_osc_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Returns true if a status message represents an error or warning requiring assertive alert styling.
pub fn is_alert_message(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("failed")
        || lower.contains("error")
        || lower.contains("cannot")
        || lower.contains("invalid")
        || lower.contains("must ")
}

/// Maps standard ratatui `Color` variants into approximate sRGB `(r, g, b)` triples for WCAG contrast checks.
pub fn color_to_rgb(color: Color) -> Option<(u8, u8, u8)> {
    match color {
        Color::Black => Some((0, 0, 0)),
        Color::Red => Some((180, 40, 40)),
        Color::Green => Some((40, 165, 80)),
        Color::Yellow => Some((235, 200, 45)),
        Color::Blue => Some((45, 75, 200)),
        Color::Magenta => Some((180, 65, 180)),
        Color::Cyan => Some((40, 175, 195)),
        Color::Gray => Some((175, 175, 175)),
        Color::DarkGray => Some((90, 90, 90)),
        Color::LightRed => Some((255, 110, 110)),
        Color::LightGreen => Some((115, 240, 145)),
        Color::LightYellow => Some((255, 245, 130)),
        Color::LightBlue => Some((125, 175, 255)),
        Color::LightMagenta => Some((245, 140, 245)),
        Color::LightCyan => Some((125, 240, 255)),
        Color::White => Some((255, 255, 255)),
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Reset | Color::Indexed(_) => None,
    }
}

fn linearize_channel(c: u8) -> f64 {
    let s = (c as f64) / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance for an sRGB color in `[0.0, 1.0]`.
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * linearize_channel(rgb.0)
        + 0.7152 * linearize_channel(rgb.1)
        + 0.0722 * linearize_channel(rgb.2)
}

/// Computes WCAG 2.1 contrast ratio between two sRGB colors (`1.0` to `21.0`).
pub fn wcag_contrast_ratio(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Upgrades low-contrast foreground colors to meet WCAG AAA (>= 7:1) against a black background.
pub fn upgrade_fg_for_high_contrast(fg: Color) -> Color {
    match fg {
        Color::DarkGray | Color::Gray => Color::White,
        Color::Blue => Color::LightCyan,
        Color::Red => Color::LightRed,
        Color::Green => Color::LightGreen,
        Color::Magenta => Color::LightMagenta,
        Color::Cyan => Color::LightCyan,
        Color::Rgb(r, g, b) => {
            if wcag_contrast_ratio((r, g, b), (0, 0, 0)) < 7.0 {
                Color::White
            } else {
                fg
            }
        }
        other => other,
    }
}

pub fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

pub fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width);
    let popup_height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(popup_width)) / 2;
    let y = area.y + (area.height.saturating_sub(popup_height)) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

pub fn cursor_position_in_area(
    area: Rect,
    column: usize,
    row: usize,
    scroll: usize,
) -> Option<Position> {
    if area.width == 0 || area.height == 0 || row < scroll {
        return None;
    }

    let visible_row = row - scroll;
    if visible_row >= area.height as usize {
        return None;
    }

    let max_column = area.width.saturating_sub(1) as usize;
    Some(Position::new(
        area.x.saturating_add(column.min(max_column) as u16),
        area.y.saturating_add(visible_row as u16),
    ))
}

pub fn vt100_color_to_ratatui(color: vt100::Color) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(index) => Some(match index {
            0 => Color::Black,
            1 => Color::Red,
            2 => Color::Green,
            3 => Color::Yellow,
            4 => Color::Blue,
            5 => Color::Magenta,
            6 => Color::Cyan,
            7 => Color::Gray,
            8 => Color::DarkGray,
            9 => Color::LightRed,
            10 => Color::LightGreen,
            11 => Color::LightYellow,
            12 => Color::LightBlue,
            13 => Color::LightMagenta,
            14 => Color::LightCyan,
            15 => Color::White,
            value => Color::Indexed(value),
        }),
        vt100::Color::Rgb(red, green, blue) => Some(Color::Rgb(red, green, blue)),
    }
}

pub fn vt100_cell_style(cell: &vt100::Cell) -> Style {
    let mut style = Style::default();
    let mut foreground = vt100_color_to_ratatui(cell.fgcolor());
    let mut background = vt100_color_to_ratatui(cell.bgcolor());

    if cell.inverse() {
        std::mem::swap(&mut foreground, &mut background);
    }

    if let Some(color) = foreground {
        style = style.fg(color);
    }
    if let Some(color) = background {
        style = style.bg(color);
    }
    if cell.bold() {
        style = style.add_modifier(Modifier::BOLD);
    }
    if cell.italic() {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if cell.underline() {
        style = style.add_modifier(Modifier::UNDERLINED);
    }

    style
}

pub fn render_screen_lines(screen: &vt100::Screen) -> Vec<Line<'static>> {
    let (rows, cols) = screen.size();
    let mut styled_rows = Vec::with_capacity(rows as usize);

    for row in 0..rows {
        let mut spans = Vec::new();
        let mut current_text = String::new();
        let mut current_style = Style::default();
        let mut has_style = false;

        for col in 0..cols {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }

            let contents = if cell.has_contents() {
                cell.contents()
            } else {
                " ".to_string()
            };
            let style = vt100_cell_style(cell);

            if !has_style {
                current_style = style;
                has_style = true;
                current_text.push_str(&contents);
            } else if current_style == style {
                current_text.push_str(&contents);
            } else {
                spans.push(Span::styled(current_text.clone(), current_style));
                current_text.clear();
                current_text.push_str(&contents);
                current_style = style;
            }
        }

        if !current_text.is_empty() {
            spans.push(Span::styled(current_text, current_style));
        }

        styled_rows.push(Line::from(spans));
    }

    styled_rows
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

