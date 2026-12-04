use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use super::card::{CardKind, ExecutionKind, FlowCard};
use super::edge::FlowEdge;
use super::engine::ZoomLevel;

pub const LOOP_ADD_BTN: &str = "[+ Card]";

/// Returns `(x, y, width)` for the `[+ Card]` button on Row 1 of a Loop container, if visible.
pub fn loop_add_button_rect(card: &FlowCard) -> Option<(u16, u16, u16)> {
    if !card.is_loop_container() || card.width < 20 || card.height < 5 {
        return None;
    }
    let btn_w = LOOP_ADD_BTN.len() as u16;
    let bx = card.x + card.width.saturating_sub(2 + btn_w);
    let by = card.y + 1;
    Some((bx, by, btn_w))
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
                if other.id == card.id {
                    return false;
                }
                parents_map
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
        let cyclic = edge.from_id == edge.to_id || has_directed_path_in(edges, &edge.to_id, &edge.from_id);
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

pub fn translate_card_recursive(card: &mut FlowCard, dx: i32, dy: i32, zoom: ZoomLevel) {
    let (sx, sy) = zoom.scale();
    card.x = (card.x as i32 + dx).max(1) as u16;
    card.y = (card.y as i32 + dy).max(2) as u16;
    card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
    card.base_y = ((card.y as f32 / sy).round() as u16).max(2);

    for inner in &mut card.inner_cards {
        translate_card_recursive(inner, dx, dy, zoom);
    }
}

fn translate_card_exact(card: &mut FlowCard, dx: i32, dy: i32, zoom: ZoomLevel) {
    let (sx, sy) = zoom.scale();
    card.x = (card.x as i32 + dx).max(0) as u16;
    card.y = (card.y as i32 + dy).max(0) as u16;
    card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
    card.base_y = ((card.y as f32 / sy).round() as u16).max(2);

    for inner in &mut card.inner_cards {
        translate_card_exact(inner, dx, dy, zoom);
    }
}

fn loop_chrome(cw: u16, ch: u16) -> (u16, u16, u16) {
    let pad_x = if cw >= 14 { 2 } else { 1 };
    let pad_top = if ch >= 5 { 3 } else { 2 };
    let pad_bot = 1;
    (pad_x, pad_top, pad_bot)
}

/// Computes sizes of `cards` (laying out Loop inner graphs relative to `(0, 0)`) and arranges them.
pub fn layout_graph_in(
    cards: &mut [FlowCard],
    edges: &[FlowEdge],
    origin_x: u16,
    origin_y: u16,
    available_width: u16,
    zoom: ZoomLevel,
    is_inner: bool,
) {
    if cards.is_empty() {
        return;
    }

    let (sx, sy) = zoom.scale();
    let (cw, ch) = zoom.dimensions();
    let (pad_x, pad_top, pad_bot) = loop_chrome(cw, ch);

    // 1. Recursively compute dimensions of each card (Loop cards size around their inner DAG)
    for card in cards.iter_mut() {
        if card.card_kind == CardKind::Loop && !card.inner_cards.is_empty() {
            let inner_avail_w = available_width.saturating_sub(pad_x * 2 + 4).max(cw + 4);
            let inner_edges = card.inner_edges.clone();
            layout_graph_in(
                &mut card.inner_cards,
                &inner_edges,
                0,
                0,
                inner_avail_w,
                zoom,
                true,
            );
            let max_r = card
                .inner_cards
                .iter()
                .map(|c| c.x + c.width)
                .max()
                .unwrap_or(cw);
            let max_b = card
                .inner_cards
                .iter()
                .map(|c| c.y + c.height)
                .max()
                .unwrap_or(ch);
            card.width = (pad_x + max_r + pad_x).max(cw + pad_x * 2);
            card.height = (pad_top + max_b + pad_bot).max(ch + pad_top + pad_bot);
            for inner in &mut card.inner_cards {
                translate_card_exact(inner, pad_x as i32, pad_top as i32, zoom);
            }
        } else {
            card.width = cw;
            card.height = ch;
        }
    }

    let (base_col_gap, base_v_gap, base_inter_tier_gap) = if is_inner {
        (cw + 4, 1u16, 2u16)
    } else {
        let gap_x = ((38.0 * sx).round() as u16).max(cw + 4);
        let v_gap = ((2.0 * sy).round() as u16).max(1);
        let tier_gap = ((3.0 * sy).round() as u16).max(2);
        (gap_x, v_gap, tier_gap)
    };

    let min_x = if is_inner { 0 } else { 1 };
    let min_y = if is_inner { 0 } else { 2 };

    // 2. Grid layout when no edges connect cards in this graph
    if edges.is_empty() {
        let max_cols = if is_inner {
            ((available_width + 4) / (cw + 4)).clamp(1, 3) as usize
        } else {
            let eff = available_width.max(cw);
            ((eff + (base_col_gap.saturating_sub(cw))) / base_col_gap).clamp(1, 6) as usize
        };

        let mut cur_x = origin_x;
        let mut cur_y = origin_y;
        let mut row_max_h = 0u16;
        let mut col_in_row = 0usize;

        for card in cards.iter_mut() {
            let exceeds_w = col_in_row > 0
                && (col_in_row >= max_cols || cur_x + card.width > origin_x + available_width);
            if exceeds_w {
                cur_x = origin_x;
                cur_y += row_max_h + base_v_gap;
                row_max_h = 0;
                col_in_row = 0;
            }

            let target_x = cur_x.max(min_x);
            let target_y = cur_y.max(min_y);

            if card.card_kind == CardKind::Loop && !card.inner_cards.is_empty() {
                for inner in &mut card.inner_cards {
                    translate_card_exact(inner, target_x as i32, target_y as i32, zoom);
                }
            }

            card.x = target_x;
            card.y = target_y;
            card.base_x = ((target_x as f32 / sx).round() as u16).max(1);
            card.base_y = ((target_y as f32 / sy).round() as u16).max(2);

            let stride = (card.width + 4).max(base_col_gap);
            cur_x += stride;
            row_max_h = row_max_h.max(card.height);
            col_in_row += 1;
        }
        return;
    }

    // 3. Topological DAG layout
    let (_order, layer_map) = topological_order_for(cards, edges);
    let max_layer = layer_map.values().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
    for card in cards.iter() {
        let l = layer_map.get(&card.id).copied().unwrap_or(0);
        layers[l].push(card.id.clone());
    }

    let layer_widths: Vec<u16> = layers
        .iter()
        .map(|ids| {
            ids.iter()
                .filter_map(|id| cards.iter().find(|c| &c.id == id))
                .map(|c| c.width)
                .max()
                .unwrap_or(cw)
        })
        .collect();

    let max_cols_limit = if is_inner {
        3usize
    } else {
        let eff = available_width.max(cw);
        ((eff + (base_col_gap.saturating_sub(cw))) / base_col_gap).clamp(1, 6) as usize
    };

    // Partition layers into horizontal tiers without overflowing available_width
    let mut tiers: Vec<std::ops::Range<usize>> = Vec::new();
    let mut tier_start = 0usize;
    while tier_start < layers.len() {
        let mut tier_end = tier_start;
        let mut used_w = 0u16;
        while tier_end < layers.len() {
            let lw = layer_widths[tier_end];
            let count_in_tier = tier_end - tier_start;
            let stride = (lw + 4).max(base_col_gap);
            if count_in_tier > 0
                && (count_in_tier >= max_cols_limit || used_w + lw > available_width)
            {
                break;
            }
            used_w += stride;
            tier_end += 1;
        }
        if tier_end == tier_start {
            tier_end = tier_start + 1;
        }
        tiers.push(tier_start..tier_end);
        tier_start = tier_end;
    }

    let mut current_tier_y = origin_y;
    for tier_range in tiers {
        let tier_col_heights: Vec<u16> = tier_range
            .clone()
            .map(|l_idx| {
                let ids = &layers[l_idx];
                if ids.is_empty() {
                    return ch + base_v_gap;
                }
                let sum_h: u16 = ids
                    .iter()
                    .filter_map(|id| cards.iter().find(|c| &c.id == id))
                    .map(|c| c.height + base_v_gap)
                    .sum();
                sum_h
            })
            .collect();

        let max_tier_h = tier_col_heights.iter().copied().max().unwrap_or(ch + base_v_gap);
        let mut col_x = origin_x;

        for (offset, l_idx) in tier_range.enumerate() {
            let col_h = tier_col_heights[offset];
            let y_offset = (max_tier_h.saturating_sub(col_h)) / 2;
            let mut card_y = current_tier_y + y_offset;
            let col_stride = (layer_widths[l_idx] + 4).max(base_col_gap);

            for cid in &layers[l_idx] {
                if let Some(card) = cards.iter_mut().find(|c| &c.id == cid) {
                    let target_x = col_x.max(min_x);
                    let target_y = card_y.max(min_y);

                    if card.card_kind == CardKind::Loop && !card.inner_cards.is_empty() {
                        for inner in &mut card.inner_cards {
                            translate_card_exact(inner, target_x as i32, target_y as i32, zoom);
                        }
                    }

                    card.x = target_x;
                    card.y = target_y;
                    card.base_x = ((target_x as f32 / sx).round() as u16).max(1);
                    card.base_y = ((target_y as f32 / sy).round() as u16).max(2);
                    card_y += card.height + base_v_gap;
                }
            }
            col_x += col_stride;
        }

        current_tier_y += max_tier_h + base_inter_tier_gap;
    }
}

/// Scales card dimensions and positions on zoom changes while keeping Loop boxes sized to their inner cards.
pub fn scale_cards_in(cards: &mut [FlowCard], zoom: ZoomLevel, available_width: u16) {
    let (cw, ch) = zoom.dimensions();
    let (sx, sy) = zoom.scale();
    let (pad_x, pad_top, pad_bot) = loop_chrome(cw, ch);

    for card in cards.iter_mut() {
        card.x = ((card.base_x as f32 * sx).round() as u16).max(1);
        card.y = ((card.base_y as f32 * sy).round() as u16).max(2);
        if card.card_kind == CardKind::Loop && !card.inner_cards.is_empty() {
            let inner_avail_w = available_width.saturating_sub(pad_x * 2 + 4).max(cw + 4);
            let inner_edges = card.inner_edges.clone();
            layout_graph_in(
                &mut card.inner_cards,
                &inner_edges,
                0,
                0,
                inner_avail_w,
                zoom,
                true,
            );
            let max_r = card
                .inner_cards
                .iter()
                .map(|c| c.x + c.width)
                .max()
                .unwrap_or(cw);
            let max_b = card
                .inner_cards
                .iter()
                .map(|c| c.y + c.height)
                .max()
                .unwrap_or(ch);
            card.width = (pad_x + max_r + pad_x).max(cw + pad_x * 2);
            card.height = (pad_top + max_b + pad_bot).max(ch + pad_top + pad_bot);
            let lx = card.x as i32;
            let ly = card.y as i32;
            for inner in &mut card.inner_cards {
                translate_card_exact(inner, lx + pad_x as i32, ly + pad_top as i32, zoom);
            }
        } else {
            card.width = cw;
            card.height = ch;
        }
    }
}

/// Keeps dragged inner cards clamped inside their parent Loop container and grows container bounds if needed.
pub fn clamp_inner_card_to_loop(loop_card: &mut FlowCard, inner_id: &str, zoom: ZoomLevel) {
    let (cw, ch) = zoom.dimensions();
    let (pad_x, pad_top, pad_bot) = loop_chrome(cw, ch);
    let min_x = loop_card.x + pad_x;
    let min_y = loop_card.y + pad_top;

    if let Some(inner) = loop_card.inner_cards.iter_mut().find(|c| c.id == inner_id) {
        if inner.x < min_x {
            inner.x = min_x;
        }
        if inner.y < min_y {
            inner.y = min_y;
        }
    }

    let max_r = loop_card
        .inner_cards
        .iter()
        .map(|c| c.x + c.width)
        .max()
        .unwrap_or(min_x + cw);
    let max_b = loop_card
        .inner_cards
        .iter()
        .map(|c| c.y + c.height)
        .max()
        .unwrap_or(min_y + ch);

    loop_card.width = max_r.saturating_sub(loop_card.x) + pad_x;
    loop_card.height = max_b.saturating_sub(loop_card.y) + pad_bot;
}
