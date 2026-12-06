use std::collections::{HashMap, VecDeque};

use super::super::card::FlowCard;
use super::super::edge::FlowEdge;
use super::super::engine::ZoomLevel;
use super::grid::{layout_cards_grid_indices, layout_dag_component_indices};
use super::scaling::{prepare_card_sizes, LayoutSpacing};

fn partition_components_and_singletons(
    cards: &[FlowCard],
    edges: &[FlowEdge],
) -> (Vec<Vec<usize>>, Vec<usize>) {
    let id_to_idx: HashMap<&str, usize> = cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];

    for edge in edges {
        if let (Some(&u), Some(&v)) = (
            id_to_idx.get(edge.from_id.as_str()),
            id_to_idx.get(edge.to_id.as_str()),
        ) {
            if u != v {
                adj[u].push(v);
                adj[v].push(u);
            }
        }
    }

    let mut visited = vec![false; cards.len()];
    let mut components = Vec::new();
    let mut singletons = Vec::new();

    for start in 0..cards.len() {
        if visited[start] {
            continue;
        }
        if adj[start].is_empty() {
            visited[start] = true;
            singletons.push(start);
            continue;
        }

        let mut queue = VecDeque::new();
        let mut comp = Vec::new();
        visited[start] = true;
        queue.push_back(start);

        while let Some(u) = queue.pop_front() {
            comp.push(u);
            for &v in &adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    queue.push_back(v);
                }
            }
        }
        comp.sort_unstable();
        components.push(comp);
    }

    (components, singletons)
}

#[allow(clippy::too_many_arguments)]
fn layout_graph_with_spacing(
    cards: &mut [FlowCard],
    edges: &[FlowEdge],
    origin_x: u16,
    origin_y: u16,
    available_width: u16,
    zoom: ZoomLevel,
    is_inner: bool,
    spacing: LayoutSpacing,
) -> u16 {
    prepare_card_sizes(cards, available_width, zoom);

    let (components, singletons) = partition_components_and_singletons(cards, edges);
    if components.is_empty() {
        return layout_cards_grid_indices(
            cards,
            &singletons,
            origin_x,
            origin_y,
            available_width,
            zoom,
            is_inner,
            spacing,
        );
    }

    let mut cur_y = origin_y;
    let mut max_bottom = origin_y;

    for (idx, comp) in components.iter().enumerate() {
        if idx > 0 {
            cur_y = max_bottom + spacing.tier_gap;
        }
        max_bottom = layout_dag_component_indices(
            cards,
            comp,
            edges,
            origin_x,
            cur_y,
            available_width,
            zoom,
            is_inner,
            spacing,
        );
    }

    if !singletons.is_empty() {
        let grid_y = max_bottom + spacing.v_gap;
        max_bottom = layout_cards_grid_indices(
            cards,
            &singletons,
            origin_x,
            grid_y,
            available_width,
            zoom,
            is_inner,
            spacing,
        );
    }

    max_bottom
}

/// Arranges cards within optional viewport height budget, compacting spacing when overflowing vertically.
#[allow(clippy::too_many_arguments)]
pub fn layout_graph_with_fit(
    cards: &mut [FlowCard],
    edges: &[FlowEdge],
    origin_x: u16,
    origin_y: u16,
    available_width: u16,
    available_height: Option<u16>,
    zoom: ZoomLevel,
    is_inner: bool,
) {
    if cards.is_empty() {
        return;
    }

    let (cw, _) = zoom.dimensions();
    let normal = LayoutSpacing::normal(zoom, cw, is_inner);
    let normal_bottom = layout_graph_with_spacing(
        cards,
        edges,
        origin_x,
        origin_y,
        available_width,
        zoom,
        is_inner,
        normal,
    );

    if let Some(max_h) = available_height {
        if normal_bottom > origin_y + max_h {
            let compact = LayoutSpacing::compact(cw, is_inner);
            layout_graph_with_spacing(
                cards,
                edges,
                origin_x,
                origin_y,
                available_width,
                zoom,
                is_inner,
                compact,
            );
        }
    }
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
    layout_graph_with_fit(
        cards,
        edges,
        origin_x,
        origin_y,
        available_width,
        None,
        zoom,
        is_inner,
    );
}
