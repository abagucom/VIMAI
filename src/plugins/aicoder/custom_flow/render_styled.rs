use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::flow_canvas::card::CardKind;
use crate::ui::UiTheme;

use super::super::wrap_text_line;
use super::AddFlowWorkflow;

impl AddFlowWorkflow {
    pub fn render_styled_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        let flow_label = match self.current_flow_filename {
            Some(ref fname) => format!("[{}]", fname),
            None => "[Blank Canvas]".to_string(),
        };

        lines.push(Line::from(vec![
            Span::styled("Flow", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" "),
            Span::styled(flow_label, Style::default().fg(Color::LightYellow)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(theme.fg_border))));

        if self.is_expanded {
            lines.push(Line::from(vec![Span::styled(
                "  [+ Flow]",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            )]));
            lines.push(Line::from(vec![
                Span::styled(
                    "Saved Flows (flows/):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled("[<N> New, ↑/↓ Switch]", Style::default().fg(theme.fg_muted)),
            ]));
            if self.saved_flows.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  (No saved flows yet)",
                    Style::default().fg(theme.fg_muted),
                )));
            } else {
                for flow in &self.saved_flows {
                    let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                    let (marker, marker_color, title_color) = if is_cur {
                        ("  ● ", Color::LightYellow, Color::White)
                    } else {
                        ("  ○ ", theme.fg_muted, Color::Gray)
                    };
                    let card_desc = if flow.card_count == 1 {
                        "1 card".to_string()
                    } else {
                        format!("{} cards", flow.card_count)
                    };

                    let mut spans = vec![
                        Span::styled(
                            marker,
                            Style::default().fg(marker_color).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            flow.filename.clone(),
                            Style::default().fg(title_color).add_modifier(if is_cur {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                        ),
                        Span::styled(
                            format!(" ({})", card_desc),
                            Style::default().fg(theme.fg_muted),
                        ),
                    ];
                    if is_cur {
                        spans.push(Span::styled(
                            " [Active]",
                            Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD),
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
            lines.push(Line::from(Span::styled(sep, Style::default().fg(theme.fg_border))));
        }

        lines.extend(self.render_styled_card_details(max_w, is_editing, cursor_pos));
        lines
    }

    pub fn render_styled_card_details(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        if self.canvas.cards.is_empty() {
            lines.push(Line::from(Span::styled(
                "Blank Canvas • 0 Cards",
                Style::default().fg(Color::Yellow),
            )));
            lines.push(Line::from(vec![Span::styled(
                "  [+ Flow]",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            )]));
            return lines;
        }

        if self.canvas.is_renaming() {
            lines.push(Line::from(Span::styled(
                "Rename Card:",
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    format!("[{}_]", self.canvas.rename_input),
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                "Press <Enter> to save, <Esc> to cancel",
                Style::default().fg(theme.fg_muted),
            )));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(theme.fg_border))));
        }
        if let Some(card) = self.canvas.selected_card() {
            let kind_suffix = match card.card_kind {
                CardKind::Task => String::new(),
                kind => format!(" {}", kind.label()),
            };
            lines.push(Line::from(Span::styled(
                format!("Card{} ({}):", kind_suffix, card.payload_kind.label()),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )));
            if card.is_loop_container() {
                let inner_names: Vec<String> = card.inner_cards.iter().map(|c| c.title.clone()).collect();
                let mode = if card.inner_edges.is_empty() { "parallel" } else { "linked" };
                let contains_line = format!("Contains ({} {}): {}", card.inner_cards.len(), mode, inner_names.join(", "));
                for l in wrap_text_line(&contains_line, max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::Cyan))));
                }
            } else if let Some(parent_id) = self.canvas.parent_loop_id_of(&card.id) {
                let parent_title = self
                    .canvas
                    .get_card(&parent_id)
                    .map(|c| c.title.as_str())
                    .unwrap_or(parent_id.as_str());
                for l in wrap_text_line(&format!("Inside Loop: [{}]", parent_title), max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::Cyan))));
                }
            }
            if self.prompt_input.is_empty() && !is_editing {
                let hint = format!(
                    "Enter card {} (Press <e> to type)...",
                    card.payload_kind.label().to_lowercase()
                );
                for l in wrap_text_line(&hint, max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(theme.fg_muted))));
                }
            } else {
                let p_prefix = if is_editing { "> " } else { "  " };
                for l in wrap_text_line(&format!("{}{}", p_prefix, self.prompt_input), max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::White))));
                }
            }

            if !card.response.is_empty() {
                lines.push(Line::from(Span::styled(sep, Style::default().fg(theme.fg_border))));
                lines.push(Line::from(Span::styled(
                    "Execution Output:",
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )));
                for r_line in card.response.lines().take(8) {
                    for l in wrap_text_line(r_line, max_w) {
                        lines.push(Line::from(Span::styled(l, Style::default().fg(Color::LightCyan))));
                    }
                }
            }
        }

        lines
    }
}
