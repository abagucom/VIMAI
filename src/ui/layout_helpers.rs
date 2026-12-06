use crossterm::event::KeyCode;
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Cell in a 2D styled character buffer before collapsing runs into `Line` spans.
#[derive(Clone, Copy, Debug)]
pub struct GridCell {
    pub ch: char,
    pub style: Style,
}

impl Default for GridCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: Style::default(),
        }
    }
}

/// Stamps `text` horizontally onto `grid[y]` starting at `x`, stopping before `max_x`.
pub fn stamp_grid(
    grid: &mut [Vec<GridCell>],
    x: usize,
    y: usize,
    text: &str,
    style: Style,
    max_x: usize,
) {
    if y >= grid.len() || grid[y].is_empty() {
        return;
    }
    let row_len = grid[y].len();
    let mut cur_x = x;
    for ch in text.chars() {
        let cw = ch.width().unwrap_or(1);
        if cur_x + cw > max_x || cur_x >= row_len {
            break;
        }
        grid[y][cur_x] = GridCell { ch, style };
        for offset in 1..cw {
            if cur_x + offset < row_len {
                grid[y][cur_x + offset] = GridCell { ch: ' ', style };
            }
        }
        cur_x += cw;
    }
}

/// Converts a 2D `GridCell` buffer into run-length coalesced `ratatui::text::Line`s.
pub fn grid_to_lines(grid: Vec<Vec<GridCell>>) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(grid.len());
    for row in grid {
        let mut spans = Vec::new();
        let mut cur_text = String::new();
        let mut cur_style = Style::default();

        for cell in row {
            if cell.style == cur_style {
                cur_text.push(cell.ch);
            } else {
                if !cur_text.is_empty() {
                    spans.push(Span::styled(cur_text, cur_style));
                    cur_text = String::new();
                }
                cur_style = cell.style;
                cur_text.push(cell.ch);
            }
        }
        if !cur_text.is_empty() {
            spans.push(Span::styled(cur_text, cur_style));
        }
        lines.push(Line::from(spans));
    }
    lines
}

/// Computes word-wrapped toolbar item positions `(x, y, label, idx)` and separator row `y`.
pub fn layout_toolbar_buttons(
    prefix: &str,
    items: impl IntoIterator<Item = String>,
    max_w: u16,
    max_toolbar_rows: usize,
) -> (Vec<(u16, u16, String, usize)>, u16) {
    let prefix_w = prefix.width() as u16;
    let mut cur_y = 0u16;
    let mut cur_x = 2u16 + prefix_w;
    let mut out = Vec::new();
    let max_rows = max_toolbar_rows.max(1);

    for (idx, text) in items.into_iter().enumerate() {
        let item_w = text.as_str().width() as u16;
        if (cur_x as usize) + (item_w as usize) + 1 >= (max_w as usize) && cur_x > 2 {
            if (cur_y as usize) + 1 < max_rows {
                cur_y += 1;
                cur_x = 2;
            } else {
                break;
            }
        }
        out.push((cur_x, cur_y, text, idx));
        cur_x += item_w + 2;
    }

    (out, cur_y + 1)
}

pub fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

pub fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width);
    let popup_height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(popup_width)) / 2;
    let y = area.y + (area.height.saturating_sub(popup_height)) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

/// Computes the 0-based start offset so `selected` stays visible in a window of `max_visible`.
pub fn compute_scroll_window(selected: usize, total: usize, max_visible: usize) -> usize {
    if max_visible == 0 || total <= max_visible {
        return 0;
    }
    let clamped = selected.min(total - 1);
    let max_scroll = total - max_visible;
    clamped.saturating_sub(max_visible - 1).min(max_scroll)
}

/// Applies a signed scroll delta while clamping to `[0, max_scroll]`.
pub fn apply_scroll_delta(offset: usize, delta: i32, max_scroll: usize) -> usize {
    if delta < 0 {
        offset.saturating_sub((-delta) as usize)
    } else {
        (offset + delta as usize).min(max_scroll)
    }
}

/// Maps a pointer position along a scrollbar track `[track_start, track_start + track_len)` to `[0, max_scroll]`.
pub fn scroll_from_track_pos(
    pos: u16,
    track_start: u16,
    track_len: u16,
    max_scroll: u16,
) -> u16 {
    if track_len <= 1 || max_scroll == 0 {
        return 0;
    }
    let rel = pos.saturating_sub(track_start).min(track_len - 1) as f32;
    let max_rel = (track_len - 1) as f32;
    ((rel / max_rel) * (max_scroll as f32)).round() as u16
}

/// Strategy at the start/end boundaries when moving within a vertical list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListNavMode {
    Clamp,
    Wrap,
}

/// Computes the next list index for standard vertical navigation keys (`Up`/`Down`/`PageUp`/`PageDown`/`Home`/`End`).
pub fn navigate_list_index(
    selected: usize,
    count: usize,
    code: KeyCode,
    page_step: usize,
    mode: ListNavMode,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let step = page_step.max(1);
    let next = match code {
        KeyCode::Up => match mode {
            ListNavMode::Wrap => {
                if selected == 0 {
                    count - 1
                } else {
                    selected - 1
                }
            }
            ListNavMode::Clamp => selected.saturating_sub(1),
        },
        KeyCode::Down => match mode {
            ListNavMode::Wrap => (selected + 1) % count,
            ListNavMode::Clamp => (selected + 1).min(count - 1),
        },
        KeyCode::PageUp => selected.saturating_sub(step),
        KeyCode::PageDown => (selected + step).min(count - 1),
        KeyCode::Home => 0,
        KeyCode::End => count - 1,
        _ => return None,
    };
    Some(next)
}
