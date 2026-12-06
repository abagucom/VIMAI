use std::collections::HashMap;

use super::super::card::{CardStatus, ExecutionKind, FlowCard};
use super::super::edge::FlowEdge;
use super::super::loop_container::topological_order_for;
use super::types::CanvasAction;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    /// Returns card IDs in topological execution order along with their DAG layer depth.
    /// Cycles are broken deterministically in card creation order so traversal always terminates.
    pub fn topological_order_with_layers(&self) -> (Vec<String>, HashMap<String, usize>) {
        topological_order_for(&self.cards, &self.edges)
    }

    pub fn start_pipeline(&mut self) {
        fn reset_cards(cards: &mut [FlowCard], edges: &mut [FlowEdge]) {
            for card in cards.iter_mut() {
                card.status = CardStatus::Pending;
                reset_cards(&mut card.inner_cards, &mut card.inner_edges);
            }
            for edge in edges.iter_mut() {
                edge.active = false;
            }
        }
        reset_cards(&mut self.cards, &mut self.edges);
        self.is_running = true;
        self.execution_step = 0;
        self.step_progress = 0;
    }

    pub fn run_selected_card(&mut self) -> CanvasAction {
        if let Some(ref sel_id) = self.selected_card_id.clone() {
            if let Some(card) = self.get_card_mut(sel_id) {
                let title = card.title.clone();
                card.status = CardStatus::Running { progress: 50 };
                for inner in &mut card.inner_cards {
                    inner.status = CardStatus::Running { progress: 50 };
                }
                return CanvasAction::StatusMessage(format!("Card [{}] run started!", title));
            }
        }
        CanvasAction::StatusMessage("No card selected. Select a card to run.".to_string())
    }

    pub fn delete_flow(&mut self) -> CanvasAction {
        if self.cards.is_empty() {
            let prev_name = self.flow_name.clone();
            self.cards.clear();
            self.edges.clear();
            self.selected_card_id = None;
            self.flow_name = "New Flow".to_string();
            self.is_running = false;
            CanvasAction::StatusMessage(format!("Flow [{}] deleted", prev_name))
        } else {
            CanvasAction::StatusMessage(
                "Delete Flow disabled: flow contains cards. Delete all cards first.".to_string(),
            )
        }
    }

    pub(super) fn tick_idle_cards(cards: &mut [FlowCard]) {
        for card in cards.iter_mut() {
            if let CardStatus::Running { progress } = card.status {
                if progress >= 100 {
                    card.status = CardStatus::Complete;
                } else {
                    card.status = CardStatus::Running {
                        progress: progress.saturating_add(50),
                    };
                }
            }
            Self::tick_idle_cards(&mut card.inner_cards);
        }
    }

    pub(super) fn tick_custom_dag(
        cards: &mut [FlowCard],
        edges: &mut [FlowEdge],
        step_progress: &mut u8,
    ) -> bool {
        let running_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Running { .. }))
            .map(|c| c.id.clone())
            .collect();

        if !running_ids.is_empty() {
            let next_prog = step_progress.saturating_add(25);
            *step_progress = next_prog;

            for id in &running_ids {
                if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                    if c.is_loop_container() {
                        let mut inner_prog = next_prog.min(75);
                        if Self::tick_custom_dag(
                            &mut c.inner_cards,
                            &mut c.inner_edges,
                            &mut inner_prog,
                        ) {
                            let done = c
                                .inner_cards
                                .iter()
                                .filter(|ic| matches!(ic.status, CardStatus::Complete))
                                .count();
                            let total = c.inner_cards.len().max(1);
                            let pct = ((done * 100) / total).clamp(25, 95) as u8;
                            c.status = CardStatus::Running { progress: pct };
                            continue;
                        }
                    }
                    c.status = CardStatus::Running { progress: next_prog };
                }
            }

            if *step_progress >= 100 {
                for id in &running_ids {
                    let mut finished = false;
                    if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                        if !c.is_loop_container()
                            || c.inner_cards
                                .iter()
                                .all(|ic| matches!(ic.status, CardStatus::Complete))
                        {
                            c.status = CardStatus::Complete;
                            finished = true;
                        }
                    }
                    if finished {
                        for e in edges.iter_mut() {
                            if &e.from_id == id {
                                e.active = true;
                            }
                        }
                    }
                }
                *step_progress = 0;
            }
            return true;
        }

        let completed_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Complete))
            .map(|c| c.id.clone())
            .collect();

        let ready_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Pending))
            .filter(|c| {
                let incoming: Vec<&FlowEdge> =
                    edges.iter().filter(|e| e.to_id == c.id).collect();
                incoming.is_empty()
                    || incoming.iter().all(|e| completed_ids.contains(&e.from_id))
            })
            .map(|c| c.id.clone())
            .collect();

        if ready_ids.is_empty() {
            return false;
        }

        let has_parallel = ready_ids.iter().any(|id| {
            cards
                .iter()
                .find(|c| &c.id == id)
                .is_some_and(|c| c.execution_kind == ExecutionKind::Parallel)
        });

        let to_run: Vec<String> = if has_parallel {
            ready_ids
                .into_iter()
                .filter(|id| {
                    cards
                        .iter()
                        .find(|c| &c.id == id)
                        .is_some_and(|c| c.execution_kind == ExecutionKind::Parallel)
                })
                .collect()
        } else {
            vec![ready_ids[0].clone()]
        };

        *step_progress = 25;
        for id in &to_run {
            if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                c.status = CardStatus::Running { progress: 25 };
                if c.is_loop_container() {
                    for ic in &mut c.inner_cards {
                        ic.status = CardStatus::Pending;
                    }
                    for ie in &mut c.inner_edges {
                        ie.active = false;
                    }
                }
            }
        }
        true
    }
}
