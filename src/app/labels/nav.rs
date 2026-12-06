use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::config::AccessibilityConfig;
use crate::ui::{icons::resolve_plugin_icon, lines_to_plain, UiTheme};

use super::super::types::VimaiApp;

impl VimaiApp {
    pub fn resolve_sidebar_nav_icon(id: &str) -> &'static str {
        resolve_plugin_icon(id)
    }

    fn build_sidebar_nav_layout(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &AccessibilityConfig,
    ) -> (Line<'static>, Vec<(usize, usize)>) {
        let theme = UiTheme::from_config(a11y);
        let inner_width = width.saturating_sub(2) as usize;
        let num = plugins.len().max(1);
        let non_color_focus =
            is_focused && (a11y.enabled || theme.high_contrast || a11y.screen_reader_mode);
        let compact = inner_width < num * 4;

        let mut spans = Vec::new();
        let mut bounds = Vec::with_capacity(plugins.len());
        let mut col = 0usize;
        let bracket_style = Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD);
        let active_icon_style = if theme.high_contrast {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_focus).bg(theme.bg_selection).add_modifier(Modifier::BOLD)
        };

        if compact {
            let active_overhead = if non_color_focus { 3 } else { 2 };
            let icons_width: usize = plugins
                .iter()
                .map(|p| Self::resolve_sidebar_nav_icon(p).width().max(1))
                .sum();
            let can_pad = inner_width >= icons_width + active_overhead + num.saturating_sub(1);

            for (idx, plugin) in plugins.iter().enumerate() {
                let icon = Self::resolve_sidebar_nav_icon(plugin);
                let icon_w = icon.width().max(1);
                let start = col;
                if plugin == active {
                    let left = if non_color_focus { "[*" } else { "[" };
                    spans.push(Span::styled(left, bracket_style));
                    spans.push(Span::styled(icon.to_string(), active_icon_style));
                    spans.push(Span::styled("]", bracket_style));
                    col += left.len() + icon_w + 1;
                } else {
                    spans.push(Span::styled(icon.to_string(), Style::default().fg(theme.fg_muted)));
                    col += icon_w;
                }
                if can_pad && idx + 1 < plugins.len() {
                    spans.push(Span::raw(" "));
                    col += 1;
                }
                bounds.push((start, col.max(start + 1)));
            }
            return (Line::from(spans), bounds);
        }

        let slot_width = (inner_width / num).max(4);
        for plugin in plugins {
            let icon = Self::resolve_sidebar_nav_icon(plugin);
            let icon_w = icon.width().max(1);
            let start = col;
            let used = if plugin == active {
                let left = if non_color_focus && slot_width >= icon_w + 3 { "[*" } else { "[" };
                spans.push(Span::styled(left, bracket_style));
                spans.push(Span::styled(icon.to_string(), active_icon_style));
                spans.push(Span::styled("]", bracket_style));
                left.len() + icon_w + 1
            } else {
                spans.push(Span::raw(" "));
                spans.push(Span::styled(icon.to_string(), Style::default().fg(theme.fg_muted)));
                spans.push(Span::raw(" "));
                icon_w + 2
            };
            let pad = slot_width.saturating_sub(used);
            if pad > 0 {
                spans.push(Span::raw(" ".repeat(pad)));
            }
            col += used + pad;
            bounds.push((start, col.max(start + 1)));
        }
        (Line::from(spans), bounds)
    }

    pub fn build_sidebar_navigation_spans_with_a11y(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &AccessibilityConfig,
    ) -> Line<'static> {
        Self::build_sidebar_nav_layout(plugins, active, width, is_focused, a11y).0
    }

    pub fn sidebar_nav_hit_index(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &AccessibilityConfig,
        col_offset: usize,
    ) -> Option<usize> {
        if plugins.is_empty() {
            return None;
        }
        let (_, bounds) = Self::build_sidebar_nav_layout(plugins, active, width, is_focused, a11y);
        bounds
            .iter()
            .position(|&(start, end)| col_offset >= start && col_offset < end)
            .or_else(|| Some(plugins.len() - 1))
    }

    pub fn build_sidebar_navigation_spans(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Line<'static> {
        Self::build_sidebar_navigation_spans_with_a11y(
            plugins,
            active,
            width,
            false,
            &AccessibilityConfig::default(),
        )
    }

    pub fn build_sidebar_navigation_lines(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Vec<String> {
        let line = Self::build_sidebar_navigation_spans(plugins, active, width);
        lines_to_plain(&[line])
    }
}
