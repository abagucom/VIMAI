use std::collections::{HashMap, HashSet};

use super::super::edge::{FlowEdge, LinkSessionMode};
use super::super::loop_container::has_directed_path_in;
use super::types::{CanvasAction, LinkCandidate};
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn has_directed_path(&self, start_id: &str, target_id: &str) -> bool {
        if let Some((_, edges)) = self.scope_cards_and_edges(start_id) {
            has_directed_path_in(edges, start_id, target_id)
        } else {
            false
        }
    }

    pub fn would_create_cycle(&self, from_id: &str, to_id: &str) -> bool {
        if from_id == to_id {
            return true;
        }
        let Some((cards, edges)) = self.scope_cards_and_edges(from_id) else {
            return true;
        };
        if !cards.iter().any(|c| c.id == to_id) {
            return true;
        }
        has_directed_path_in(edges, to_id, from_id)
    }

    pub fn card_display_numbers(&self) -> HashMap<String, usize> {
        let flat = self.all_cards_flat();
        let mut numbers = HashMap::with_capacity(flat.len());
        let mut used = HashSet::with_capacity(flat.len());

        for card in &flat {
            if let Some(n) = card
                .id
                .strip_prefix("custom_")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&n| n > 0 && !used.contains(&n))
            {
                numbers.insert(card.id.clone(), n);
                used.insert(n);
            }
        }

        let mut next_fallback = 1usize;
        for card in &flat {
            if !numbers.contains_key(&card.id) {
                while used.contains(&next_fallback) {
                    next_fallback += 1;
                }
                numbers.insert(card.id.clone(), next_fallback);
                used.insert(next_fallback);
                next_fallback += 1;
            }
        }

        numbers
    }

    pub fn valid_link_candidates(&self, from_id: &str) -> Vec<LinkCandidate> {
        let numbers = self.card_display_numbers();
        let Some((cards, edges)) = self.scope_cards_and_edges(from_id) else {
            return Vec::new();
        };
        cards
            .iter()
            .filter(|c| {
                c.id != from_id
                    && !has_directed_path_in(edges, &c.id, from_id)
                    && !edges
                        .iter()
                        .any(|e| e.from_id == from_id && e.to_id == c.id)
            })
            .map(|c| LinkCandidate {
                number: numbers.get(&c.id).copied().unwrap_or(0),
                card_id: c.id.clone(),
                title: c.title.clone(),
            })
            .collect()
    }

    pub fn is_card_shared_session(&self, card_id: &str) -> bool {
        self.scope_cards_and_edges(card_id).is_some_and(|(_, edges)| {
            edges
                .iter()
                .any(|e| e.to_id == card_id && e.session_mode == LinkSessionMode::Continue)
        })
    }

    pub fn incoming_link_session_summary(&self, card_id: &str) -> Option<&'static str> {
        let (_, edges) = self.scope_cards_and_edges(card_id)?;
        let mut has_new = false;
        let mut has_continue = false;
        for edge in edges {
            if edge.to_id == card_id {
                match edge.session_mode {
                    LinkSessionMode::New => has_new = true,
                    LinkSessionMode::Continue => has_continue = true,
                }
            }
        }
        match (has_new, has_continue) {
            (true, false) => Some("New Session"),
            (false, true) => Some("Continue Session"),
            (true, true) => Some("New + Continue Session"),
            (false, false) => None,
        }
    }

    pub(super) fn link_rejected_action(
        &self,
        from_id: &str,
        to_id: &str,
        target_label: &str,
    ) -> CanvasAction {
        let same_scope = self
            .scope_cards_and_edges(from_id)
            .map(|(cards, _)| cards.iter().any(|c| c.id == to_id))
            .unwrap_or(false);
        if !same_scope && from_id != to_id {
            CanvasAction::StatusMessage(format!(
                "Cannot link [{}] ──► [{}]: cannot link across Loop boundary",
                from_id, target_label
            ))
        } else {
            CanvasAction::StatusMessage(format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, target_label
            ))
        }
    }

    pub(super) fn try_link_action_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        target_label: &str,
        session_mode: LinkSessionMode,
    ) -> CanvasAction {
        if self
            .connect_with_session(from_id, to_id, session_mode)
            .is_some()
        {
            CanvasAction::StatusMessage(format!(
                "Linked [{}] ──► [{}] ({})",
                from_id,
                target_label,
                session_mode.label()
            ))
        } else {
            self.link_rejected_action(from_id, to_id, target_label)
        }
    }

    pub fn connect_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        session_mode: LinkSessionMode,
    ) -> Option<String> {
        if self.would_create_cycle(from_id, to_id) {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        {
            let (_, edges) = self.scope_cards_and_edges_mut(from_id)?;
            if let Some(existing) = edges
                .iter_mut()
                .find(|e| e.from_id == from_id && e.to_id == to_id)
            {
                existing.session_mode = session_mode;
            } else {
                edges.push(FlowEdge::new_with_session(
                    eid.clone(),
                    from_id,
                    to_id,
                    session_mode,
                ));
            }
        }
        self.finalize_graph_change();
        Some(eid)
    }

    pub fn connect(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        if self.would_create_cycle(from_id, to_id) {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        {
            let (_, edges) = self.scope_cards_and_edges_mut(from_id)?;
            if !edges.iter().any(|e| e.from_id == from_id && e.to_id == to_id) {
                edges.push(FlowEdge::new(eid.clone(), from_id, to_id));
            }
        }
        self.finalize_graph_change();
        Some(eid)
    }

    pub fn link(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn disconnect_outgoing(&mut self, card_id: &str) -> bool {
        let removed = {
            let Some((_, edges)) = self.scope_cards_and_edges_mut(card_id) else {
                return false;
            };
            let before_count = edges.len();
            edges.retain(|e| e.from_id != card_id);
            edges.len() < before_count
        };

        if removed {
            self.finalize_graph_change();
        }
        removed
    }

    pub fn unlink_outgoing(&mut self, card_id: &str) -> bool {
        self.disconnect_outgoing(card_id)
    }

    pub fn disconnect_card(&mut self, card_id: &str) -> bool {
        self.disconnect_outgoing(card_id)
    }

    pub fn disconnect_all(&mut self) {
        if !self.edges.is_empty() {
            self.edges.clear();
            self.finalize_graph_change();
        }
    }

    pub fn unlink_all(&mut self) {
        self.disconnect_all();
    }

    pub fn disconnect_selected(&mut self) -> Option<(String, bool)> {
        if let Some(sel_id) = self.selected_card_id.clone() {
            let title = self
                .get_card(&sel_id)
                .map(|c| c.title.clone())
                .unwrap_or_else(|| sel_id.clone());
            let removed = self.disconnect_outgoing(&sel_id);
            Some((title, removed))
        } else {
            None
        }
    }

    pub fn unlink_selected(&mut self) -> Option<(String, bool)> {
        self.disconnect_selected()
    }
}
