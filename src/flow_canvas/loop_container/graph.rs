use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use super::super::card::{ExecutionKind, FlowCard};
use super::super::edge::FlowEdge;

/// Migrates legacy default titles (`Node N`, `Card N`, `Task N`, `If N`, `Loop N`) to match each card's kind.
pub fn normalize_legacy_default_titles(cards: &mut [FlowCard]) {
    for card in cards.iter_mut() {
        card.normalize_legacy_title();
        if !card.inner_cards.is_empty() {
            normalize_legacy_default_titles(&mut card.inner_cards);
        }
    }
}

pub fn find_card<'a>(cards: &'a [FlowCard], id: &str) -> Option<&'a FlowCard> {
    for card in cards {
        if card.id == id {
            return Some(card);
        }
        if let Some(found) = find_card(&card.inner_cards, id) {
            return Some(found);
        }
    }
    None
}

pub fn find_card_mut<'a>(cards: &'a mut [FlowCard], id: &str) -> Option<&'a mut FlowCard> {
    for card in cards {
        if card.id == id {
            return Some(card);
        }
        if let Some(found) = find_card_mut(&mut card.inner_cards, id) {
            return Some(found);
        }
    }
    None
}

pub fn card_exists_recursive(cards: &[FlowCard], id: &str) -> bool {
    find_card(cards, id).is_some()
}

/// Returns the ID of the immediate parent Loop container owning `id`, or `None` if `id` is top-level.
pub fn find_parent_loop_id(cards: &[FlowCard], id: &str) -> Option<String> {
    for card in cards {
        if card.inner_cards.iter().any(|c| c.id == id) {
            return Some(card.id.clone());
        }
        if let Some(nested_parent) = find_parent_loop_id(&card.inner_cards, id) {
            return Some(nested_parent);
        }
    }
    None
}

/// Collects all cards in depth-first visual order (parent Loop container before its inner cards).
pub fn collect_all_cards_flat<'a>(cards: &'a [FlowCard], out: &mut Vec<&'a FlowCard>) {
    for card in cards {
        out.push(card);
        if card.is_loop_container() {
            collect_all_cards_flat(&card.inner_cards, out);
        }
    }
}

/// Collects visible cards in depth-first visual order, skipping inner cards inside collapsed Loops.
pub fn collect_visible_cards_flat<'a>(cards: &'a [FlowCard], out: &mut Vec<&'a FlowCard>) {
    for card in cards {
        out.push(card);
        if card.is_expanded_loop() {
            collect_visible_cards_flat(&card.inner_cards, out);
        }
    }
}

pub fn topological_order_for(
    cards: &[FlowCard],
    edges: &[FlowEdge],
) -> (Vec<String>, HashMap<String, usize>) {
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();

    for card in cards {
        in_degree.insert(card.id.clone(), 0);
        adj.insert(card.id.clone(), Vec::new());
    }

    for edge in edges {
        if edge.from_id == edge.to_id {
            continue;
        }
        if in_degree.contains_key(&edge.to_id) && adj.contains_key(&edge.from_id) {
            *in_degree.entry(edge.to_id.clone()).or_insert(0) += 1;
            adj.entry(edge.from_id.clone())
                .or_default()
                .push(edge.to_id.clone());
        }
    }

    let mut layer_map: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut order: Vec<String> = Vec::with_capacity(cards.len());

    for card in cards {
        if in_degree.get(&card.id).copied().unwrap_or(0) == 0 {
            layer_map.insert(card.id.clone(), 0);
            queue.push_back(card.id.clone());
            visited.insert(card.id.clone());
        }
    }

    while visited.len() < cards.len() || !queue.is_empty() {
        if queue.is_empty() {
            if let Some(seed) = cards.iter().find(|c| !visited.contains(&c.id)) {
                layer_map.entry(seed.id.clone()).or_insert(0);
                visited.insert(seed.id.clone());
                queue.push_back(seed.id.clone());
            } else {
                break;
            }
        }

        while let Some(u) = queue.pop_front() {
            order.push(u.clone());
            let current_layer = *layer_map.get(&u).unwrap_or(&0);
            if let Some(neighbors) = adj.get(&u) {
                for v in neighbors {
                    if visited.contains(v) {
                        continue;
                    }
                    let next_layer = current_layer + 1;
                    let existing = layer_map.get(v).copied().unwrap_or(0);
                    if next_layer > existing {
                        layer_map.insert(v.clone(), next_layer);
                    }
                    if let Some(deg) = in_degree.get_mut(v) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            visited.insert(v.clone());
                            queue.push_back(v.clone());
                        }
                    }
                }
            }
        }
    }

    for card in cards {
        if !layer_map.contains_key(&card.id) {
            layer_map.insert(card.id.clone(), 0);
            order.push(card.id.clone());
        }
    }

    (order, layer_map)
}

pub fn has_directed_path_in(edges: &[FlowEdge], start_id: &str, target_id: &str) -> bool {
    if start_id == target_id {
        return true;
    }
    let mut visited: HashSet<&str> = HashSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    visited.insert(start_id);
    queue.push_back(start_id);

    while let Some(curr) = queue.pop_front() {
        for edge in edges {
            if edge.from_id == curr {
                if edge.to_id == target_id {
                    return true;
                }
                if visited.insert(edge.to_id.as_str()) {
                    queue.push_back(edge.to_id.as_str());
                }
            }
        }
    }
    false
}

pub fn auto_update_execution_kinds_in(cards: &mut [FlowCard], edges: &mut [FlowEdge]) {
    let mut parents_map: HashMap<String, BTreeSet<String>> = HashMap::new();
    for card in cards.iter() {
        parents_map.insert(card.id.clone(), BTreeSet::new());
    }
    for edge in edges.iter() {
        if let Some(parents) = parents_map.get_mut(&edge.to_id) {
            parents.insert(edge.from_id.clone());
        }
    }

    let mut new_kinds: HashMap<String, ExecutionKind> = HashMap::new();
    for card in cards.iter() {
        let parents = parents_map.get(&card.id).cloned().unwrap_or_default();
        if parents.is_empty() {
            new_kinds.insert(card.id.clone(), ExecutionKind::Parallel);
        } else {
            let has_same_parents_sibling = cards.iter().any(|other| {
                other.id != card.id
                    && parents_map
                        .get(&other.id)
                        .is_some_and(|op| !op.is_empty() && op == &parents)
            });
            let kind = if has_same_parents_sibling {
                ExecutionKind::Parallel
            } else {
                ExecutionKind::Sequential
            };
            new_kinds.insert(card.id.clone(), kind);
        }
    }

    for card in cards.iter_mut() {
        if let Some(&kind) = new_kinds.get(&card.id) {
            card.execution_kind = kind;
            card.subtitle = card.card_kind.badge().to_string();
        }
        if !card.inner_cards.is_empty() {
            auto_update_execution_kinds_in(&mut card.inner_cards, &mut card.inner_edges);
        }
    }

    for edge in edges.iter_mut() {
        if let Some(&target_kind) = new_kinds.get(&edge.to_id) {
            edge.kind = target_kind;
        }
    }
}

/// Drops invalid or cyclic edges in a graph and recursively inside any Loop containers.
pub fn sanitize_edges_recursive(cards: &mut [FlowCard], edges: &mut Vec<FlowEdge>) {
    let raw_edges = std::mem::take(edges);
    for edge in raw_edges {
        let from_exists = cards.iter().any(|c| c.id == edge.from_id);
        let to_exists = cards.iter().any(|c| c.id == edge.to_id);
        let duplicate = edges
            .iter()
            .any(|e| e.from_id == edge.from_id && e.to_id == edge.to_id);
        let cyclic = edge.from_id == edge.to_id
            || has_directed_path_in(edges, &edge.to_id, &edge.from_id);
        if from_exists && to_exists && !duplicate && !cyclic {
            edges.push(edge);
        }
    }

    for card in cards.iter_mut() {
        if !card.inner_cards.is_empty() {
            sanitize_edges_recursive(&mut card.inner_cards, &mut card.inner_edges);
        }
    }
}
