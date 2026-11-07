use std::path::Path;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::flow_canvas::card::{CardPayloadKind, CardStatus, ExecutionKind, SessionKind};
use crate::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use super::openai::{ChatMessage, DummyOpenAiClient, AiCoderSection};

pub type CustomFlowWorkflow = AddFlowWorkflow;

#[derive(Debug, Clone)]
pub struct AddFlowWorkflow {
    pub canvas: AgentFlowCanvas,
    pub prompt_input: String,
    pub prompt_cursor: usize,
    pub is_editing: bool,
    pub status: String,
    pub last_execution_result: Option<String>,
}

impl Default for AddFlowWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

impl AddFlowWorkflow {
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

    pub fn toggle_selected_payload_kind(&mut self) -> Option<CardPayloadKind> {
        let res = self.canvas.toggle_selected_payload_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card payload set to {}", kind.label());
        }
        res
    }

    pub fn toggle_selected_schedule(&mut self) -> Option<Option<String>> {
        let res = self.canvas.toggle_selected_schedule();
        if let Some(ref sched) = res {
            if let Some(cron) = sched {
                self.status = format!("Selected card scheduled: {}", cron);
            } else {
                self.status = "Selected card schedule disabled".to_string();
            }
        }
        res
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        let act = self.canvas.rearrange_cards();
        self.status = "Cards rearranged cleanly in layers".to_string();
        act
    }

    pub fn disconnect_selected(&mut self) -> Option<(String, bool)> {
        let res = self.canvas.disconnect_selected();
        if let Some((ref title, removed)) = res {
            if removed {
                self.status = format!("Disconnected right-side nodes from [{}].", title);
            } else {
                self.status = format!("Card [{}] has no right-side connections to disconnect.", title);
            }
        } else {
            self.status = "No card selected. Select a card to disconnect.".to_string();
        }
        res
    }

    pub fn start_renaming_selected(&mut self) -> bool {
        let res = self.canvas.start_renaming_selected();
        if res {
            self.status = format!("Renaming card: {}", self.canvas.rename_input);
        }
        res
    }

    pub fn confirm_rename(&mut self) -> Option<String> {
        let res = self.canvas.confirm_rename();
        if let Some(ref title) = res {
            self.status = format!("Renamed card to [{}]", title);
        }
        res
    }

    pub fn cancel_rename(&mut self) {
        self.canvas.cancel_rename();
        self.status = "Rename cancelled".to_string();
    }

    pub fn rename_selected(&mut self, new_title: &str) -> Option<String> {
        let res = self.canvas.rename_selected(new_title);
        if let Some(ref title) = res {
            self.status = format!("Renamed card to [{}]", title);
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
                    String::new()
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
            let (id, prompt, session_kind, payload_kind) = {
                let card = &self.canvas.cards[idx];
                (card.id.clone(), card.prompt.clone(), card.session_kind, card.payload_kind)
            };

            let response = match payload_kind {
                CardPayloadKind::Program => {
                    format!(
                        "### Program Execution: `{}`\n\n\
                        ⚙ Command: {}\n\
                        Status: 0 [SUCCESS]\n\
                        Output:\n\
                        Program completed execution successfully.",
                        if prompt.is_empty() { "default-task" } else { &prompt },
                        prompt
                    )
                }
                CardPayloadKind::Prompt => {
                    match session_kind {
                        SessionKind::Old => {
                            // Same old session: includes previous session turns
                            let res = openai.complete_with_history(
                                AiCoderSection::AddFlow,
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
                                AiCoderSection::AddFlow,
                                Some(&prompt),
                                file_path,
                                &[],
                            )
                        }
                    }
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

        lines.push("Add Flow".to_string());
        lines.push(sep.clone());

        if self.canvas.cards.is_empty() {
            lines.push("Blank Canvas • 0 Cards".to_string());
            lines.push("Press <n> to create your first card.".to_string());
            lines.push("• Connect: Sequentially & Parallely".to_string());
            lines.push("• Sessions: Old (Shared) & New (Parallel)".to_string());
            lines.push("• Payload: Prompt (LLM) & Program (Cron/Job)".to_string());
            lines.push(sep.clone());
            lines.push("Shortcuts:".to_string());
            lines.push("  <n>: Add card".to_string());
            lines.push("  <c>: Connect sequentially".to_string());
            lines.push("  <p>: Connect parallely".to_string());
            lines.push("  <d>: Disconnect right-side nodes".to_string());
            lines.push("  <F2>/<R>: Rename card".to_string());
            lines.push("  <s>: Toggle session (Old/New)".to_string());
            lines.push("  <t>: Toggle payload (Prompt/Program)".to_string());
            lines.push("  <C>: Toggle Cron schedule".to_string());
            lines.push("  <a>: Rearrange cards cleanly".to_string());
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
            let sched_str = if card.schedule.is_some() { "⏰" } else { "" };
            let line = format!("{} [{}] {} {} {} {} {} {}", marker, i + 1, card.title, card.payload_kind.badge(), card.session_kind.badge(), card.execution_kind.label(), badge, sched_str);
            lines.push(line.trim_end().to_string());
        }

        lines.push(sep.clone());
        if self.canvas.is_renaming() {
            lines.push("Rename Node:".to_string());
            lines.push(format!("> [{}_]", self.canvas.rename_input));
            lines.push("Press <Enter> to save, <Esc> to cancel".to_string());
            lines.push(sep.clone());
        }
        if let Some(card) = self.canvas.selected_card() {
            let sched_desc = card.schedule.as_deref().map(|s| format!(" • Cron: [{}]", s)).unwrap_or_default();
            lines.push(format!("Active Card: {} [{}] • {}{}", card.title, card.session_kind.label(), card.payload_kind.label(), sched_desc));
            lines.push(format!("Connection: {}", card.execution_kind.label()));
            lines.push(sep.clone());
            lines.push(format!("{}:", card.payload_kind.label()));
            if self.prompt_input.is_empty() && !is_editing {
                lines.push(format!("Enter card {} (Press Enter to type)...", card.payload_kind.label().to_lowercase()));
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
                "Add Flow",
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
            lines.push(Line::from(Span::styled("• Payloads: Prompt (LLM) & Program (Cron)", Style::default().fg(Color::Green))));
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
                Span::raw(": Disconnect right-side nodes"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <F2>/<R>", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(": Rename selected card"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <s>", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle session (Old / New)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <t>", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle payload (Prompt / Program)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <C>", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle Cron schedule"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <a>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Rearrange cards cleanly"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <Enter>", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(": Type prompt / program"),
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

            let payload_style = match card.payload_kind {
                CardPayloadKind::Prompt => Style::default().fg(Color::Cyan),
                CardPayloadKind::Program => Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD),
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

            let sched_badge = if card.schedule.is_some() { " ⏰" } else { "" };

            lines.push(Line::from(vec![
                Span::styled(marker, line_style),
                Span::styled(format!("[{}] {} ", i + 1, card.title), line_style),
                Span::styled(format!("{} ", card.payload_kind.badge()), payload_style),
                Span::styled(format!("{} ", card.session_kind.badge()), session_style),
                Span::styled(format!("{} ", card.execution_kind.label()), exec_style),
                Span::styled(badge, Style::default().fg(badge_color).add_modifier(Modifier::BOLD)),
                Span::styled(sched_badge, Style::default().fg(Color::Yellow)),
            ]));
        }

        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        if self.canvas.is_renaming() {
            lines.push(Line::from(Span::styled("Rename Node:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(format!("[{}_]", self.canvas.rename_input), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            ]));
            lines.push(Line::from(Span::styled("Press <Enter> to save, <Esc> to cancel", Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        }
        if let Some(card) = self.canvas.selected_card() {
            let session_color = match card.session_kind {
                SessionKind::Old => Color::Yellow,
                SessionKind::New => Color::LightCyan,
            };
            let cron_str = card.schedule.as_deref().map(|s| format!(" • ⏰ Cron: [{}]", s)).unwrap_or_default();
            lines.push(Line::from(vec![
                Span::styled("Active Card: ", Style::default().fg(Color::DarkGray)),
                Span::styled(card.title.clone(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.payload_kind.label(), Style::default().fg(Color::LightGreen)),
                Span::raw(" • "),
                Span::styled(card.session_kind.label(), Style::default().fg(session_color).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.execution_kind.label(), Style::default().fg(card.execution_kind.color())),
                Span::styled(cron_str, Style::default().fg(Color::Yellow)),
            ]));

            lines.push(Line::from(Span::styled(format!("Card {}:", card.payload_kind.label()), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            if self.prompt_input.is_empty() && !is_editing {
                lines.push(Line::from(Span::styled(format!("Enter card {} (Press Enter to type)...", card.payload_kind.label().to_lowercase()), Style::default().fg(Color::DarkGray))));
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
