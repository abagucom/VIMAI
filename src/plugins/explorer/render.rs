use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    icons::{
        GLYPH_CHECK, GLYPH_CHEVRON_CLOSED, GLYPH_CHEVRON_OPEN, GLYPH_FILE, GLYPH_FOLDER,
        MARKER_SELECTED, MARKER_UNSELECTED,
    },
    UiTheme,
};

use super::types::ExplorerPlugin;

impl ExplorerPlugin {
    pub(super) fn render_plain_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();

        if let Some(ref mode) = self.create_mode {
            lines.push(format!(
                "new {}: {}_ (Enter create, Esc cancel)",
                mode, self.create_name
            ));
        }

        for (i, item) in self.items.iter().enumerate() {
            let marker = if self.selected == i {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };

            if item.depth == 0 {
                let header_label = self.workspace_name.as_deref().unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) {
                    GLYPH_CHEVRON_OPEN
                } else {
                    GLYPH_CHEVRON_CLOSED
                };
                lines.push(format!(
                    "{}{} {}",
                    marker,
                    expand_arrow,
                    header_label.to_uppercase()
                ));
            } else {
                let indent = "  ".repeat(item.depth.saturating_sub(1));
                let is_multi_selected = !item.is_dir && self.selected_files.contains(&item.path);
                let icon = if item.is_dir {
                    if self.expanded.contains(&item.path) {
                        format!("{} {} ", GLYPH_CHEVRON_OPEN, GLYPH_FOLDER)
                    } else {
                        format!("{} {} ", GLYPH_CHEVRON_CLOSED, GLYPH_FOLDER)
                    }
                } else if is_multi_selected {
                    format!("{} {} ", GLYPH_CHECK, GLYPH_FILE)
                } else {
                    format!("  {} ", GLYPH_FILE)
                };
                let git_badge = item
                    .git_status
                    .as_ref()
                    .map(|st| format!(" [{}]", st))
                    .unwrap_or_default();
                lines.push(format!("{}{}{}{}{}", marker, indent, icon, item.name, git_badge));
            }
        }

        lines
    }

    pub(super) fn render_styled(&self, _width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let mut lines = Vec::new();

        if let Some(ref mode) = self.create_mode {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("new {}: ", mode),
                    Style::default()
                        .fg(theme.fg_focus)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}_", self.create_name),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    " (Enter create, Esc cancel)",
                    Style::default().fg(theme.fg_muted),
                ),
            ]));
        }

        for (i, item) in self.items.iter().enumerate() {
            let is_selected = self.selected == i;
            let marker = if is_selected {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let marker_style = theme.apply_row_bg(
                if is_selected {
                    Style::default()
                        .fg(theme.fg_focus)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                },
                is_selected,
            );

            if item.depth == 0 {
                let header_label = self.workspace_name.as_deref().unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) {
                    GLYPH_CHEVRON_OPEN
                } else {
                    GLYPH_CHEVRON_CLOSED
                };
                let hdr_fg = if is_selected {
                    theme.fg_focus
                } else {
                    theme.fg_accent
                };
                lines.push(Line::from(vec![
                    Span::styled(marker, marker_style),
                    Span::styled(
                        format!("{} {}", expand_arrow, header_label.to_uppercase()),
                        theme.apply_row_bg(
                            Style::default().fg(hdr_fg).add_modifier(Modifier::BOLD),
                            is_selected,
                        ),
                    ),
                ]));
                continue;
            }

            let indent = "  ".repeat(item.depth.saturating_sub(1));
            let is_multi_selected = !item.is_dir && self.selected_files.contains(&item.path);
            let (check_span, icon_text) = if item.is_dir {
                let dir_icon = if self.expanded.contains(&item.path) {
                    format!("{} {} ", GLYPH_CHEVRON_OPEN, GLYPH_FOLDER)
                } else {
                    format!("{} {} ", GLYPH_CHEVRON_CLOSED, GLYPH_FOLDER)
                };
                (None, dir_icon)
            } else if is_multi_selected {
                (
                    Some(Span::styled(
                        format!("{} ", GLYPH_CHECK),
                        theme.apply_row_bg(
                            Style::default()
                                .fg(theme.fg_accent)
                                .add_modifier(Modifier::BOLD),
                            is_selected,
                        ),
                    )),
                    format!("{} ", GLYPH_FILE),
                )
            } else {
                (None, format!("  {} ", GLYPH_FILE))
            };

            let (file_style, badge_style) =
                if item.is_deleted || (!item.is_dir && item.git_status.as_deref() == Some("D")) {
                    (
                        Style::default()
                            .add_modifier(Modifier::CROSSED_OUT)
                            .fg(Color::Red),
                        Style::default().fg(Color::Red),
                    )
                } else if let Some(ref st) = item.git_status {
                    match st.as_str() {
                        "*" | "M" | "D" => (
                            Style::default().fg(Color::Red),
                            Style::default().fg(Color::Red),
                        ),
                        "A" | "U" | "?" => (
                            Style::default().fg(Color::Green),
                            Style::default().fg(Color::Green),
                        ),
                        _ => (Style::default(), Style::default()),
                    }
                } else {
                    (
                        if is_selected {
                            Style::default().fg(theme.fg_focus)
                        } else {
                            Style::default()
                        },
                        Style::default(),
                    )
                };

            let mut name_style = theme.apply_row_bg(file_style, is_selected);
            if is_selected || is_multi_selected {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }

            let mut spans = vec![
                Span::styled(marker, marker_style),
                Span::styled(indent, theme.apply_row_bg(Style::default(), is_selected)),
            ];
            if let Some(check) = check_span {
                spans.push(check);
            }
            spans.push(Span::styled(
                icon_text,
                theme.apply_row_bg(Style::default(), is_selected),
            ));
            spans.push(Span::styled(item.name.clone(), name_style));

            if let Some(ref st) = item.git_status {
                spans.push(Span::styled(
                    format!(" [{}]", st),
                    theme.apply_row_bg(badge_style, is_selected),
                ));
            }

            lines.push(Line::from(spans));
        }

        lines
    }
}
