use std::path::Path;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::flow_canvas::card::{CardStatus, ExecutionKind, SessionKind};
use crate::flow_canvas::engine::AgentFlowCanvas;
use super::openai::{ChatMessage, DummyOpenAiClient, AiCoderSection};

#[derive(Debug, Clone)]
pub struct CustomFlowWorkflow {
    pub canvas: AgentFlowCanvas,
    pub prompt_input: String,
    pub prompt_cursor: usize,
    pub is_editing: bool,
    pub status: String,
    pub last_execution_result: Option<String>,
}

impl Default for CustomFlowWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomFlowWorkflow {
    pub fn new() -> Self {
        Self {
            canvas: AgentFlowCanvas::new_empty(),
            prompt_input: String::new(),
            prompt_cursor: 0,
            is_editing: false,
            status: "Ready • Blank Canvas".to_string(),
            last_execution_result: None,
        }
    }

    pub fn add_card(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
        session_kind: SessionKind,
    ) -> String {
        let id = self.canvas.add_custom_card_with_details(prompt, execution_kind, session_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added card [{}]", id);
        id
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect_sequential(from_id, to_id);
        if res.is_some() {
            self.status = format!("Connected [{}] ──► [{}] (Sequential)", from_id, to_id);
        }
        res
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect_parallel(from_id, to_id);
        if res.is_some() {
            self.status = format!("Connected [{}] ══► [{}] (Parallel)", from_id, to_id);
        }
        res
    }

    pub fn toggle_selected_session(&mut self) -> Option<SessionKind> {
        let res = self.canvas.toggle_selected_session();
        if let Some(kind) = res {
            self.status = format!("Selected card session set to {}", kind.label());
        }
        res
    }

    pub fn disconnect_selected(&mut self) -> Option<String> {
        let res = self.canvas.disconnect_selected();
        if let Some(ref title) = res {
            self.status = format!("Disconnected [{}]. Will run in parallel.", title);
        } else {
            self.status = "Card is disconnected. Will run in parallel.".to_string();
        }
        res
    }

    pub fn delete_selected(&mut self) {
        self.canvas.delete_selected();
        self.sync_prompt_from_selected();
        self.status = "Card removed from canvas".to_string();
    }

    pub fn select_next_card(&mut self) {
        self.canvas.select_next_card();
        self.sync_prompt_from_selected();
    }

    pub fn select_prev_card(&mut self) {
        self.canvas.select_prev_card();
        self.sync_prompt_from_selected();
    }

    pub fn sync_prompt_from_selected(&mut self) {
        if let Some(card) = self.canvas.selected_card() {
            self.prompt_input = card.prompt.clone();
            self.prompt_cursor = self.prompt_input.chars().count();
        } else {
            self.prompt_input.clear();
            self.prompt_cursor = 0;
        }
    }

    pub fn sync_prompt_to_selected(&mut self) {
        if let Some(sel_id) = self.canvas.selected_card_id.clone() {
            if let Some(card) = self.canvas.get_card_mut(&sel_id) {
                card.prompt = self.prompt_input.clone();
                card.policy = if self.prompt_input.trim().is_empty() {
                    "Custom agent sub-routine".to_string()
                } else {
                    self.prompt_input.clone()
                };
            }
        }
    }

    pub fn execute_pipeline(
        &mut self,
        openai: &DummyOpenAiClient,
        file_path: Option<&Path>,
        chat_history: &mut Vec<ChatMessage>,
    ) {
        if self.canvas.cards.is_empty() {
            self.status = "Canvas is blank. Add cards with <n> first.".to_string();
            return;
        }

        self.canvas.start_pipeline();
        let mut last_res = String::new();

        // Process cards in pipeline order
        for idx in 0..self.canvas.cards.len() {
            let (id, prompt, session_kind) = {
                let card = &self.canvas.cards[idx];
                (card.id.clone(), card.prompt.clone(), card.session_kind)
            };

            let response = match session_kind {
                SessionKind::Old => {
                    // Same old session: includes previous session turns
                    let res = openai.complete_with_history(
                        AiCoderSection::CustomFlow,
                        Some(&prompt),
                        file_path,
                        chat_history,
                    );
                    chat_history.push(ChatMessage {
                        role: "user".to_string(),
                        content: prompt.clone(),
                    });
                    chat_history.push(ChatMessage {
                        role: "assistant".to_string(),
                        content: res.clone(),
                    });
                    res
                }
                SessionKind::New => {
                    // New parallel session: fresh context without prior session turns
                    openai.complete_with_history(
                        AiCoderSection::CustomFlow,
                        Some(&prompt),
                        file_path,
                        &[],
                    )
                }
            };

            last_res = response.clone();
            if let Some(card) = self.canvas.get_card_mut(&id) {
                card.status = CardStatus::Complete;
                card.response = response;
                card.summary = "Completed".to_string();
            }
        }

        for edge in &mut self.canvas.edges {
            edge.active = true;
        }

        self.canvas.is_running = false;
        self.last_execution_result = Some(last_res);
        self.status = "Pipeline Executed Successfully".to_string();
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        lines.push("Custom Flow".to_string());
        lines.push(sep.clone());

        if self.canvas.cards.is_empty() {
            lines.push("Blank Canvas • 0 Cards".to_string());
            lines.push("Press <n> to create your first card.".to_string());
            lines.push("• Connect: Sequentially & Parallely".to_string());
            lines.push("• Sessions: Old (Shared) & New (Parallel)".to_string());
            lines.push(sep.clone());
            lines.push("Shortcuts:".to_string());
            lines.push("  <n>: Add card".to_string());
            lines.push("  <c>: Connect sequentially".to_string());
            lines.push("  <p>: Connect parallely".to_string());
            lines.push("  <d>: Disconnect card (runs in parallel)".to_string());
            lines.push("  <s>: Toggle session (Old/New)".to_string());
            lines.push("  <Enter>: Edit card prompt".to_string());
            lines.push("  <r>: Run pipeline".to_string());
            return lines;
        }

        let info = format!("Cards ({}) • Wires ({}) • {}", self.canvas.cards.len(), self.canvas.edges.len(), self.status);
        lines.push(info);
        lines.push(sep.clone());

        for (i, card) in self.canvas.cards.iter().enumerate() {
            let is_sel = self.canvas.selected_card_id.as_deref() == Some(&card.id);
            let marker = if is_sel { ">" } else { " " };
            let (badge, _) = card.status.badge();
            let line = format!("{} [{}] {} {} {} {}", marker, i + 1, card.title, card.session_kind.badge(), card.execution_kind.label(), badge);
            lines.push(line);
        }

        lines.push(sep.clone());
        if let Some(card) = self.canvas.selected_card() {
            lines.push(format!("Active Card: {} [{}]", card.title, card.session_kind.label()));
            lines.push(format!("Connection: {}", card.execution_kind.label()));
            lines.push(sep.clone());
            lines.push("Prompt:".to_string());
            if self.prompt_input.is_empty() && !is_editing {
                lines.push("Enter card prompt (Press Enter to type)...".to_string());
            } else {
                lines.push(format!("> {}", self.prompt_input));
            }

            if !card.response.is_empty() {
                lines.push(sep.clone());
                lines.push("Output:".to_string());
                for r_line in card.response.lines().take(8) {
                    lines.push(r_line.to_string());
                }
            }
        }

        lines
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        lines.push(Line::from(vec![
            Span::styled(
                "Custom Flow",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled("[Blank Canvas]", Style::default().fg(Color::DarkGray)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));

        if self.canvas.cards.is_empty() {
            lines.push(Line::from(Span::styled("Blank Canvas • 0 Cards", Style::default().fg(Color::Yellow))));
            lines.push(Line::from(Span::styled("Press <n> to create your first card.", Style::default().fg(Color::White))));
            lines.push(Line::from(Span::styled("• Connect: Sequential (c) & Parallel (p)", Style::default().fg(Color::LightCyan))));
            lines.push(Line::from(Span::styled("• Sessions: Old (Shared) & New (Parallel)", Style::default().fg(Color::LightMagenta))));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(Span::styled("Shortcuts Guide:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(vec![
                Span::styled("  <n>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Add new card"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <c>", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(": Connect sequentially"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <p>", Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Connect parallely"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <d>", Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)),
                Span::raw(": Disconnect card (runs in parallel)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <s>", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle session (Old / New)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <Enter>", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(": Type prompt"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <r>", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(": Run pipeline"),
            ]));
            return lines;
        }

        let info = format!("Cards ({}) • Wires ({})", self.canvas.cards.len(), self.canvas.edges.len());
        lines.push(Line::from(vec![
            Span::styled(info, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" • "),
            Span::styled(self.status.clone(), Style::default().fg(Color::LightCyan)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));

        for (i, card) in self.canvas.cards.iter().enumerate() {
            let is_sel = self.canvas.selected_card_id.as_deref() == Some(&card.id);
            let marker = if is_sel { "> " } else { "  " };
            let (badge, badge_color) = card.status.badge();

            let session_style = match card.session_kind {
                SessionKind::Old => Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                SessionKind::New => Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
            };

            let exec_style = match card.execution_kind {
                ExecutionKind::Sequential => Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
                ExecutionKind::Parallel => Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            };

            let line_style = if is_sel {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            lines.push(Line::from(vec![
                Span::styled(marker, line_style),
                Span::styled(format!("[{}] {} ", i + 1, card.title), line_style),
                Span::styled(format!("{} ", card.session_kind.badge()), session_style),
                Span::styled(format!("{} ", card.execution_kind.label()), exec_style),
                Span::styled(badge, Style::default().fg(badge_color).add_modifier(Modifier::BOLD)),
            ]));
        }

        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        if let Some(card) = self.canvas.selected_card() {
            let session_color = match card.session_kind {
                SessionKind::Old => Color::Yellow,
                SessionKind::New => Color::LightCyan,
            };
            lines.push(Line::from(vec![
                Span::styled("Active Card: ", Style::default().fg(Color::DarkGray)),
                Span::styled(card.title.clone(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.session_kind.label(), Style::default().fg(session_color).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.execution_kind.label(), Style::default().fg(card.execution_kind.color())),
            ]));

            lines.push(Line::from(Span::styled("Card Prompt:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            if self.prompt_input.is_empty() && !is_editing {
                lines.push(Line::from(Span::styled("Enter card prompt (Press Enter to type)...", Style::default().fg(Color::DarkGray))));
            } else {
                let p_prefix = if is_editing { "> " } else { "  " };
                lines.push(Line::from(vec![
                    Span::styled(p_prefix, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::styled(self.prompt_input.clone(), Style::default().fg(Color::White)),
                ]));
            }

            if !card.response.is_empty() {
                lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
                lines.push(Line::from(Span::styled("Execution Output:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
                for r_line in card.response.lines().take(8) {
                    lines.push(Line::from(Span::styled(r_line.to_string(), Style::default().fg(Color::LightCyan))));
                }
            }
        }

        lines
    }
}
