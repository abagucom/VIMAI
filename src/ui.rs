use ratatui::{layout::Rect, prelude::Position};

pub(crate) fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

pub(crate) fn cursor_position_in_area(
    area: Rect,
    column: usize,
    row: usize,
    scroll: usize,
) -> Option<Position> {
    if area.width == 0 || area.height == 0 || row < scroll {
        return None;
    }

    let visible_row = row - scroll;
    if visible_row >= area.height as usize {
        return None;
    }

    let max_column = area.width.saturating_sub(1) as usize;
    Some(Position::new(
        area.x.saturating_add(column.min(max_column) as u16),
        area.y.saturating_add(visible_row as u16),
    ))
}

pub(crate) fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2));
    let popup_height = height.min(area.height.saturating_sub(2));
    let x = area.x + area.width.saturating_sub(popup_width) / 2;
    let y = area.y + area.height.saturating_sub(popup_height) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_point_respects_area_edges() {
        let area = Rect::new(5, 3, 4, 2);
        assert!(contains_point(area, 5, 3));
        assert!(contains_point(area, 8, 4));
        assert!(!contains_point(area, 9, 4));
        assert!(!contains_point(area, 8, 5));
    }

    #[test]
    fn cursor_position_in_area_clamps_columns() {
        let area = Rect::new(10, 4, 3, 3);
        let position = cursor_position_in_area(area, 99, 1, 0).expect("position should exist");
        assert_eq!(position, Position::new(12, 5));
    }

    #[test]
    fn centered_rect_keeps_requested_size_when_possible() {
        let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
        assert_eq!(rect, Rect::new(40, 15, 20, 10));
    }
}
