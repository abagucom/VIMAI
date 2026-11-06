use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::card::{CardStatus, FlowCard};
use super::edge::FlowEdge;
use super::engine::{AgentFlowCanvas, DragState};

#[derive(Clone)]
struct GridCell {
    ch: char,
    style: Style,
}

impl Default for GridCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: Style::default(),
        }
    }
}

pub fn render_canvas(canvas: &AgentFlowCanvas, area: Rect) -> Vec<Line<'static>> {
    let width = area.width as usize;
    let height = area.height as usize;
    if width < 10 || height < 6 {
        return vec![Line::from("Canvas area too small")];
    }

    let mut grid = vec![vec![GridCell::default(); width]; height];

    // 1. Subtle Background Grid pattern (authentic node canvas)
    for y in 2..(height.saturating_sub(2)) {
        for x in 0..width {
            if x % 6 == 0 && y % 3 == 0 {
                grid[y][x] = GridCell {
                    ch: '·',
                    style: Style::default().fg(Color::Rgb(60, 65, 80)),
                };
            }
        }
    }

    // 2. Render Wires (Edges)
    for edge in &canvas.edges {
        if let (Some(from_card), Some(to_card)) = (canvas.get_card(&edge.from_id), canvas.get_card(&edge.to_id)) {
            let (x1, y1) = from_card.output_port_pos();
            let (x2, y2) = to_card.input_port_pos();

            let path = FlowEdge::compute_wire_path(x1, y1, x2, y2);
            let wire_color = if edge.active {
                Color::LightCyan
            } else {
                Color::DarkGray
            };

            for (px, py, ch) in &path {
                let ux = *px as usize;
                let uy = *py as usize;
                if ux < width && uy < height {
                    grid[uy][ux] = GridCell {
                        ch: *ch,
                        style: Style::default().fg(wire_color),
                    };
                }
            }

            // Animated packet pulse along active wires
            if edge.active && !path.is_empty() {
                let pulse_idx = canvas.anim_tick % path.len();
                let (pulse_x, pulse_y, _) = path[pulse_idx];
                let ux = pulse_x as usize;
                let uy = pulse_y as usize;
                if ux < width && uy < height {
                    grid[uy][ux] = GridCell {
                        ch: '●',
                        style: Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    };
                }
            }
        }
    }

    // 3. Render Rubber-Band Wire if currently dragging a connection
    if let DragState::Connecting { from_id: _, start, current } = canvas.drag_state {
        let path = FlowEdge::compute_wire_path(start.0, start.1, current.0, current.1);
        for (px, py, ch) in path {
            let ux = px as usize;
            let uy = py as usize;
            if ux < width && uy < height {
                grid[uy][ux] = GridCell {
                    ch,
                    style: Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                };
            }
        }
    }

    // 4. Render Material Cards on top of the grid
    for card in &canvas.cards {
        render_material_card(card, canvas, &mut grid, width, height);
    }

    // 5. Render Top Controls Toolbar (Row 0)
    render_toolbar(canvas, &mut grid, width);

    // 6. Render Bottom Status / Inspector Panel
    render_bottom_panel(canvas, &mut grid, width, height);

    // Convert Grid to Ratatui Lines
    let mut lines = Vec::with_capacity(height);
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

fn stamp_string(
    grid: &mut [Vec<GridCell>],
    x: usize,
    y: usize,
    text: &str,
    style: Style,
    max_x: usize,
) {
    if y >= grid.len() {
        return;
    }
    let mut cur_x = x;
    for ch in text.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
        if cur_x + cw > max_x || cur_x >= grid[0].len() {
            break;
        }
        grid[y][cur_x] = GridCell { ch, style };
        for offset in 1..cw {
            if cur_x + offset < grid[0].len() {
                grid[y][cur_x + offset] = GridCell { ch: ' ', style };
            }
        }
        cur_x += cw;
    }
}

fn render_material_card(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
) {
    let is_selected = canvas.selected_card_id.as_deref() == Some(&card.id);
    let is_dragging = matches!(canvas.drag_state, DragState::Card { ref card_id, .. } if card_id == &card.id);

    let (_border_color, border_style) = if is_dragging {
        (Color::Magenta, Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD))
    } else if is_selected {
        (Color::Cyan, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
    } else {
        (Color::White, Style::default().fg(Color::DarkGray))
    };

    let cx = card.x as usize;
    let cy = card.y as usize;
    let cw = (card.width as usize).min(max_w.saturating_sub(cx));
    let ch = (card.height as usize).min(max_h.saturating_sub(cy));

    if cw < 8 || ch < 5 {
        return;
    }

    // Clear card interior with solid background
    let bg_style = Style::default().bg(Color::Reset);
    for row in 0..ch {
        let gy = cy + row;
        if gy < max_h {
            for col in 0..cw {
                let gx = cx + col;
                if gx < max_w {
                    grid[gy][gx] = GridCell { ch: ' ', style: bg_style };
                }
            }
        }
    }

    // Row 0: Header with rounded corners, Icon, Title, and Status Chip
    let (badge_text, badge_color) = card.status.badge();
    let badge_style = Style::default().fg(badge_color).add_modifier(Modifier::BOLD);

    let top_left = "╭─ ";
    let top_right = " ─╮";
    let title_text = format!("{} {}", card.icon, card.title);

    stamp_string(grid, cx, cy, top_left, border_style, cx + cw);
    let title_x = cx + top_left.width();
    stamp_string(
        grid,
        title_x,
        cy,
        &title_text,
        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        cx + cw,
    );

    let badge_x = (cx + cw).saturating_sub(badge_text.width() + top_right.width());
    if badge_x > title_x + title_text.width() + 1 {
        // Fill filler dashes between title and badge
        let dash_start = title_x + title_text.width() + 1;
        let dashes = "─".repeat(badge_x.saturating_sub(dash_start));
        stamp_string(grid, dash_start, cy, &dashes, border_style, cx + cw);
        stamp_string(grid, badge_x, cy, badge_text, badge_style, cx + cw);
        stamp_string(grid, cx + cw - top_right.width(), cy, top_right, border_style, cx + cw);
    } else {
        stamp_string(grid, cx + cw - 1, cy, "╮", border_style, cx + cw);
    }

    // Vertical Borders
    for row in 1..(ch - 1) {
        let gy = cy + row;
        if gy < max_h {
            grid[gy][cx] = GridCell { ch: '│', style: border_style };
            grid[gy][cx + cw - 1] = GridCell { ch: '│', style: border_style };
        }
    }

    // Row 1: Subtitle & Execution Kind Badge
    let gy1 = cy + 1;
    if gy1 < max_h {
        let sub_style = Style::default().fg(Color::Gray);
        stamp_string(grid, cx + 2, gy1, &card.subtitle, sub_style, cx + cw - 2);

        let kind_text = card.execution_kind.label();
        let kind_style = Style::default().fg(card.execution_kind.color()).add_modifier(Modifier::BOLD);
        let kx = (cx + cw - 2).saturating_sub(kind_text.width());
        if kx > cx + card.subtitle.width() + 3 {
            stamp_string(grid, kx, gy1, kind_text, kind_style, cx + cw - 1);
        }
    }

    // Row 2: Policy
    let gy2 = cy + 2;
    if gy2 < max_h {
        let pol_label = "Policy: ";
        stamp_string(grid, cx + 2, gy2, pol_label, Style::default().fg(Color::DarkGray), cx + cw - 1);
        stamp_string(
            grid,
            cx + 2 + pol_label.width(),
            gy2,
            &card.policy,
            Style::default().fg(Color::LightCyan),
            cx + cw - 2,
        );
    }

    // Row 3: Output summary / progress
    let gy3 = cy + 3;
    if gy3 < max_h {
        if let CardStatus::Running { progress } = card.status {
            let p_bar_len = cw.saturating_sub(18).max(6);
            let filled = (p_bar_len * progress as usize) / 100;
            let bar = format!("[{}{}] {}%", "█".repeat(filled), "░".repeat(p_bar_len.saturating_sub(filled)), progress);
            stamp_string(grid, cx + 2, gy3, "Run: ", Style::default().fg(Color::Yellow), cx + cw - 1);
            stamp_string(grid, cx + 7, gy3, &bar, Style::default().fg(Color::Green), cx + cw - 2);
        } else {
            let out_label = "Data: ";
            stamp_string(grid, cx + 2, gy3, out_label, Style::default().fg(Color::DarkGray), cx + cw - 1);
            stamp_string(
                grid,
                cx + 2 + out_label.width(),
                gy3,
                &card.summary,
                Style::default().fg(Color::Yellow),
                cx + cw - 2,
            );
        }
    }

    // Row 4: Connection Ports Row
    let gy4 = cy + 4;
    if gy4 < max_h {
        // Left input port pin
        let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
        grid[gy4][cx] = GridCell { ch: '●', style: in_style };
        stamp_string(grid, cx + 2, gy4, "(In)", Style::default().fg(Color::DarkGray), cx + cw - 1);

        // Right output port pin
        let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
        let out_label = "(Out)";
        stamp_string(grid, cx + cw - out_label.width() - 2, gy4, out_label, Style::default().fg(Color::DarkGray), cx + cw - 1);
        grid[gy4][cx + cw - 1] = GridCell { ch: '●', style: out_style };
    }

    // Row 5: Bottom rounded border
    let gy5 = cy + ch - 1;
    if gy5 < max_h {
        grid[gy5][cx] = GridCell { ch: '╰', style: border_style };
        for col in 1..(cw - 1) {
            grid[gy5][cx + col] = GridCell { ch: '─', style: border_style };
        }
        grid[gy5][cx + cw - 1] = GridCell { ch: '╯', style: border_style };
    }
}

fn render_toolbar(canvas: &AgentFlowCanvas, grid: &mut [Vec<GridCell>], max_w: usize) {
    let bar_y = 0;
    if bar_y >= grid.len() {
        return;
    }

    // Background bar
    let sep = "─".repeat(max_w);
    stamp_string(grid, 0, bar_y + 1, &sep, Style::default().fg(Color::DarkGray), max_w);

    let run_btn = if canvas.is_running {
        "[⏳ Running...]"
    } else {
        "[▶ Run Pipeline (r)]"
    };

    let actions = [
        (run_btn, Color::Green),
        ("[+ Add Card (n)]", Color::Cyan),
        ("[🔗 Connect (c)]", Color::Yellow),
        ("[🗑 Remove (x)]", Color::Red),
        ("[↺ Reset (R)]", Color::White),
        ("[✕ Editor Tab (Esc)]", Color::Gray),
    ];

    let mut cur_x = 2;
    for (text, color) in &actions {
        if cur_x + text.width() + 2 < max_w {
            stamp_string(
                grid,
                cur_x,
                bar_y,
                text,
                Style::default().fg(*color).add_modifier(Modifier::BOLD),
                max_w,
            );
            cur_x += text.width() + 2;
        }
    }
}

fn render_bottom_panel(canvas: &AgentFlowCanvas, grid: &mut [Vec<GridCell>], max_w: usize, max_h: usize) {
    if max_h < 4 {
        return;
    }
    let sep_y = max_h - 3;
    let info_y = max_h - 2;
    let hint_y = max_h - 1;

    let sep = "─".repeat(max_w);
    stamp_string(grid, 0, sep_y, &sep, Style::default().fg(Color::DarkGray), max_w);

    // Selected Card Inspector details
    if let Some(card) = canvas.selected_card() {
        let (badge, _color) = card.status.badge();
        let info = format!(
            "Card: [{}] {} • {} • {} • Policy: {}",
            card.id,
            card.title,
            card.execution_kind.label(),
            badge,
            card.policy
        );
        stamp_string(
            grid,
            2,
            info_y,
            &info,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else {
        let default_info = format!(
            "Agent Flow Pipeline • {} Cards • {} Wires • Mode: Parallel & Sequential DAG",
            canvas.cards.len(),
            canvas.edges.len()
        );
        stamp_string(
            grid,
            2,
            info_y,
            &default_info,
            Style::default().fg(Color::LightCyan),
            max_w - 2,
        );
    }

    // Keyboard Shortcuts Guide
    let hints = "Shortcuts: <Tab>: Cycle Cards | <Space>: Grab/Drop | <Arrows>: Move Card | <c>: Connect | <r>: Run | <x>: Delete | <Esc>: Editor";
    stamp_string(
        grid,
        2,
        hint_y,
        hints,
        Style::default().fg(Color::DarkGray),
        max_w - 2,
    );
}
