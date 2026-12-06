use crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::layout::{collect_leaf_ids, compute_layout_rects};

use super::super::types::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

fn pick_closest_pane(
    rects: &[(u32, Rect)],
    current_pane_id: u32,
    code: KeyCode,
) -> Option<u32> {
    let cur = rects.iter().find(|(id, _)| *id == current_pane_id)?.1;
    let cur_cx = cur.x as i32 + (cur.width as i32) / 2;
    let cur_cy = cur.y as i32 + (cur.height as i32) / 2;

    let mut candidates: Vec<(u32, i32, i32)> = rects
        .iter()
        .filter(|(id, _)| *id != current_pane_id)
        .filter_map(|&(id, r)| {
            let other_cx = r.x as i32 + (r.width as i32) / 2;
            let other_cy = r.y as i32 + (r.height as i32) / 2;
            match code {
                KeyCode::Down if r.y >= cur.y + cur.height || other_cy > cur_cy => Some((
                    id,
                    (r.y as i32 - (cur.y + cur.height) as i32).max(0),
                    (other_cx - cur_cx).abs(),
                )),
                KeyCode::Up if r.y + r.height <= cur.y || other_cy < cur_cy => Some((
                    id,
                    (cur.y as i32 - (r.y + r.height) as i32).max(0),
                    (other_cx - cur_cx).abs(),
                )),
                KeyCode::Right if r.x >= cur.x + cur.width || other_cx > cur_cx => Some((
                    id,
                    (r.x as i32 - (cur.x + cur.width) as i32).max(0),
                    (other_cy - cur_cy).abs(),
                )),
                KeyCode::Left if r.x + r.width <= cur.x || other_cx < cur_cx => Some((
                    id,
                    (cur.x as i32 - (r.x + r.width) as i32).max(0),
                    (other_cy - cur_cy).abs(),
                )),
                _ => None,
            }
        })
        .collect();

    candidates.sort_by_key(|&(_, d_primary, d_secondary)| (d_primary, d_secondary));
    candidates.first().map(|&(id, _, _)| id)
}

impl VimaiApp {
    #[allow(dead_code)]
    pub fn resolve_directional_target(
        &self,
        current_pane_id: u32,
        code: KeyCode,
    ) -> Option<String> {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, Rect::new(0, 0, 1000, 1000), &mut rects);

        if matches!(
            code,
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
        ) {
            if let Some(target_id) = pick_closest_pane(&rects, current_pane_id, code) {
                return Some(target_id.to_string());
            }
        }

        match code {
            KeyCode::Down | KeyCode::Right if current_pane_id == PRIMARY_PANE_ID => {
                if self.panes.contains_key(&SECONDARY_PANE_ID) {
                    Some(SECONDARY_PANE_ID.to_string())
                } else {
                    leaf_ids
                        .iter()
                        .find(|&&id| id != PRIMARY_PANE_ID)
                        .map(|id| id.to_string())
                }
            }
            KeyCode::Up if current_pane_id == SECONDARY_PANE_ID => {
                if self.panes.contains_key(&PRIMARY_PANE_ID) {
                    Some(PRIMARY_PANE_ID.to_string())
                } else {
                    leaf_ids.first().map(|id| id.to_string())
                }
            }
            KeyCode::Left => {
                if current_pane_id == SECONDARY_PANE_ID {
                    if self.panes.contains_key(&PRIMARY_PANE_ID) {
                        return Some(PRIMARY_PANE_ID.to_string());
                    } else if let Some(other) = leaf_ids.first() {
                        return Some(other.to_string());
                    }
                }
                if current_pane_id == PRIMARY_PANE_ID
                    || self
                        .panes
                        .get(&current_pane_id)
                        .is_some_and(|s| s.cursor_x == 0)
                {
                    Some("sidebar".to_string())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
