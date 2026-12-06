use super::super::card::FlowCard;
use super::super::engine::ZoomLevel;
use super::layout::layout_graph_in;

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

pub(super) fn translate_card_exact(card: &mut FlowCard, dx: i32, dy: i32, zoom: ZoomLevel) {
    let (sx, sy) = zoom.scale();
    card.x = (card.x as i32 + dx).max(0) as u16;
    card.y = (card.y as i32 + dy).max(0) as u16;
    card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
    card.base_y = ((card.y as f32 / sy).round() as u16).max(2);

    for inner in &mut card.inner_cards {
        translate_card_exact(inner, dx, dy, zoom);
    }
}

pub(super) fn loop_chrome(cw: u16, ch: u16) -> (u16, u16, u16) {
    let pad_x = if cw >= 14 { 2 } else { 1 };
    let pad_top = if ch >= 5 { 2 } else { 1 };
    let pad_bot = 1;
    (pad_x, pad_top, pad_bot)
}

#[derive(Clone, Copy)]
pub(super) struct LayoutSpacing {
    pub(super) col_gap: u16,
    pub(super) v_gap: u16,
    pub(super) tier_gap: u16,
}

impl LayoutSpacing {
    pub(super) fn normal(zoom: ZoomLevel, cw: u16, is_inner: bool) -> Self {
        let (sx, sy) = zoom.scale();
        if is_inner {
            Self {
                col_gap: cw + 8,
                v_gap: 1,
                tier_gap: 2,
            }
        } else {
            Self {
                col_gap: ((38.0 * sx).round() as u16).max(cw + 4),
                v_gap: ((2.0 * sy).round() as u16).max(1),
                tier_gap: ((3.0 * sy).round() as u16).max(2),
            }
        }
    }

    pub(super) fn compact(cw: u16, is_inner: bool) -> Self {
        Self {
            col_gap: cw + 4,
            v_gap: 1,
            tier_gap: if is_inner { 1 } else { 2 },
        }
    }
}

fn layout_expanded_loop_bounds(
    card: &mut FlowCard,
    available_width: u16,
    zoom: ZoomLevel,
    origin_x: u16,
    origin_y: u16,
) {
    let (cw, ch) = zoom.dimensions();
    let (pad_x, pad_top, pad_bot) = loop_chrome(cw, ch);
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
        translate_card_exact(
            inner,
            origin_x as i32 + pad_x as i32,
            origin_y as i32 + pad_top as i32,
            zoom,
        );
    }
}

pub(super) fn prepare_card_sizes(
    cards: &mut [FlowCard],
    available_width: u16,
    zoom: ZoomLevel,
) {
    let (cw, ch) = zoom.dimensions();
    for card in cards.iter_mut() {
        if card.is_expanded_loop() {
            layout_expanded_loop_bounds(card, available_width, zoom, 0, 0);
        } else {
            card.width = cw;
            card.height = ch;
        }
    }
}

pub(super) fn place_card_at(card: &mut FlowCard, target_x: u16, target_y: u16, zoom: ZoomLevel) {
    let (sx, sy) = zoom.scale();
    if card.is_expanded_loop() {
        for inner in &mut card.inner_cards {
            translate_card_exact(inner, target_x as i32, target_y as i32, zoom);
        }
    } else if !card.inner_cards.is_empty() {
        let dx = target_x as i32 - card.x as i32;
        let dy = target_y as i32 - card.y as i32;
        if dx != 0 || dy != 0 {
            for inner in &mut card.inner_cards {
                translate_card_exact(inner, dx, dy, zoom);
            }
        }
    }
    card.x = target_x;
    card.y = target_y;
    card.base_x = ((target_x as f32 / sx).round() as u16).max(1);
    card.base_y = ((target_y as f32 / sy).round() as u16).max(2);
}

/// Scales card dimensions and positions on zoom changes while keeping Loop boxes sized to their inner cards.
pub fn scale_cards_in(cards: &mut [FlowCard], zoom: ZoomLevel, available_width: u16) {
    let (cw, ch) = zoom.dimensions();
    let (sx, sy) = zoom.scale();

    for card in cards.iter_mut() {
        card.x = ((card.base_x as f32 * sx).round() as u16).max(1);
        card.y = ((card.base_y as f32 * sy).round() as u16).max(2);
        if card.is_expanded_loop() {
            let (lx, ly) = (card.x, card.y);
            layout_expanded_loop_bounds(card, available_width, zoom, lx, ly);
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
