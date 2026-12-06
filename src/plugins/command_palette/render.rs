use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    icons::{MARKER_SELECTED, MARKER_UNSELECTED},
    wrap_prefixed_words, UiTheme,
};

use super::CommandPalettePlugin;

impl CommandPalettePlugin {
    pub(super) fn render_plain_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 80 };
        let mut lines = Vec::new();
        let mut row_map = Vec::new();

        if let Some(ref input) = self.save_workspace_input {
            let full = format!("Workspace name: {}_ (Enter save, Esc cancel)", input);
            if full.len() <= max_w {
                lines.push(full);
                row_map.push(0);
            } else {
                lines.push(format!("Workspace name: {}_", input));
                lines.push("  (Enter save, Esc cancel)".to_string());
                row_map.push(0);
                row_map.push(0);
            }
            if let Ok(mut lock) = self.row_to_item.lock() {
                *lock = row_map;
            }
            return lines;
        }

        for (i, item) in self.items.iter().enumerate() {
            let marker = if i == self.selected {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let prefix = format!("{}{}. ", marker, i + 1);
            let cont_indent = " ".repeat(prefix.len());
            for line in wrap_prefixed_words(&prefix, &cont_indent, item.label, max_w) {
                lines.push(line);
                row_map.push(i);
            }
        }

        if let Ok(mut lock) = self.row_to_item.lock() {
            *lock = row_map;
        }

        lines
    }

    pub(super) fn render_styled(&self, width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let lines = self.render_plain_lines(width);

        if self.save_workspace_input.is_some() {
            return lines
                .into_iter()
                .map(|l| {
                    Line::from(Span::styled(
                        l,
                        Style::default()
                            .fg(theme.fg_accent)
                            .add_modifier(Modifier::BOLD),
                    ))
                })
                .collect();
        }

        let selected_item = self.selected;
        let map = self.row_to_item.lock().ok();
        let mut styled = Vec::new();

        for (row_idx, line) in lines.into_iter().enumerate() {
            let is_sel = map
                .as_ref()
                .and_then(|m| m.get(row_idx).copied())
                .map(|item_idx| item_idx == selected_item)
                .unwrap_or_else(|| line.starts_with(MARKER_SELECTED));

            let label_style = theme.apply_row_bg(
                Style::default()
                    .fg(if is_sel { theme.fg_focus } else { theme.fg_primary })
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                is_sel,
            );
            let prefix_style = theme.apply_row_bg(
                Style::default()
                    .fg(if is_sel { theme.fg_focus } else { theme.fg_muted })
                    .add_modifier(Modifier::BOLD),
                is_sel,
            );

            let mut spans = Vec::new();
            if let Some(dot_pos) = line.find(". ") {
                let (marker_num, rest) = line.split_at(dot_pos + 2);
                spans.push(Span::styled(marker_num.to_string(), prefix_style));
                if let Some(paren_pos) = rest.rfind(" (") {
                    let (title, tag) = rest.split_at(paren_pos);
                    spans.push(Span::styled(title.to_string(), label_style));
                    spans.push(Span::styled(
                        tag.to_string(),
                        theme.apply_row_bg(
                            Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                            is_sel,
                        ),
                    ));
                } else {
                    spans.push(Span::styled(rest.to_string(), label_style));
                }
            } else {
                spans.push(Span::styled(line, label_style));
            }
            styled.push(Line::from(spans));
        }
        styled
    }
}
