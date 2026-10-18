use ratatui::{
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

pub fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

pub fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2));
    let popup_height = height.min(area.height.saturating_sub(2));
    let x = area.x + area.width.saturating_sub(popup_width) / 2;
    let y = area.y + area.height.saturating_sub(popup_height) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

pub fn cursor_position_in_area(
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

pub fn vt100_color_to_ratatui(color: vt100::Color) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(index) => Some(match index {
            0 => Color::Black,
            1 => Color::Red,
            2 => Color::Green,
            3 => Color::Yellow,
            4 => Color::Blue,
            5 => Color::Magenta,
            6 => Color::Cyan,
            7 => Color::Gray,
            8 => Color::DarkGray,
            9 => Color::LightRed,
            10 => Color::LightGreen,
            11 => Color::LightYellow,
            12 => Color::LightBlue,
            13 => Color::LightMagenta,
            14 => Color::LightCyan,
            15 => Color::White,
            value => Color::Indexed(value),
        }),
        vt100::Color::Rgb(red, green, blue) => Some(Color::Rgb(red, green, blue)),
    }
}

pub fn vt100_cell_style(cell: &vt100::Cell) -> Style {
    let mut style = Style::default();
    let mut foreground = vt100_color_to_ratatui(cell.fgcolor());
    let mut background = vt100_color_to_ratatui(cell.bgcolor());

    if cell.inverse() {
        std::mem::swap(&mut foreground, &mut background);
    }

    if let Some(color) = foreground {
        style = style.fg(color);
    }
    if let Some(color) = background {
        style = style.bg(color);
    }
    if cell.bold() {
        style = style.add_modifier(Modifier::BOLD);
    }
    if cell.italic() {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if cell.underline() {
        style = style.add_modifier(Modifier::UNDERLINED);
    }

    style
}

pub fn render_screen_lines(screen: &vt100::Screen) -> Vec<Line<'static>> {
    let (rows, cols) = screen.size();
    let mut styled_rows = Vec::with_capacity(rows as usize);

    for row in 0..rows {
        let mut spans = Vec::new();
        let mut current_text = String::new();
        let mut current_style = Style::default();
        let mut has_style = false;

        for col in 0..cols {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }

            let contents = if cell.has_contents() {
                cell.contents()
            } else {
                " ".to_string()
            };
            let style = vt100_cell_style(cell);

            if !has_style {
                current_style = style;
                has_style = true;
                current_text.push_str(&contents);
            } else if current_style == style {
                current_text.push_str(&contents);
            } else {
                spans.push(Span::styled(current_text.clone(), current_style));
                current_text.clear();
                current_text.push_str(&contents);
                current_style = style;
            }
        }

        if !current_text.is_empty() {
            spans.push(Span::styled(current_text, current_style));
        }

        styled_rows.push(Line::from(spans));
    }

    styled_rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_point_test() {
        let area = Rect::new(5, 3, 4, 2);
        assert!(contains_point(area, 5, 3));
        assert!(contains_point(area, 8, 4));
        assert!(!contains_point(area, 9, 4));
        assert!(!contains_point(area, 8, 5));
    }

    #[test]
    fn centered_rect_test() {
        let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
        assert_eq!(rect, Rect::new(40, 15, 20, 10));
    }
}

