use crate::flow_canvas::card::{CardKind, CardPayloadKind, ExecutionKind};
use crate::flow_canvas::engine::CanvasAction;

use super::AddFlowWorkflow;

impl AddFlowWorkflow {
    pub fn add_card(&mut self, prompt: &str, execution_kind: ExecutionKind) -> String {
        let id = self.canvas.add_custom_card_with_details(prompt, execution_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_condition_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        let id = self.canvas.add_condition_card(prompt, payload_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added If card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_if_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_condition_card(prompt, payload_kind)
    }

    pub fn add_loop_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        let id = self.canvas.add_loop_card(prompt, payload_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added Loop card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_inner_card_for_selection(&mut self) -> Option<(String, String)> {
        let res = self.canvas.add_inner_card_for_selection();
        if let Some((ref loop_id, ref inner_id)) = res {
            self.sync_prompt_from_selected();
            self.status = format!("Added inner card [{}] inside Loop [{}]", inner_id, loop_id);
            self.autosave();
        }
        res
    }

    pub fn add_card_for_context(&mut self) -> (String, bool) {
        if let Some(loop_id) = self.canvas.selected_loop_target_id() {
            if let Some(new_id) = self.canvas.add_inner_card_to_loop(&loop_id) {
                self.sync_prompt_from_selected();
                self.status = format!("Added inner card [{}]", new_id);
                self.autosave();
                return (new_id, true);
            }
        }
        (self.add_card("", ExecutionKind::Parallel), false)
    }

    pub fn toggle_selected_card_kind(&mut self) -> Option<CardKind> {
        let res = self.canvas.toggle_selected_card_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card kind set to {}", kind.status_display());
        }
        self.autosave();
        res
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let res = self.canvas.set_selected_card_kind(kind);
        if let Some(k) = res {
            self.status = format!("Selected card set to {}", k.status_display());
        }
        self.autosave();
        res
    }

    pub fn toggle_selected_payload_kind(&mut self) -> Option<CardPayloadKind> {
        let res = self.canvas.toggle_selected_payload_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card payload set to {}", kind.label());
        }
        self.autosave();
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
        self.autosave();
        res
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        let act = self.canvas.rearrange_cards();
        self.status = "Cards rearranged cleanly in layers".to_string();
        self.autosave();
        act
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
        self.autosave();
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
        self.autosave();
        res
    }

    pub fn try_delete_selected(&mut self) -> Result<String, String> {
        let res = self.canvas.try_delete_selected();
        match &res {
            Ok(_) => {
                self.sync_prompt_from_selected();
                self.status = "Card removed from canvas".to_string();
                self.autosave();
            }
            Err(err) => self.status = err.clone(),
        }
        res
    }

    pub fn delete_selected(&mut self) {
        let _ = self.try_delete_selected();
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
            self.autosave();
        }
    }
}
