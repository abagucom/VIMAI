use crate::ui::icons::GLYPH_TASK;

use super::super::card::{CardKind, ExecutionKind, FlowCard};
use super::super::loop_container::find_card;
use super::types::DragState;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    /// Guarantees every Loop card contains at least one inner card.
    pub fn ensure_loop_containers(&mut self) {
        let loop_ids: Vec<String> = self
            .all_cards_flat()
            .into_iter()
            .filter(|c| c.card_kind == CardKind::Loop && c.inner_cards.is_empty())
            .map(|c| c.id.clone())
            .collect();

        for loop_id in loop_ids {
            let (num, inner_id) = self.next_custom_card();
            let inner = FlowCard::new(
                inner_id,
                format!("Task {}", num),
                CardKind::Task.badge(),
                GLYPH_TASK,
                ExecutionKind::Parallel,
                "",
                "",
                0,
                0,
            );
            if let Some(loop_card) = self.get_card_mut(&loop_id) {
                loop_card.inner_cards.push(inner);
            }
        }
    }

    pub fn add_inner_card_to_loop(&mut self, loop_id: &str) -> Option<String> {
        let (num, inner_id) = self.next_custom_card();
        let inner = FlowCard::new(
            inner_id.clone(),
            format!("Task {}", num),
            CardKind::Task.badge(),
            GLYPH_TASK,
            ExecutionKind::Parallel,
            "",
            "",
            0,
            0,
        );
        let loop_card = self.get_card_mut(loop_id)?;
        if loop_card.card_kind != CardKind::Loop {
            return None;
        }
        loop_card.is_collapsed = false;
        loop_card.inner_cards.push(inner);
        self.selected_card_id = Some(inner_id.clone());
        self.finalize_graph_change();
        Some(inner_id)
    }

    /// Toggles collapsed/expanded state for `loop_id`, keeping selection valid on the Loop when collapsed.
    pub fn toggle_loop_collapse(&mut self, loop_id: &str) -> Option<bool> {
        let next_collapsed = {
            let card = self.get_card_mut(loop_id)?;
            if card.card_kind != CardKind::Loop {
                return None;
            }
            card.is_collapsed = !card.is_collapsed;
            card.is_collapsed
        };
        if next_collapsed {
            let sel_inside = self.selected_card_id.as_deref().is_some_and(|sid| {
                sid == loop_id
                    || self
                        .get_card(loop_id)
                        .is_some_and(|lc| find_card(&lc.inner_cards, sid).is_some())
            });
            if sel_inside {
                self.selected_card_id = Some(loop_id.to_string());
            }
            if matches!(
                self.drag_state,
                DragState::Card { .. } | DragState::Connecting { .. }
            ) {
                self.drag_state = DragState::None;
            }
        } else {
            self.selected_card_id = Some(loop_id.to_string());
        }
        self.finalize_graph_change();
        Some(next_collapsed)
    }

    pub fn toggle_selected_loop_collapse(&mut self) -> Option<(String, bool)> {
        let loop_id = self.selected_loop_target_id()?;
        let collapsed = self.toggle_loop_collapse(&loop_id)?;
        Some((loop_id, collapsed))
    }

    pub fn add_inner_card_for_selection(&mut self) -> Option<(String, String)> {
        let loop_id = self.selected_loop_target_id()?;
        let new_id = self.add_inner_card_to_loop(&loop_id)?;
        Some((loop_id, new_id))
    }

    pub fn add_custom_card_for_context(&mut self) -> (String, bool) {
        if let Some(loop_id) = self.selected_loop_target_id() {
            if let Some(new_id) = self.add_inner_card_to_loop(&loop_id) {
                return (new_id, true);
            }
        }
        (self.add_custom_card(), false)
    }
}
