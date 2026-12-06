use crossterm::event::KeyCode;

use super::super::card::{CardKind, FlowCard};
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    /// Returns a screen-reader-friendly summary of the selected card, including position and state.
    pub fn selected_card_accessible_description(&self) -> Option<String> {
        let sel_id = self.selected_card_id.as_deref()?;
        let visible = self.visible_cards_flat();
        let total = visible.len();
        let pos = visible.iter().position(|c| c.id == sel_id).unwrap_or(0);
        let card = self.get_card(sel_id)?;
        let (badge, _) = card.badge();
        let status_desc = if badge.is_empty() {
            "Pending"
        } else {
            badge.trim_matches(|c| c == '[' || c == ']')
        };
        let loop_desc = if card.card_kind == CardKind::Loop {
            if card.is_collapsed {
                format!(", Collapsed ({} inner)", card.inner_cards.len())
            } else {
                format!(", Expanded ({} inner)", card.inner_cards.len())
            }
        } else if let Some(pid) = self.parent_loop_id_of(&card.id) {
            let ptitle = self
                .get_card(&pid)
                .map(|c| c.title.as_str())
                .unwrap_or(pid.as_str());
            format!(", Inside Loop {}", ptitle)
        } else {
            String::new()
        };
        Some(format!(
            "Card {} of {}: {}, {}, {}{}",
            pos + 1,
            total.max(1),
            card.title,
            card.card_kind.label(),
            status_desc,
            loop_desc
        ))
    }

    pub fn select_next_card(&mut self) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            return;
        }
        let next_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| flat.iter().position(|c| &c.id == id))
        {
            Some(cur_idx) => (cur_idx + 1) % flat.len(),
            None => 0,
        };
        self.selected_card_id = Some(flat[next_idx].id.clone());
        self.ensure_selected_visible();
    }

    pub fn select_prev_card(&mut self) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            return;
        }
        let prev_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| flat.iter().position(|c| &c.id == id))
        {
            Some(0) | None => flat.len() - 1,
            Some(cur_idx) => cur_idx - 1,
        };
        self.selected_card_id = Some(flat[prev_idx].id.clone());
        self.ensure_selected_visible();
    }

    fn select_card_in_direction_inner(&mut self, code: KeyCode) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            self.selected_card_id = None;
            return;
        }
        let Some(cur_id) = self.selected_card_id.clone() else {
            self.selected_card_id = match code {
                KeyCode::Left | KeyCode::Up => flat.last().map(|c| c.id.clone()),
                _ => flat.first().map(|c| c.id.clone()),
            };
            return;
        };
        let Some(cur) = self.get_card(&cur_id) else {
            self.selected_card_id = flat.first().map(|c| c.id.clone());
            return;
        };

        // Pressing Down on an expanded Loop container enters its first inner card.
        if code == KeyCode::Down && cur.is_expanded_loop() {
            if let Some(first_inner) = cur.inner_cards.first() {
                self.selected_card_id = Some(first_inner.id.clone());
                return;
            }
        }

        let Some((scope_cards, _)) = self.scope_cards_and_edges(&cur_id) else {
            return;
        };

        let anchor = |card: &FlowCard| -> (i32, i32) {
            (
                card.x as i32 + (card.width as i32) / 2,
                card.y as i32 + (card.height as i32) / 2,
            )
        };

        let (cur_cx, cur_cy) = anchor(cur);

        let best = scope_cards
            .iter()
            .filter(|c| c.id != cur_id)
            .filter_map(|c| {
                let (cx, cy) = anchor(c);
                let dx = (cx - cur_cx).abs();
                let dy = (cy - cur_cy).abs();
                let score = match code {
                    KeyCode::Right if cx > cur_cx => (dy * 4 + dx, dx, dy),
                    KeyCode::Left if cx < cur_cx => (dy * 4 + dx, dx, dy),
                    KeyCode::Down if cy > cur_cy => (dx + dy * 2, dy, dx),
                    KeyCode::Up if cy < cur_cy => (dx + dy * 2, dy, dx),
                    _ => return None,
                };
                Some((score, c.id.clone()))
            })
            .min_by_key(|(score, _)| *score);

        if let Some((_, target_id)) = best {
            self.selected_card_id = Some(target_id);
        } else if code == KeyCode::Up {
            if let Some(parent_id) = self.parent_loop_id_of(&cur_id) {
                self.selected_card_id = Some(parent_id);
                return;
            }
            if let Some(idx) = scope_cards.iter().position(|c| c.id == cur_id) {
                let prev = if idx == 0 { scope_cards.len() - 1 } else { idx - 1 };
                self.selected_card_id = Some(scope_cards[prev].id.clone());
            }
        } else if let Some(idx) = scope_cards.iter().position(|c| c.id == cur_id) {
            let next = match code {
                KeyCode::Right | KeyCode::Down => (idx + 1) % scope_cards.len(),
                KeyCode::Left => if idx == 0 { scope_cards.len() - 1 } else { idx - 1 },
                _ => idx,
            };
            self.selected_card_id = Some(scope_cards[next].id.clone());
        }
    }

    pub fn select_card_in_direction(&mut self, code: KeyCode) {
        self.select_card_in_direction_inner(code);
        self.ensure_selected_visible();
    }
}
