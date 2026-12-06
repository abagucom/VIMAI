use crossterm::event::{KeyCode, KeyModifiers};

use super::super::edge::LinkSessionMode;
use super::types::CanvasAction;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn is_linking(&self) -> bool {
        self.linking_from_card_id.is_some()
    }

    pub fn is_selecting_link_session(&self) -> bool {
        self.linking_from_card_id.is_some() && self.linking_target_card_id.is_some()
    }

    pub fn cancel_linking(&mut self) {
        self.linking_from_card_id = None;
        self.linking_target_card_id = None;
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        self.link_candidates.clear();
    }

    fn open_link_session_prompt(
        &mut self,
        from_id: &str,
        target_id: &str,
        target_title: &str,
    ) -> CanvasAction {
        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.linking_from_card_id = Some(from_id.to_string());
        self.linking_target_card_id = Some(target_id.to_string());
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        let from_title = self
            .get_card(from_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| from_id.to_string());
        CanvasAction::StatusMessage(format!(
            "Link [{}] ──► [{}]: Continue Session or New Session (Esc to cancel)",
            from_title, target_title
        ))
    }

    pub(super) fn prompt_link_session_or_error(
        &mut self,
        from_id: &str,
        to_id: &str,
        target_label: &str,
    ) -> CanvasAction {
        if self.would_create_cycle(from_id, to_id) {
            return self.link_rejected_action(from_id, to_id, target_label);
        }
        self.link_candidates.clear();
        self.open_link_session_prompt(from_id, to_id, target_label)
    }

    pub fn start_linking_or_auto_link(&mut self) -> CanvasAction {
        let Some(from_id) = self.selected_card_id.clone() else {
            return CanvasAction::StatusMessage("Select a card to link.".to_string());
        };
        let from_title = self
            .get_card(&from_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| from_id.clone());

        let candidates = self.valid_link_candidates(&from_id);
        if candidates.is_empty() {
            let scope_len = self
                .scope_cards_and_edges(&from_id)
                .map(|(cards, _)| cards.len())
                .unwrap_or(0);
            let has_cycle_blocked = self
                .scope_cards_and_edges(&from_id)
                .map(|(cards, _)| {
                    cards
                        .iter()
                        .any(|c| c.id != from_id && self.would_create_cycle(&from_id, &c.id))
                })
                .unwrap_or(false);
            if scope_len < 2 {
                let msg = if self.parent_loop_id_of(&from_id).is_some() {
                    "Need at least 2 cards inside Loop to link."
                } else {
                    "Need at least 2 cards to link."
                };
                return CanvasAction::StatusMessage(msg.to_string());
            } else if has_cycle_blocked {
                return CanvasAction::StatusMessage(format!(
                    "Cannot link [{}]: remaining cards are already linked or cycles are not allowed (DAG only)",
                    from_title
                ));
            }
            return CanvasAction::StatusMessage(format!(
                "Card [{}] is already linked to all valid cards.",
                from_title
            ));
        }

        if candidates.len() == 1 {
            let target_id = candidates[0].card_id.clone();
            let target_title = candidates[0].title.clone();
            self.link_candidates = candidates;
            return self.open_link_session_prompt(&from_id, &target_id, &target_title);
        }

        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.linking_from_card_id = Some(from_id);
        self.linking_target_card_id = None;
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        self.link_candidates = candidates;
        CanvasAction::StatusMessage(format!(
            "Select target card number to link [{}] (Esc to cancel)",
            from_title
        ))
    }

    fn sync_link_selection_from_input(&mut self) {
        let trimmed = self.link_input.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Ok(num) = trimmed.parse::<usize>() {
            if let Some(exact) = self.link_candidates.iter().position(|c| c.number == num) {
                self.link_selected_index = exact;
                return;
            }
        }
        if let Some(prefix_idx) = self
            .link_candidates
            .iter()
            .position(|c| c.number.to_string().starts_with(trimmed))
        {
            self.link_selected_index = prefix_idx;
        }
    }

    pub fn confirm_link_selection(&mut self) -> CanvasAction {
        let Some(from_id) = self.linking_from_card_id.clone() else {
            return CanvasAction::None;
        };

        let trimmed = self.link_input.trim().to_string();
        let chosen = if !trimmed.is_empty() {
            let Ok(num) = trimmed.parse::<usize>() else {
                self.link_input.clear();
                return CanvasAction::StatusMessage(format!(
                    "Invalid card number [{}]. Pick one of the listed card numbers.",
                    trimmed
                ));
            };

            if let Some(cand) = self.link_candidates.iter().find(|c| c.number == num).cloned() {
                cand
            } else {
                let numbers = self.card_display_numbers();
                let matching_id = numbers
                    .into_iter()
                    .find(|(_, card_num)| *card_num == num)
                    .map(|(cid, _)| cid);
                self.link_input.clear();
                if let Some(cid) = matching_id {
                    let same_scope = self
                        .scope_cards_and_edges(&from_id)
                        .map(|(cards, _)| cards.iter().any(|c| c.id == cid))
                        .unwrap_or(false);
                    if !same_scope {
                        return CanvasAction::StatusMessage(format!(
                            "Cannot link to Card #{}: cards across Loop boundaries cannot be linked.",
                            num
                        ));
                    }
                    if self.would_create_cycle(&from_id, &cid) {
                        return CanvasAction::StatusMessage(format!(
                            "Cannot link to Card #{}: cycles are not allowed (DAG only)",
                            num
                        ));
                    }
                    return CanvasAction::StatusMessage(format!(
                        "Card #{} is already directly linked.",
                        num
                    ));
                }
                return CanvasAction::StatusMessage(format!(
                    "Card #{} is not a valid target.",
                    num
                ));
            }
        } else if let Some(cand) = self.link_candidates.get(self.link_selected_index).cloned() {
            cand
        } else {
            return CanvasAction::None;
        };

        self.link_candidates.clear();
        self.open_link_session_prompt(&from_id, &chosen.card_id, &chosen.title)
    }

    pub fn confirm_link_session(&mut self) -> CanvasAction {
        let Some(from_id) = self.linking_from_card_id.clone() else {
            return CanvasAction::None;
        };
        let Some(to_id) = self.linking_target_card_id.clone() else {
            return CanvasAction::None;
        };
        let target_label = self
            .get_card(&to_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| to_id.clone());
        let session_mode = if self.link_session_index == 0 {
            LinkSessionMode::Continue
        } else {
            LinkSessionMode::New
        };
        self.cancel_linking();
        self.try_link_action_with_session(&from_id, &to_id, &target_label, session_mode)
    }

    pub fn handle_link_popup_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> CanvasAction {
        if !self.is_linking() {
            return CanvasAction::None;
        }
        if self.is_selecting_link_session() {
            return match code {
                KeyCode::Esc => {
                    self.cancel_linking();
                    CanvasAction::StatusMessage("Link cancelled".to_string())
                }
                KeyCode::Enter => self.confirm_link_session(),
                KeyCode::Up | KeyCode::Left => {
                    self.link_session_index = 0;
                    CanvasAction::None
                }
                KeyCode::Down | KeyCode::Right => {
                    self.link_session_index = 1;
                    CanvasAction::None
                }
                KeyCode::Char('1') | KeyCode::Char('c') | KeyCode::Char('C')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.link_session_index = 0;
                    CanvasAction::None
                }
                KeyCode::Char('2') | KeyCode::Char('n') | KeyCode::Char('N')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.link_session_index = 1;
                    CanvasAction::None
                }
                _ => CanvasAction::None,
            };
        }
        match code {
            KeyCode::Esc => {
                self.cancel_linking();
                CanvasAction::StatusMessage("Link cancelled".to_string())
            }
            KeyCode::Enter => self.confirm_link_selection(),
            KeyCode::Up => {
                self.link_input.clear();
                self.link_selected_index = self.link_selected_index.saturating_sub(1);
                CanvasAction::None
            }
            KeyCode::Down => {
                self.link_input.clear();
                if self.link_selected_index + 1 < self.link_candidates.len() {
                    self.link_selected_index += 1;
                }
                CanvasAction::None
            }
            KeyCode::Backspace => {
                self.link_input.pop();
                self.sync_link_selection_from_input();
                CanvasAction::None
            }
            KeyCode::Char(c) if c.is_ascii_digit() && modifiers.is_empty() => {
                self.link_input.push(c);
                self.sync_link_selection_from_input();
                CanvasAction::None
            }
            _ => CanvasAction::None,
        }
    }
}
