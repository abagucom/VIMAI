use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::card::{CardStatus, ExecutionKind, FlowCard};
use super::edge::FlowEdge;
use super::engine::{link_popup_geometry, link_popup_scroll_offset, AgentFlowCanvas, DragState};
use super::loop_container::{loop_add_button_rect, LOOP_ADD_BTN};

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
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

    let width = area.width as usize;
    let height = area.height as usize;
    if width < 10 || height < 6 {
        return vec![Line::from("Canvas area too small")];
    }

    let mut grid = vec![vec![GridCell::default(); width]; height];

    // 1. Subtle Background Grid pattern (authentic card canvas)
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

    if canvas.cards.is_empty() {
        let msg = "── Blank Canvas • Press <n> or click [+ Add Card] to create custom cards ──";
        let cx = (width.saturating_sub(msg.chars().count())) / 2;
        let cy = height / 2;
        stamp_string(
            &mut grid,
            cx,
            cy,
            msg,
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            width,
        );
    }

    // 2. Render Wires (Edges)
    for edge in &canvas.edges {
        render_edge_wire(edge, &canvas.cards, canvas.anim_tick, &mut grid, (0, 0, width, height));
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

    // 5. Render In-Box Cloned Process Flow Balls (Top line & Bottom line of active boxes)
    for card in &canvas.cards {
        render_in_box_flow_balls(card, &canvas.edges, canvas, &mut grid, width, height);
    }

    // 6. Render Top Controls Toolbar (Row 0)
    render_toolbar(canvas, &mut grid, width);

    // 7. Render Bottom Status / Inspector Panel
    render_bottom_panel(canvas, &mut grid, width, height);

    // 8. Render Link Target Popup Overlay if active
    if canvas.is_linking() {
        render_link_popup(canvas, &mut grid, width, height);
    }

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

    let status_color = card.border_color();
    let border_style = if is_dragging {
        Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)
    } else if is_selected {
        Style::default().fg(status_color).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(status_color)
    };

    let cx = card.x as usize;
    let cy = card.y as usize;
    let cw = (card.width as usize).min(max_w.saturating_sub(cx));
    let ch = (card.height as usize).min(max_h.saturating_sub(cy));

    if cw < 6 || ch < 3 {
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

    // Row 0: Header with rounded corners, Title (no icon), and Status Chip
    let (badge_text, badge_color) = card.badge();
    let badge_style = Style::default().fg(badge_color).add_modifier(Modifier::BOLD);

    let (top_left, top_right) = if is_selected {
        if cw >= 14 {
            ("┏━ ", " ━┓")
        } else {
            ("┏━", "━┓")
        }
    } else if cw >= 14 {
        ("╭─ ", " ─╮")
    } else {
        ("╭─", "─╮")
    };
    let is_renaming = canvas.renaming_card_id.as_deref() == Some(&card.id);
    let kind_badge = if is_renaming || cw < 14 {
        ""
    } else {
        card.card_kind.badge()
    };
    let base_title = if is_renaming {
        format!("[{}_]", canvas.rename_input)
    } else if cw < 14 {
        card.title.chars().take(cw.saturating_sub(4)).collect::<String>()
    } else {
        card.title.clone()
    };
    let suffix_text = if kind_badge.is_empty() {
        String::new()
    } else {
        format!(" {}", kind_badge)
    };
    let total_title_w = base_title.width() + suffix_text.width();

    stamp_string(grid, cx, cy, top_left, border_style, cx + cw);
    let title_x = cx + top_left.width();
    let title_style = if is_selected {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
    };
    if cw > 6 {
        stamp_string(
            grid,
            title_x,
            cy,
            &base_title,
            title_style,
            cx + cw.saturating_sub(1),
        );
        if !suffix_text.is_empty() {
            let suffix_style = match card.card_kind {
                crate::flow_canvas::CardKind::Condition => {
                    Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD)
                }
                crate::flow_canvas::CardKind::Loop => {
                    Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)
                }
                crate::flow_canvas::CardKind::Task => title_style,
            };
            stamp_string(
                grid,
                title_x + base_title.width(),
                cy,
                &suffix_text,
                suffix_style,
                cx + cw.saturating_sub(1),
            );
        }
    }

    let badge_x = (cx + cw).saturating_sub(badge_text.width() + top_right.width());
    let title_end_x = title_x + total_title_w;
    if !badge_text.is_empty() && cw >= 22 && badge_x > title_end_x + 1 {
        // Fill filler dashes between title and badge
        let dash_start = title_end_x + 1;
        let dash_char = if is_selected { "━" } else { "─" };
        let dashes = dash_char.repeat(badge_x.saturating_sub(dash_start));
        stamp_string(grid, dash_start, cy, &dashes, border_style, cx + cw);
        stamp_string(grid, badge_x, cy, badge_text, badge_style, cx + cw);
        stamp_string(grid, cx + cw - top_right.width(), cy, top_right, border_style, cx + cw);
    } else {
        let dash_start = title_end_x + 1;
        let end_char = if is_selected { "┓" } else { "╮" };
        let dash_char = if is_selected { "━" } else { "─" };
        if (cx + cw) > dash_start + 1 {
            let dashes = dash_char.repeat((cx + cw - 1).saturating_sub(dash_start));
            stamp_string(grid, dash_start, cy, &dashes, border_style, cx + cw);
        }
        stamp_string(grid, cx + cw - 1, cy, end_char, border_style, cx + cw);
    }

    // Vertical Borders
    let vert_char = if is_selected { '┃' } else { '│' };
    for row in 1..(ch - 1) {
        let gy = cy + row;
        if gy < max_h {
            grid[gy][cx] = GridCell { ch: vert_char, style: border_style };
            grid[gy][cx + cw - 1] = GridCell { ch: vert_char, style: border_style };
        }
    }

    if card.is_loop_container() && ch >= 6 {
        render_loop_container_body(card, canvas, grid, cx, cy, cw, ch, max_w, max_h);
    } else if ch == 3 {
        // Micro View (Zoom 10% - 30%: height 3)
        // Row 1 is the ports row with badge in between
        let gy1 = cy + 1;
        if gy1 < max_h {
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            grid[gy1][cx] = GridCell { ch: '●', style: in_style };

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            grid[gy1][cx + cw - 1] = GridCell { ch: '●', style: out_style };

            let mid_text = if cw >= 8 {
                card.payload_kind.badge().to_string()
            } else {
                String::new()
            };
            stamp_string(grid, cx + 1, gy1, &mid_text, Style::default().fg(Color::LightCyan), cx + cw - 1);
        }
    } else {
        // Row 1: Subtitle & Schedule Badge
        let gy1 = cy + 1;
        if gy1 < max_h {
            let sub_style = Style::default().fg(Color::Gray);
            let extra_sub = if matches!(card.subtitle.as_str(), "" | "[TASK]" | "[IF]" | "[LOOP]") {
                ""
            } else {
                card.subtitle.as_str()
            };
            let sub_text = if extra_sub.is_empty() {
                card.payload_kind.badge().to_string()
            } else {
                format!("{} {}", card.payload_kind.badge(), extra_sub)
            };
            stamp_string(grid, cx + 2, gy1, &sub_text, sub_style, cx + cw - 2);

            if let Some(ref sched) = card.schedule {
                let sched_text = format!("⏰ [{}]", sched);
                let sched_style = Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD);
                let sx = (cx + cw - 2).saturating_sub(sched_text.width());
                if sx > cx + sub_text.width() + 3 {
                    stamp_string(grid, sx, gy1, &sched_text, sched_style, cx + cw - 1);
                }
            }
        }

        if ch == 4 {
            // Compact View (Zoom Out: height 4)
            // Row 2 is ports row with summary in between
            let gy2 = cy + 2;
            if gy2 < max_h {
                let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
                grid[gy2][cx] = GridCell { ch: '●', style: in_style };

                let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
                grid[gy2][cx + cw - 1] = GridCell { ch: '●', style: out_style };

                stamp_string(grid, cx + 2, gy2, &card.summary, Style::default().fg(Color::Yellow), cx + cw - 2);
            }
        } else if ch <= 6 {
            // Normal View (100% Zoom: height 6)
            // Row 2: Policy / Prompt or inline editing
            let gy2 = cy + 2;
            if gy2 < max_h {
                if canvas.editing_card_id.as_deref() == Some(&card.id) {
                    let edit_str = format!("> [{}_]", canvas.edit_input);
                    stamp_string(
                        grid,
                        cx + 2,
                        gy2,
                        &edit_str,
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                        cx + cw - 2,
                    );
                } else {
                    let row2_text = if !card.prompt.is_empty() {
                        &card.prompt
                    } else {
                        &card.policy
                    };
                    if !row2_text.is_empty() {
                        stamp_string(
                            grid,
                            cx + 2,
                            gy2,
                            row2_text,
                            Style::default().fg(Color::LightCyan),
                            cx + cw - 2,
                        );
                    }
                }
            }

            // Row 3: Output summary / progress (clean, no dummy status text)
            let gy3 = cy + 3;
            if gy3 < max_h {
                if let CardStatus::Running { progress } = card.status {
                    let p_bar_len = cw.saturating_sub(12).max(6);
                    let filled = (p_bar_len * progress as usize) / 100;
                    let bar = format!("[{}{}] {}%", "█".repeat(filled), "░".repeat(p_bar_len.saturating_sub(filled)), progress);
                    stamp_string(grid, cx + 2, gy3, &bar, Style::default().fg(Color::Green), cx + cw - 2);
                } else if !card.summary.is_empty() {
                    stamp_string(
                        grid,
                        cx + 2,
                        gy3,
                        &card.summary,
                        Style::default().fg(Color::Yellow),
                        cx + cw - 2,
                    );
                }
            }

            // Row 4: Connection Ports Row (clean ● pins without "(In)" / "(Out)" labels)
            let gy4 = cy + 4;
            if gy4 < max_h {
                let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
                grid[gy4][cx] = GridCell { ch: '●', style: in_style };

                let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
                grid[gy4][cx + cw - 1] = GridCell { ch: '●', style: out_style };
            }
        } else {
        // Detailed View (Zoom In: height >= 7 or 8)
        let gy2 = cy + 2;
        if gy2 < max_h {
            let div = "─".repeat(cw.saturating_sub(2));
            stamp_string(grid, cx + 1, gy2, &div, Style::default().fg(Color::DarkGray), cx + cw - 1);
        }

        let gy3 = cy + 3;
        if gy3 < max_h {
            if canvas.editing_card_id.as_deref() == Some(&card.id) {
                let edit_str = format!("> [{}_]", canvas.edit_input);
                stamp_string(
                    grid,
                    cx + 2,
                    gy3,
                    &edit_str,
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    cx + cw - 2,
                );
            } else {
                stamp_string(
                    grid,
                    cx + 2,
                    gy3,
                    &card.policy,
                    Style::default().fg(Color::LightCyan),
                    cx + cw - 2,
                );
            }
        }

        let gy4 = cy + 4;
        if gy4 < max_h {
            stamp_string(
                grid,
                cx + 2,
                gy4,
                &card.summary,
                Style::default().fg(Color::Yellow),
                cx + cw - 2,
            );
        }

        let gy5 = cy + 5;
        if gy5 < max_h {
            if let CardStatus::Running { progress } = card.status {
                let p_bar_len = cw.saturating_sub(12).max(8);
                let filled = (p_bar_len * progress as usize) / 100;
                let bar = format!("[{}{}] {}%", "█".repeat(filled), "░".repeat(p_bar_len.saturating_sub(filled)), progress);
                stamp_string(grid, cx + 2, gy5, &bar, Style::default().fg(Color::Green), cx + cw - 2);
            } else if !card.summary.is_empty() {
                stamp_string(grid, cx + 2, gy5, &card.summary, Style::default().fg(Color::Yellow), cx + cw - 2);
            }
        }

        let gy6 = cy + 6;
        if gy6 < max_h {
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            grid[gy6][cx] = GridCell { ch: '●', style: in_style };

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            grid[gy6][cx + cw - 1] = GridCell { ch: '●', style: out_style };
        }
    }
    }

    // Bottom rounded border
    let gy_bottom = cy + ch - 1;
    if gy_bottom < max_h {
        let (bot_l, bot_r, bot_dash) = if is_selected {
            ('┗', '┛', '━')
        } else {
            ('╰', '╯', '─')
        };
        grid[gy_bottom][cx] = GridCell { ch: bot_l, style: border_style };
        for col in 1..(cw - 1) {
            grid[gy_bottom][cx + col] = GridCell { ch: bot_dash, style: border_style };
        }
        grid[gy_bottom][cx + cw - 1] = GridCell { ch: bot_r, style: border_style };
    }
}

fn render_edge_wire(
    edge: &FlowEdge,
    nodes: &[FlowCard],
    anim_tick: usize,
    grid: &mut [Vec<GridCell>],
    bounds: (usize, usize, usize, usize),
) {
    let Some(from_card) = nodes.iter().find(|c| c.id == edge.from_id) else {
        return;
    };
    let Some(to_card) = nodes.iter().find(|c| c.id == edge.to_id) else {
        return;
    };
    let (x1, y1) = from_card.output_port_pos();
    let (x2, y2) = to_card.input_port_pos();
    let path = FlowEdge::compute_wire_path(x1, y1, x2, y2);
    let wire_color = if edge.active {
        Color::Yellow
    } else if edge.kind == ExecutionKind::Parallel {
        Color::Cyan
    } else {
        Color::DarkGray
    };
    let (min_x, min_y, max_x, max_y) = bounds;

    for (px, py, ch) in &path {
        let ux = *px as usize;
        let uy = *py as usize;
        if ux >= min_x && ux < max_x && uy >= min_y && uy < max_y {
            grid[uy][ux] = GridCell {
                ch: *ch,
                style: Style::default().fg(wire_color),
            };
        }
    }

    if edge.active && !path.is_empty() {
        let pulse_idx = anim_tick % path.len();
        let (pulse_x, pulse_y, _) = path[pulse_idx];
        let ux = pulse_x as usize;
        let uy = pulse_y as usize;
        if ux >= min_x && ux < max_x && uy >= min_y && uy < max_y {
            grid[uy][ux] = GridCell {
                ch: '●',
                style: Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_loop_container_body(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    cx: usize,
    cy: usize,
    cw: usize,
    ch: usize,
    max_w: usize,
    max_h: usize,
) {
    // Row 1: Loop config/prompt + [+ Card] trigger
    let gy1 = cy + 1;
    let add_btn = loop_add_button_rect(card);
    if gy1 < max_h {
        let row1_limit = add_btn
            .map(|(bx, _, _)| (bx as usize).saturating_sub(1))
            .unwrap_or_else(|| cx + cw.saturating_sub(2))
            .min(cx + cw.saturating_sub(2));

        if canvas.editing_card_id.as_deref() == Some(&card.id) {
            let edit_str = format!("> [{}_]", canvas.edit_input);
            stamp_string(
                grid,
                cx + 2,
                gy1,
                &edit_str,
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                row1_limit,
            );
        } else {
            let cfg_text = if !card.prompt.is_empty() {
                card.prompt.as_str()
            } else {
                card.policy.as_str()
            };
            let row1_text = if cfg_text.is_empty() {
                format!("{} {} cards", card.payload_kind.badge(), card.inner_cards.len())
            } else {
                format!("{} {}", card.payload_kind.badge(), cfg_text)
            };
            stamp_string(
                grid,
                cx + 2,
                gy1,
                &row1_text,
                Style::default().fg(Color::LightCyan),
                row1_limit,
            );
        }

        if let Some((bx, by, _)) = add_btn {
            let uy = by as usize;
            if uy < max_h {
                stamp_string(
                    grid,
                    bx as usize,
                    uy,
                    LOOP_ADD_BTN,
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    cx + cw.saturating_sub(1),
                );
            }
        }
    }

    // Row 2: Divider with optional schedule or progress badge
    let gy2 = cy + 2;
    if gy2 < max_h && cw > 2 {
        let div = "─".repeat(cw - 2);
        stamp_string(grid, cx + 1, gy2, &div, Style::default().fg(Color::DarkGray), cx + cw - 1);
        if let CardStatus::Running { progress } = card.status {
            let p_text = format!(" {}% ", progress);
            let px = (cx + cw - 2).saturating_sub(p_text.width());
            if px > cx + 2 {
                stamp_string(grid, px, gy2, &p_text, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD), cx + cw - 1);
            }
        } else if let Some(ref sched) = card.schedule {
            let sched_text = format!(" ⏰ [{}] ", sched);
            let sx = (cx + cw - 2).saturating_sub(sched_text.width());
            if sx > cx + 2 {
                stamp_string(grid, sx, gy2, &sched_text, Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD), cx + cw - 1);
            }
        }
    }

    // Interior wires & inner cards clipped inside the Loop walls
    let inner_min_x = cx + 1;
    let inner_min_y = cy + 3;
    let inner_max_x = (cx + cw.saturating_sub(1)).min(max_w);
    let inner_max_y = (cy + ch.saturating_sub(1)).min(max_h);

    for edge in &card.inner_edges {
        render_edge_wire(
            edge,
            &card.inner_cards,
            canvas.anim_tick,
            grid,
            (inner_min_x, inner_min_y, inner_max_x, inner_max_y),
        );
    }

    for inner in &card.inner_cards {
        render_material_card(inner, canvas, grid, inner_max_x, inner_max_y);
    }

    // Outer container ● ports centered vertically on the Loop walls
    let port_y = card.output_port_pos().1 as usize;
    if port_y > cy && port_y < cy + ch.saturating_sub(1) && port_y < max_h {
        grid[port_y][cx] = GridCell {
            ch: '●',
            style: Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
        };
        grid[port_y][cx + cw - 1] = GridCell {
            ch: '●',
            style: Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        };
    }
}

fn render_in_box_flow_balls(
    card: &FlowCard,
    scope_edges: &[FlowEdge],
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
) {
    if card.is_loop_container() {
        for inner in &card.inner_cards {
            render_in_box_flow_balls(inner, &card.inner_edges, canvas, grid, max_w, max_h);
        }
    }

    let is_flowing = matches!(card.status, CardStatus::Running { .. })
        || scope_edges.iter().any(|e| e.active && e.to_id == card.id);

    if !is_flowing {
        return;
    }

    let cx = card.x as usize;
    let cy = card.y as usize;
    let cw = card.width as usize;
    let ch = card.height as usize;

    if cw < 6 || ch < 3 || cx >= max_w || cy >= max_h {
        return;
    }

    let top_y = cy;
    let bot_y = (cy + ch.saturating_sub(1)).min(max_h.saturating_sub(1));
    let port_y = (card.output_port_pos().1 as usize).min(max_h.saturating_sub(1));

    // Calculate simultaneous traversal progress across the box
    let span = cw + 2;
    let offset = canvas.anim_tick % span;

    let ball_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);

    if offset == 0 {
        // Step 1: The ball enters the input port and clones into two balls!
        if cx < max_w && port_y < max_h {
            grid[port_y][cx] = GridCell { ch: '●', style: ball_style };
        }
        if cx < max_w && top_y < max_h {
            if cx > 0 && unicode_width::UnicodeWidthChar::width(grid[top_y][cx - 1].ch).unwrap_or(1) > 1 {
                grid[top_y][cx - 1] = GridCell { ch: ' ', style: ball_style };
            }
            grid[top_y][cx] = GridCell { ch: '●', style: ball_style };
        }
        if cx < max_w && bot_y < max_h {
            grid[bot_y][cx] = GridCell { ch: '●', style: ball_style };
        }
    } else if offset < cw.saturating_sub(1) {
        // Step 2: One ball goes through the top line of the rectangle,
        // and simultaneously another ball goes through the bottom line of the rectangle!
        let bx = cx + offset;
        if bx < max_w && top_y < max_h {
            if bx > 0 && unicode_width::UnicodeWidthChar::width(grid[top_y][bx - 1].ch).unwrap_or(1) > 1 {
                grid[top_y][bx - 1] = GridCell { ch: ' ', style: ball_style };
            }
            grid[top_y][bx] = GridCell { ch: '●', style: ball_style };
        }
        if bx < max_w && bot_y < max_h {
            grid[bot_y][bx] = GridCell { ch: '●', style: ball_style };
        }
    } else {
        // Step 3: Both balls reach the right edge and converge into the output port!
        let ex = (cx + cw.saturating_sub(1)).min(max_w.saturating_sub(1));
        if ex < max_w && top_y < max_h {
            if ex > 0 && unicode_width::UnicodeWidthChar::width(grid[top_y][ex - 1].ch).unwrap_or(1) > 1 {
                grid[top_y][ex - 1] = GridCell { ch: ' ', style: ball_style };
            }
            grid[top_y][ex] = GridCell { ch: '●', style: ball_style };
        }
        if ex < max_w && bot_y < max_h {
            grid[bot_y][ex] = GridCell { ch: '●', style: ball_style };
        }
        if ex < max_w && port_y < max_h {
            grid[port_y][ex] = GridCell { ch: '●', style: ball_style };
        }
    }
}

fn render_toolbar(canvas: &AgentFlowCanvas, grid: &mut [Vec<GridCell>], max_w: usize) {
    if grid.is_empty() {
        return;
    }

    let run_btn = if canvas.is_running {
        "[Running Flow...]"
    } else {
        "[Run Flow (r)]"
    };

    let zoom_btn = format!("[{} (0)]", canvas.zoom_level.label());
    let (delete_flow_btn, delete_flow_color) = if canvas.cards.is_empty() {
        ("[Delete Flow]".to_string(), Color::Red)
    } else {
        ("[Delete Flow (disabled)]".to_string(), Color::DarkGray)
    };

    let actions = [
        (run_btn.to_string(), Color::Green),
        ("[Add Card (n)]".to_string(), Color::Cyan),
        ("[If (i)]".to_string(), Color::LightYellow),
        ("[Loop (f)]".to_string(), Color::LightGreen),
        ("[Zoom+ (+)]".to_string(), Color::LightMagenta),
        ("[Zoom- (-)]".to_string(), Color::LightMagenta),
        (zoom_btn, Color::White),
        ("[Rearrange (a)]".to_string(), Color::Cyan),
        (delete_flow_btn, delete_flow_color),
    ];

    let max_toolbar_rows = grid.len().saturating_sub(4).max(1);
    let top_prefix = "Flow Bar: ";
    let top_prefix_w = top_prefix.width();

    let mut cur_y = 0;
    let mut cur_x = 2 + top_prefix_w;
    let mut button_positions: Vec<(usize, usize, &str, Color)> = Vec::new();

    for (text, color) in &actions {
        let btn_w = text.width();
        if cur_x + btn_w + 1 >= max_w && cur_x > 2 {
            if cur_y + 1 < max_toolbar_rows {
                cur_y += 1;
                cur_x = 2;
            } else {
                break;
            }
        }
        button_positions.push((cur_x, cur_y, text, *color));
        cur_x += btn_w + 2;
    }

    let sep_y = cur_y + 1;

    // Draw Top Bar prefix
    stamp_string(
        grid,
        2,
        0,
        top_prefix,
        Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
        max_w,
    );

    // Draw buttons
    for (bx, by, text, color) in button_positions {
        stamp_string(
            grid,
            bx,
            by,
            text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
            max_w,
        );
    }

    // Draw separator line without overwriting cards
    if sep_y < grid.len() {
        let sep_style = Style::default().fg(Color::DarkGray);
        for x in 0..max_w.min(grid[sep_y].len()) {
            let in_card = canvas.cards.iter().any(|c| {
                let ux = x as u16;
                let uy = sep_y as u16;
                ux >= c.x && ux < c.x + c.width && uy >= c.y && uy < c.y + c.height
            });
            if !in_card && (grid[sep_y][x].ch == ' ' || grid[sep_y][x].ch == '·') {
                grid[sep_y][x] = GridCell { ch: '─', style: sep_style };
            }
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

    if canvas.is_renaming() {
        let rename_msg = format!("Renaming Card: [{}_] • Press <Enter> to save, <Esc> to cancel", canvas.rename_input);
        stamp_string(
            grid,
            2,
            info_y,
            &rename_msg,
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else if canvas.is_renaming_flow() {
        let rename_msg = format!("Renaming Flow: [{}_] • Press <Enter> to save, <Esc> to cancel", canvas.flow_rename_input);
        stamp_string(
            grid,
            2,
            info_y,
            &rename_msg,
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else if canvas.is_editing() {
        let edit_msg = format!("Editing Card Prompt & Files: [{}_] • <Enter>: Save • <Tab>: Choose / Add File • <Esc>: Cancel", canvas.edit_input);
        stamp_string(
            grid,
            2,
            info_y,
            &edit_msg,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else if canvas.is_linking() {
        let valid_nums: Vec<String> = canvas
            .link_candidates
            .iter()
            .map(|c| c.number.to_string())
            .collect();
        let link_msg = format!(
            "Linking Card: enter # [{}] (valid: {}) • <Enter>: Link • <↑/↓>: Select • <Esc>: Cancel",
            canvas.link_input,
            valid_nums.join(", "),
        );
        stamp_string(
            grid,
            2,
            info_y,
            &link_msg,
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else {
        let bottom_prefix = "Card Bar: ";
        stamp_string(grid, 2, info_y, bottom_prefix, Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD), max_w);

        let is_card_running = canvas.selected_card().map(|c| matches!(c.status, CardStatus::Running { .. })).unwrap_or(false);
        let run_card_label = if is_card_running { "Running Card..." } else { "Run Card (Enter)" };
        let run_card_color = if is_card_running { Color::Yellow } else { Color::Green };

        let mut bottom_actions = vec![
            ("Edit (e)", Color::LightYellow),
            ("Rename Card (F2)", Color::Green),
            ("Delete Card (x)", Color::Red),
            ("Kind (k)", Color::Yellow),
            ("Link (l)", Color::Yellow),
            ("Unlink (u)", Color::LightRed),
            (run_card_label, run_card_color),
        ];
        if canvas.selected_loop_target_id().is_some() {
            bottom_actions.push(("+ Inner (m)", Color::Cyan));
        }

        let mut bx = 2 + bottom_prefix.len();
        for (label, color) in &bottom_actions {
            let btn = format!("[{}] ", label);
            if bx + btn.len() < max_w {
                stamp_string(grid, bx, info_y, &btn, Style::default().fg(*color).add_modifier(Modifier::BOLD), max_w);
                bx += btn.len();
            }
        }
    }

    if let Some(card) = canvas.selected_card() {
        let (badge, _color) = card.badge();
        let prompt_desc = if !card.prompt.is_empty() {
            &card.prompt
        } else {
            &card.policy
        };
        let files_info = if !card.files.is_empty() {
            format!(" • 📁 Files: [{}]", card.files.join(", "))
        } else {
            String::new()
        };
        let cron_info = if let Some(ref sched) = card.schedule {
            format!(" • ⏰ Cron: [{}]", sched)
        } else {
            String::new()
        };
        let container_info = if card.is_loop_container() {
            format!(" • 🔁 {} inner", card.inner_cards.len())
        } else if let Some(parent_id) = canvas.parent_loop_id_of(&card.id) {
            let parent_title = canvas
                .get_card(&parent_id)
                .map(|c| c.title.as_str())
                .unwrap_or(parent_id.as_str());
            format!(" • Inside: [{}]", parent_title)
        } else {
            String::new()
        };
        let kind_suffix = if card.card_kind.badge().is_empty() {
            String::new()
        } else {
            format!(" {}", card.card_kind.badge())
        };
        let badge_sep = if !badge.is_empty() { " • " } else { "" };
        let card_info = format!(
            "Card: [{}] {}{} • {} • {}{}{}: {}{}{}{}",
            card.id,
            card.title,
            kind_suffix,
            card.payload_kind.badge(),
            badge,
            badge_sep,
            card.payload_kind.label(),
            prompt_desc,
            files_info,
            cron_info,
            container_info,
        );
        stamp_string(
            grid,
            2,
            hint_y,
            &card_info,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else {
        let sched_info = if let Some(ref s) = canvas.pipeline_schedule {
            format!(" • ⏰ Scheduled: {}", s)
        } else {
            String::new()
        };
        let default_hints = format!(
            "Shortcuts: Arrow Keys: Select Card | Double-Click / <e>: Edit | Zoom: {} (0) | Cards: {} | Wires: {}{}",
            canvas.zoom_level.label(),
            canvas.cards.len(),
            canvas.edges.len(),
            sched_info,
        );
        stamp_string(
            grid,
            2,
            hint_y,
            &default_hints,
            Style::default().fg(Color::DarkGray),
            max_w - 2,
        );
    }
}

fn render_link_popup(canvas: &AgentFlowCanvas, grid: &mut [Vec<GridCell>], max_w: usize, max_h: usize) {
    let Some(ref from_id) = canvas.linking_from_card_id else {
        return;
    };
    let (px, py, pw, ph, list_start_y) =
        link_popup_geometry(max_w, max_h, canvas.link_candidates.len());
    if pw < 10 || ph < 7 || py + ph > max_h || px + pw > max_w {
        return;
    }

    let bg = Style::default().bg(Color::Black).fg(Color::White);
    let border_style = Style::default()
        .bg(Color::Black)
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);

    for gy in py..(py + ph) {
        for gx in px..(px + pw) {
            grid[gy][gx] = GridCell { ch: ' ', style: bg };
        }
    }

    grid[py][px] = GridCell { ch: '╭', style: border_style };
    grid[py][px + pw - 1] = GridCell { ch: '╮', style: border_style };
    grid[py + ph - 1][px] = GridCell { ch: '╰', style: border_style };
    grid[py + ph - 1][px + pw - 1] = GridCell { ch: '╯', style: border_style };
    for gx in (px + 1)..(px + pw - 1) {
        grid[py][gx] = GridCell { ch: '─', style: border_style };
        grid[py + ph - 1][gx] = GridCell { ch: '─', style: border_style };
    }
    for gy in (py + 1)..(py + ph - 1) {
        grid[gy][px] = GridCell { ch: '│', style: border_style };
        grid[gy][px + pw - 1] = GridCell { ch: '│', style: border_style };
    }

    stamp_string(grid, px + 2, py, " Link Card Target ", border_style, px + pw - 2);

    let from_title = canvas
        .get_card(from_id)
        .map(|c| c.title.as_str())
        .unwrap_or(from_id.as_str());
    let prompt_hdr = format!("From [{}] • Enter card #:", from_title);
    stamp_string(
        grid,
        px + 2,
        py + 1,
        &prompt_hdr,
        Style::default().bg(Color::Black).fg(Color::White).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );

    let input_line = format!("> [{}_]", canvas.link_input);
    stamp_string(
        grid,
        px + 2,
        py + 2,
        &input_line,
        Style::default().bg(Color::Black).fg(Color::Yellow).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );

    stamp_string(
        grid,
        px + 2,
        py + 3,
        "Valid target cards (won't form a cycle):",
        Style::default().bg(Color::Black).fg(Color::Cyan),
        px + pw - 1,
    );

    let max_visible = ph.saturating_sub(6);
    let scroll = link_popup_scroll_offset(canvas.link_selected_index, max_visible);
    for row_offset in 0..max_visible {
        let idx = scroll + row_offset;
        if let Some(cand) = canvas.link_candidates.get(idx) {
            let gy = list_start_y + row_offset;
            let is_sel = idx == canvas.link_selected_index;
            let row_style = if is_sel {
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                bg
            };
            for gx in (px + 1)..(px + pw - 1) {
                grid[gy][gx] = GridCell { ch: ' ', style: row_style };
            }
            let marker = if is_sel { "▶ " } else { "  " };
            let kind_badge = canvas
                .get_card(&cand.card_id)
                .map(|c| c.card_kind.badge())
                .unwrap_or("");
            let line = if kind_badge.is_empty() {
                format!("{}[{}] {}", marker, cand.number, cand.title)
            } else {
                format!("{}[{}] {} {}", marker, cand.number, cand.title, kind_badge)
            };
            stamp_string(grid, px + 2, gy, &line, row_style, px + pw - 1);
        }
    }

    stamp_string(
        grid,
        px + 2,
        py + ph - 2,
        "[Enter: Link | ↑/↓: Select | Esc: Cancel]",
        Style::default().bg(Color::Black).fg(Color::DarkGray),
        px + pw - 1,
    );
}
