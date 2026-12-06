use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders},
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

impl Default for UiTheme {
    fn default() -> Self {
        Self::standard()
    }
}

impl UiTheme {
    /// Standard dark-slate WCAG AA palette used when high-contrast mode is off.
    pub const fn standard() -> Self {
        Self {
            high_contrast: false,
            screen_reader: false,
            a11y_active: false,
            uses_roles: false,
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

    /// Builds theme tokens tailored to the active `AccessibilityConfig`.
    pub fn from_config(a11y: &AccessibilityConfig) -> Self {
        let sr = a11y.screen_reader_mode;
        let a11y_active = a11y.is_active();
        let uses_roles = a11y.uses_roles();

        if a11y.high_contrast {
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
            let mut base = Self::standard();
            base.screen_reader = sr;
            base.a11y_active = a11y_active;
            base.uses_roles = uses_roles;
            base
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

    pub fn separator_line(&self, width: usize) -> String {
        self.separator_char().to_string().repeat(width.max(1))
    }

    pub fn row_bg(&self, is_selected: bool) -> Option<Color> {
        if is_selected {
            Some(self.bg_selection)
        } else {
            None
        }
    }

    pub fn apply_row_bg(&self, style: Style, is_selected: bool) -> Style {
        if is_selected {
            style.bg(self.bg_selection)
        } else {
            style
        }
    }

    pub fn list_marker_span(&self, is_selected: bool) -> Span<'static> {
        if is_selected {
            Span::styled(
                "> ",
                Style::default()
                    .fg(self.fg_focus)
                    .bg(self.bg_selection)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("  ")
        }
    }

    /// Creates a consistent panel `Block` with theme borders and focus highlight color.
    pub fn panel_block(
        &self,
        title: Line<'static>,
        is_focused: bool,
        focus_color: Color,
    ) -> Block<'static> {
        let border_fg = if is_focused {
            focus_color
        } else {
            self.fg_border
        };
        Block::default()
            .borders(self.borders())
            .border_type(self.panel_border_type(is_focused))
            .title(title)
            .border_style(Style::default().fg(border_fg))
    }

    pub fn inner_rect(&self, area: Rect) -> Rect {
        Block::default().borders(self.borders()).inner(area)
    }

    /// Returns `(up, down, track, thumb)` scrollbar glyphs appropriate for the active UI mode.
    pub fn scrollbar_glyphs(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        if self.screen_reader {
            ("^", "v", "|", "#")
        } else {
            ("▲", "▼", "│", "█")
        }
    }
}
