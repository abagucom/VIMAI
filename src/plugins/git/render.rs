use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    icons::{DEFAULT_SEPARATOR, MARKER_SELECTED, MARKER_UNSELECTED},
    UiTheme,
};

use super::GitPlugin;

fn styled_prompt_line(label: &str, value: &str, hint: &str, theme: &UiTheme) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            label.to_string(),
            Style::default()
                .fg(theme.fg_accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{}_", value),
            Style::default()
                .fg(theme.fg_focus)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(hint.to_string(), Style::default().fg(theme.fg_muted)),
    ])
}

impl GitPlugin {
    pub(super) fn render_plain_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Branch: {}", self.current_branch));
        lines.push(DEFAULT_SEPARATOR.to_string());

        let actions = [
            "[Stage All]",
            "[Unstage All]",
            "[Commit Changes]",
            "[Checkout Existing Branch]",
            "[Checkout New Branch]",
            "[Git Push]",
        ];
        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == i { MARKER_SELECTED } else { MARKER_UNSELECTED };
            lines.push(format!("{}{}", marker, action));
        }

        if self.commit_mode {
            lines.push(format!("Commit Msg: {}_ (Enter commit, Esc cancel)", self.commit_message));
        }
        if self.checkout_new_mode {
            lines.push(format!("New Branch: {}_ (Enter create, Esc cancel)", self.new_branch_input));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(format!(
                "Checkout Branch: {}_ (Arrows select, Enter checkout, Esc cancel)",
                self.checkout_existing_input
            ));
            if filtered.is_empty() {
                lines.push("  (no matching branches)".to_string());
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let marker = if self.selected_branch_idx == i {
                        MARKER_SELECTED
                    } else {
                        MARKER_UNSELECTED
                    };
                    let cur = if branch == &self.current_branch { " (current)" } else { "" };
                    lines.push(format!("{}{}{}", marker, branch, cur));
                }
            }
        }

        lines.push(DEFAULT_SEPARATOR.to_string());

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(format!("Changes ({} staged, {} unstaged):", staged_count, unstaged_count));

        for (i, entry) in self.entries.iter().enumerate() {
            let marker = if self.selected == i + 6 {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let prefix = if entry.staged { "[STAGED] " } else { "" };
            let file_name = entry.path.file_name().unwrap_or_default().to_string_lossy();
            lines.push(format!("{}{}{}: {}", marker, prefix, entry.status, file_name));
        }

        lines
    }

    pub(super) fn render_styled(&self, _width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let push_fg = Color::Rgb(199, 146, 234);
        let sep_line = Line::from(Span::styled(
            DEFAULT_SEPARATOR.to_string(),
            Style::default().fg(theme.fg_border),
        ));

        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    "Branch: ",
                    Style::default()
                        .fg(theme.fg_accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    self.current_branch.clone(),
                    Style::default()
                        .fg(theme.fg_success)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            sep_line.clone(),
        ];

        let actions = [
            ("[Stage All]", theme.fg_success),
            ("[Unstage All]", theme.fg_warning),
            ("[Commit Changes]", theme.fg_accent),
            ("[Checkout Existing Branch]", theme.fg_info),
            ("[Checkout New Branch]", theme.fg_info),
            ("[Git Push]", push_fg),
        ];
        for (i, (action, action_color)) in actions.iter().enumerate() {
            let is_sel = self.selected == i;
            lines.push(Line::from(vec![
                Span::styled(
                    if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                    theme.apply_row_bg(
                        Style::default()
                            .fg(theme.fg_focus)
                            .add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ),
                Span::styled(
                    (*action).to_string(),
                    theme.apply_row_bg(
                        Style::default()
                            .fg(if is_sel { theme.fg_focus } else { *action_color })
                            .add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ),
            ]));
        }

        if self.commit_mode {
            lines.push(styled_prompt_line(
                "Commit Msg: ",
                &self.commit_message,
                " (Enter commit, Esc cancel)",
                &theme,
            ));
        }
        if self.checkout_new_mode {
            lines.push(styled_prompt_line(
                "New Branch: ",
                &self.new_branch_input,
                " (Enter create, Esc cancel)",
                &theme,
            ));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(styled_prompt_line(
                "Checkout Branch: ",
                &self.checkout_existing_input,
                " (Arrows select, Enter checkout, Esc cancel)",
                &theme,
            ));
            if filtered.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  (no matching branches)".to_string(),
                    Style::default().fg(theme.fg_muted),
                )));
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let is_sel = self.selected_branch_idx == i;
                    let is_cur = branch == &self.current_branch;
                    let mut spans = vec![
                        Span::styled(
                            if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(theme.fg_focus)
                                    .add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ),
                        Span::styled(
                            branch.clone(),
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(if is_sel { theme.fg_focus } else { theme.fg_primary })
                                    .add_modifier(if is_sel || is_cur {
                                        Modifier::BOLD
                                    } else {
                                        Modifier::empty()
                                    }),
                                is_sel,
                            ),
                        ),
                    ];
                    if is_cur {
                        spans.push(Span::styled(
                            " (current)",
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(theme.fg_success)
                                    .add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
        }

        lines.push(sep_line);

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(Line::from(vec![
            Span::styled(
                "Changes (",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} staged", staged_count),
                Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
            ),
            Span::styled(", ", Style::default().fg(theme.fg_muted)),
            Span::styled(
                format!("{} unstaged", unstaged_count),
                Style::default().fg(theme.fg_warning).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "):",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            ),
        ]));

        for (i, entry) in self.entries.iter().enumerate() {
            let is_sel = self.selected == i + 6;
            let file_name = entry.path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let status_color = match entry.status.as_str() {
                "D" => theme.fg_danger,
                "A" | "??" => theme.fg_success,
                _ => theme.fg_warning,
            };
            let mut spans = vec![Span::styled(
                if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                theme.apply_row_bg(
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    is_sel,
                ),
            )];
            if entry.staged {
                spans.push(Span::styled(
                    "[STAGED] ",
                    theme.apply_row_bg(
                        Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ));
            }
            spans.push(Span::styled(
                format!("{}: ", entry.status),
                theme.apply_row_bg(
                    Style::default().fg(status_color).add_modifier(Modifier::BOLD),
                    is_sel,
                ),
            ));
            let mut name_style =
                Style::default().fg(if is_sel { theme.fg_focus } else { theme.fg_primary });
            if entry.status == "D" {
                name_style = name_style.add_modifier(Modifier::CROSSED_OUT);
            }
            if is_sel {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }
            spans.push(Span::styled(file_name, theme.apply_row_bg(name_style, is_sel)));
            lines.push(Line::from(spans));
        }

        lines
    }
}
