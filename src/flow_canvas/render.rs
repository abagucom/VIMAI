use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::card::{CardStatus, ExecutionKind, FlowCard};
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
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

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
        if let (Some(from_card), Some(to_card)) = (canvas.get_card(&edge.from_id), canvas.get_card(&edge.to_id)) {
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

    // 5. Render In-Box Cloned Process Flow Balls (Top line & Bottom line of active boxes)
    for card in &canvas.cards {
        render_in_box_flow_balls(card, canvas, &mut grid, width, height);
    }

    // 6. Render Top Controls Toolbar (Row 0)
    render_toolbar(canvas, &mut grid, width);

    // 7. Render Bottom Status / Inspector Panel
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

    // Row 0: Header with rounded corners, Icon, Title, and Status Chip
    let (badge_text, badge_color) = card.badge();
    let badge_style = Style::default().fg(badge_color).add_modifier(Modifier::BOLD);

    let (top_left, top_right) = if cw >= 14 {
        ("╭─ ", " ─╮")
    } else {
        ("╭─", "─╮")
    };
    let title_text = if canvas.renaming_card_id.as_deref() == Some(&card.id) {
        format!("✏ [{}_]", canvas.rename_input)
    } else if cw < 14 {
        card.title.chars().take(cw.saturating_sub(4)).collect::<String>()
    } else {
        format!("{} {}", card.icon, card.title)
    };

    stamp_string(grid, cx, cy, top_left, border_style, cx + cw);
    let title_x = cx + top_left.width();
    if cw > 6 {
        stamp_string(
            grid,
            title_x,
            cy,
            &title_text,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            cx + cw.saturating_sub(1),
        );
    }

    let badge_x = (cx + cw).saturating_sub(badge_text.width() + top_right.width());
    if cw >= 22 && badge_x > title_x + title_text.width() + 1 {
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

    if ch == 3 {
        // Micro View (Zoom 10% - 30%: height 3)
        // Row 1 is the ports row with badge in between
        let gy1 = cy + 1;
        if gy1 < max_h {
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            grid[gy1][cx] = GridCell { ch: '●', style: in_style };

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            grid[gy1][cx + cw - 1] = GridCell { ch: '●', style: out_style };

            let mid_text = if cw >= 14 {
                format!("{} {}", card.payload_kind.badge(), card.execution_kind.label())
            } else if cw >= 8 {
                card.payload_kind.badge().to_string()
            } else {
                String::new()
            };
            stamp_string(grid, cx + 1, gy1, &mid_text, Style::default().fg(Color::LightCyan), cx + cw - 1);
        }
    } else {
        // Row 1: Subtitle & Execution Kind Badge + Payload Badge & Schedule
        let gy1 = cy + 1;
        if gy1 < max_h {
            let sub_style = Style::default().fg(Color::Gray);
            let sub_text = format!("{} {}", card.payload_kind.badge(), card.subtitle);
            stamp_string(grid, cx + 2, gy1, &sub_text, sub_style, cx + cw - 2);

            let sched_badge = if card.schedule.is_some() { "⏰ " } else { "" };
            let kind_text = format!("{}{}", sched_badge, card.execution_kind.label());
            let kind_style = Style::default().fg(card.execution_kind.color()).add_modifier(Modifier::BOLD);
            let kx = (cx + cw - 2).saturating_sub(kind_text.width());
            if kx > cx + sub_text.width() + 3 {
                stamp_string(grid, kx, gy1, &kind_text, kind_style, cx + cw - 1);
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
            // Row 2: Policy / Prompt (clean, no "Policy:" prefix)
            let gy2 = cy + 2;
            if gy2 < max_h {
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
            stamp_string(
                grid,
                cx + 2,
                gy3,
                &card.policy,
                Style::default().fg(Color::LightCyan),
                cx + cw - 2,
            );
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
        grid[gy_bottom][cx] = GridCell { ch: '╰', style: border_style };
        for col in 1..(cw - 1) {
            grid[gy_bottom][cx + col] = GridCell { ch: '─', style: border_style };
        }
        grid[gy_bottom][cx + cw - 1] = GridCell { ch: '╯', style: border_style };
    }
}

fn render_in_box_flow_balls(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
) {
    let is_flowing = matches!(card.status, CardStatus::Running { .. })
        || canvas.edges.iter().any(|e| e.active && e.to_id == card.id);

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
    let port_y = (cy + (card.height.saturating_sub(2) as usize)).min(max_h.saturating_sub(1));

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

    let zoom_btn = format!("[🔍 {} (0)]", canvas.zoom_level.label());

    let actions = [
        (run_btn.to_string(), Color::Green),
        ("[+ Add Card (n)]".to_string(), Color::Cyan),
        ("[🔗 Connect (c)]".to_string(), Color::Yellow),
        ("[✂ Disconnect (d)]".to_string(), Color::LightRed),
        ("[🗑 Del (x)]".to_string(), Color::Red),
        ("[🔍+ (+)]".to_string(), Color::LightMagenta),
        ("[🔍- (-)]".to_string(), Color::LightMagenta),
        (zoom_btn, Color::White),
        ("[🔀 Rearrange (a)]".to_string(), Color::Cyan),
        ("[🔀 Cond (o)]".to_string(), Color::LightYellow),
        ("[🔄 Loop (l)]".to_string(), Color::LightGreen),
        ("[✏ Rename (F2)]".to_string(), Color::Green),
        ("[+ Add Flow (N)]".to_string(), Color::LightCyan),
        ("[⟳ Flow (F)]".to_string(), Color::LightMagenta),
        ("[✕ Esc]".to_string(), Color::Gray),
    ];

    let mut cur_x = 2;
    for (text, color) in &actions {
        if cur_x + text.width() + 1 < max_w {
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

    // Selected Card Inspector details (clean without "Policy:")
    if canvas.is_renaming() {
        let rename_msg = format!("Renaming Node: [{}_] • Press <Enter> to save, <Esc> to cancel", canvas.rename_input);
        stamp_string(
            grid,
            2,
            info_y,
            &rename_msg,
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else if let Some(card) = canvas.selected_card() {
        let (badge, _color) = card.badge();
        let prompt_desc = if !card.prompt.is_empty() {
            &card.prompt
        } else {
            &card.policy
        };
        let cron_info = if let Some(ref sched) = card.schedule {
            format!(" • ⏰ Cron: [{}]", sched)
        } else {
            String::new()
        };
        let info = format!(
            "Card: [{}] {} • {} • {} • {} • {} • {} • {}: {}{}",
            card.id,
            card.title,
            card.card_kind.badge(),
            card.session_kind.badge(),
            card.payload_kind.badge(),
            card.execution_kind.label(),
            badge,
            card.payload_kind.label(),
            prompt_desc,
            cron_info,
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
        let sched_info = if let Some(ref s) = canvas.pipeline_schedule {
            format!(" • ⏰ Scheduled: {}", s)
        } else {
            String::new()
        };
        let default_info = format!(
            "Flow Pipeline • {} Cards • {} Wires • Zoom: {} • Parallel & Sequential DAG{}",
            canvas.cards.len(),
            canvas.edges.len(),
            canvas.zoom_level.label(),
            sched_info,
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
    let hints = "Shortcuts: <n>: Add | <o>: Cond | <l>: Loop | <k>: Kind | <c>: Seq | <p>: Par | <d>: Disc | <t>: Payload | <s>: Session | <C>: Cron | <a>: Rearrange | <r>: Run | <x>: Del | <Esc>: Close";
    stamp_string(
        grid,
        2,
        hint_y,
        hints,
        Style::default().fg(Color::DarkGray),
        max_w - 2,
    );
}
