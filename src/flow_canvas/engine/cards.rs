use crate::ui::icons::GLYPH_TASK;

use super::super::card::{CardKind, CardPayloadKind, ExecutionKind, FlowCard};
use super::super::edge::FlowEdge;
use super::super::loop_container::{
    auto_update_execution_kinds_in, card_exists_recursive, collect_all_cards_flat,
    collect_visible_cards_flat, find_card, find_card_mut, find_parent_loop_id,
    sanitize_edges_recursive,
};
use super::types::CanvasAction;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn toggle_selected_payload_kind(&mut self) -> Option<CardPayloadKind> {
        let id = self.selected_card_id.clone()?;
        let card = self.get_card_mut(&id)?;
        Some(card.toggle_payload_kind())
    }

    pub fn toggle_selected_schedule(&mut self) -> Option<Option<String>> {
        let id = self.selected_card_id.clone()?;
        let card = self.get_card_mut(&id)?;
        if card.schedule_enabled {
            card.schedule_enabled = false;
            card.schedule = None;
            Some(None)
        } else {
            card.schedule_enabled = true;
            card.schedule = Some("*/5 * * * *".to_string());
            Some(card.schedule.clone())
        }
    }

    pub fn set_selected_schedule(&mut self, cron: impl Into<String>) {
        if let Some(id) = self.selected_card_id.clone() {
            if let Some(card) = self.get_card_mut(&id) {
                card.schedule = Some(cron.into());
                card.schedule_enabled = true;
            }
        }
    }

    pub fn toggle_pipeline_schedule(&mut self) -> CanvasAction {
        if self.pipeline_scheduled {
            self.pipeline_scheduled = false;
            self.pipeline_schedule = None;
            CanvasAction::StatusMessage("Pipeline cron schedule disabled".to_string())
        } else {
            self.pipeline_scheduled = true;
            self.pipeline_schedule = Some("*/5 * * * *".to_string());
            CanvasAction::StatusMessage("Pipeline scheduled as cron job: */5 * * * *".to_string())
        }
    }

    pub fn get_card(&self, id: &str) -> Option<&FlowCard> {
        find_card(&self.cards, id)
    }

    pub fn get_card_mut(&mut self, id: &str) -> Option<&mut FlowCard> {
        find_card_mut(&mut self.cards, id)
    }

    pub fn selected_card(&self) -> Option<&FlowCard> {
        self.selected_card_id.as_deref().and_then(|id| self.get_card(id))
    }

    pub fn parent_loop_id_of(&self, id: &str) -> Option<String> {
        find_parent_loop_id(&self.cards, id)
    }

    pub fn selected_loop_target_id(&self) -> Option<String> {
        let sel_id = self.selected_card_id.as_deref()?;
        if self.get_card(sel_id).is_some_and(|c| c.card_kind == CardKind::Loop) {
            return Some(sel_id.to_string());
        }
        self.parent_loop_id_of(sel_id)
    }

    pub(super) fn all_cards_flat(&self) -> Vec<&FlowCard> {
        let mut out = Vec::new();
        collect_all_cards_flat(&self.cards, &mut out);
        out
    }

    pub fn visible_cards_flat(&self) -> Vec<&FlowCard> {
        let mut out = Vec::new();
        collect_visible_cards_flat(&self.cards, &mut out);
        out
    }

    pub(super) fn next_custom_card(&mut self) -> (usize, String) {
        loop {
            self.next_card_counter += 1;
            let id = format!("custom_{}", self.next_card_counter);
            if !card_exists_recursive(&self.cards, &id) {
                return (self.next_card_counter, id);
            }
        }
    }

    pub fn add_custom_card_with_details(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
    ) -> String {
        let (num, id) = self.next_custom_card();
        let title = format!("Task {}", num);
        let count = self.cards.len() as u16;
        let x = (8 + (count % 3) * 34).min(110);
        let y = (4 + (count / 3) * 8).min(30);

        let mut card = FlowCard::new(
            id.clone(),
            title,
            CardKind::Task.badge(),
            GLYPH_TASK,
            execution_kind,
            prompt.to_string(),
            "",
            x,
            y,
        );
        card.prompt = prompt.to_string();

        self.cards.push(card);
        self.selected_card_id = Some(id.clone());
        self.finalize_graph_change();
        id
    }

    pub fn finalize_graph_change(&mut self) {
        self.ensure_loop_containers();
        sanitize_edges_recursive(&mut self.cards, &mut self.edges);
        self.auto_update_execution_kinds();
        self.rearrange_cards();
    }

    pub fn auto_update_execution_kinds(&mut self) {
        auto_update_execution_kinds_in(&mut self.cards, &mut self.edges);
    }

    pub(super) fn scope_cards_and_edges(&self, member_id: &str) -> Option<(&[FlowCard], &[FlowEdge])> {
        if self.cards.iter().any(|c| c.id == member_id) {
            return Some((&self.cards, &self.edges));
        }
        let parent_id = self.parent_loop_id_of(member_id)?;
        let parent = self.get_card(&parent_id)?;
        Some((&parent.inner_cards, &parent.inner_edges))
    }

    pub(super) fn scope_cards_and_edges_mut(
        &mut self,
        member_id: &str,
    ) -> Option<(&mut Vec<FlowCard>, &mut Vec<FlowEdge>)> {
        if self.cards.iter().any(|c| c.id == member_id) {
            return Some((&mut self.cards, &mut self.edges));
        }
        let parent_id = self.parent_loop_id_of(member_id)?;
        let parent = self.get_card_mut(&parent_id)?;
        Some((&mut parent.inner_cards, &mut parent.inner_edges))
    }

    pub fn toggle_selected_card_kind(&mut self) -> Option<CardKind> {
        let sel_id = self.selected_card_id.clone()?;
        let new_kind = self.get_card_mut(&sel_id)?.toggle_card_kind();
        self.finalize_graph_change();
        Some(new_kind)
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let sel_id = self.selected_card_id.clone()?;
        let new_kind = self.get_card_mut(&sel_id)?.set_card_kind(kind);
        self.finalize_graph_change();
        Some(new_kind)
    }

    pub fn add_if_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_custom_card_with_kind(prompt, CardKind::Condition, payload_kind)
    }

    pub fn add_condition_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_if_card(prompt, payload_kind)
    }

    pub fn add_loop_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_custom_card_with_kind(prompt, CardKind::Loop, payload_kind)
    }

    pub fn add_custom_card_with_kind(
        &mut self,
        prompt: &str,
        card_kind: CardKind,
        payload_kind: CardPayloadKind,
    ) -> String {
        let (num, id) = self.next_custom_card();
        let title = match card_kind {
            CardKind::Task => format!("Task {}", num),
            CardKind::Condition => format!("If {}", num),
            CardKind::Loop => format!("Loop {}", num),
        };
        let count = self.cards.len() as u16;
        let x = (8 + (count % 3) * 34).min(110);
        let y = (4 + (count / 3) * 8).min(30);

        let mut card = FlowCard::new(
            id.clone(),
            title,
            card_kind.badge(),
            card_kind.default_icon(),
            ExecutionKind::Parallel,
            prompt.to_string(),
            "",
            x,
            y,
        )
        .with_card_kind(card_kind)
        .with_payload_kind(payload_kind);
        card.prompt = prompt.to_string();

        self.cards.push(card);
        self.selected_card_id = Some(id.clone());
        self.finalize_graph_change();
        id
    }

    pub fn add_custom_card(&mut self) -> String {
        self.add_custom_card_with_details("", ExecutionKind::Parallel)
    }

    /// Attempts to delete the selected card. Blocks deleting the last inner card inside a Loop.
    pub fn try_delete_selected(&mut self) -> Result<String, String> {
        self.cancel_linking();
        let Some(sel_id) = self.selected_card_id.clone() else {
            return Err("No card selected to remove.".to_string());
        };

        if let Some(parent_id) = self.parent_loop_id_of(&sel_id) {
            if let Some(parent) = self.get_card_mut(&parent_id) {
                if parent.inner_cards.len() <= 1 {
                    return Err("Loop must contain at least 1 card.".to_string());
                }
                parent.inner_edges.retain(|e| e.from_id != sel_id && e.to_id != sel_id);
                parent.inner_cards.retain(|c| c.id != sel_id);
                self.selected_card_id = parent
                    .inner_cards
                    .first()
                    .map(|c| c.id.clone())
                    .or(Some(parent_id));
                self.finalize_graph_change();
                return Ok("Removed card from Loop".to_string());
            }
        }

        self.edges.retain(|e| e.from_id != sel_id && e.to_id != sel_id);
        self.cards.retain(|c| c.id != sel_id);
        self.selected_card_id = self.cards.first().map(|c| c.id.clone());
        self.finalize_graph_change();
        Ok("Removed card and connections".to_string())
    }

    pub fn delete_selected(&mut self) {
        let _ = self.try_delete_selected();
    }
}
