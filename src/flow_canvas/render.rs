use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::card::{CardStatus, ExecutionKind, FlowCard};
use super::edge::{FlowEdge, LinkSessionMode};
use super::engine::{
    link_popup_geometry, link_popup_scroll_offset, scrollbar_thumb, AgentFlowCanvas,
    CanvasScrollMetrics, DragState,
};
use crate::config::AccessibilityConfig;

#[derive(Clone, Copy)]
struct CanvasRenderTheme<'a> {
    a11y: &'a AccessibilityConfig,
    hc: bool,
    sr: bool,
    rm: bool,
    roles: bool,
}

impl<'a> CanvasRenderTheme<'a> {
    fn from_config(a11y: &'a AccessibilityConfig) -> Self {
        Self {
            a11y,
            hc: a11y.high_contrast,
            sr: a11y.screen_reader_mode,
            rm: a11y.reduces_motion() || a11y.screen_reader_mode,
            roles: a11y.uses_roles(),
        }
    }
}

#[derive(Clone, Copy)]
struct RenderViewport {
    scroll_x: i32,
    scroll_y: i32,
    clip_min_x: i32,
    clip_min_y: i32,
    clip_max_x: i32,
    clip_max_y: i32,
}

impl RenderViewport {
    fn plot(&self, grid: &mut [Vec<GridCell>], wx: i32, wy: i32, ch: char, style: Style) {
        let sx = wx - self.scroll_x;
        let sy = wy - self.scroll_y;
        if sx >= self.clip_min_x
            && sx < self.clip_max_x
            && sy >= self.clip_min_y
            && sy < self.clip_max_y
        {
            grid[sy as usize][sx as usize] = GridCell { ch, style };
        }
    }

    fn plot_flow_ball(&self, grid: &mut [Vec<GridCell>], wx: i32, wy: i32, style: Style) {
        let sx = wx - self.scroll_x;
        let sy = wy - self.scroll_y;
        if sx >= self.clip_min_x
            && sx < self.clip_max_x
            && sy >= self.clip_min_y
            && sy < self.clip_max_y
        {
            let ux = sx as usize;
            let uy = sy as usize;
            if ux > 0 && unicode_width::UnicodeWidthChar::width(grid[uy][ux - 1].ch).unwrap_or(1) > 1 {
                grid[uy][ux - 1] = GridCell { ch: ' ', style };
            }
            grid[uy][ux] = GridCell { ch: '●', style };
        }
    }

    fn stamp(&self, grid: &mut [Vec<GridCell>], wx: i32, wy: i32, text: &str, style: Style, world_max_x: i32) {
        let sy = wy - self.scroll_y;
        if sy < self.clip_min_y || sy >= self.clip_max_y {
            return;
        }
        let mut cur_wx = wx;
        for ch in text.chars() {
            let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1) as i32;
            if cur_wx + cw > world_max_x {
                break;
            }
            self.plot(grid, cur_wx, wy, ch, style);
            for offset in 1..cw {
                self.plot(grid, cur_wx + offset, wy, ' ', style);
            }
            cur_wx += cw;
        }
    }

    fn intersect_world(&self, min_wx: i32, min_wy: i32, max_wx: i32, max_wy: i32) -> Self {
        Self {
            scroll_x: self.scroll_x,
            scroll_y: self.scroll_y,
            clip_min_x: self.clip_min_x.max(min_wx - self.scroll_x),
            clip_min_y: self.clip_min_y.max(min_wy - self.scroll_y),
            clip_max_x: self.clip_max_x.min(max_wx - self.scroll_x),
            clip_max_y: self.clip_max_y.min(max_wy - self.scroll_y),
        }
    }
}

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
    render_canvas_with_a11y(canvas, area, &AccessibilityConfig::default())
}

pub fn render_canvas_with_a11y(
    canvas: &AgentFlowCanvas,
    area: Rect,
    a11y: &AccessibilityConfig,
) -> Vec<Line<'static>> {
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

    let width = area.width as usize;
    let height = area.height as usize;
    if width < 10 || height < 6 {
        return vec![Line::from("Canvas area too small")];
    }

    let theme = CanvasRenderTheme::from_config(a11y);
    let mut grid = vec![vec![GridCell::default(); width]; height];
    let m = canvas.scroll_metrics_for(area.width, area.height);
    let eff_sx = canvas.scroll_x.min(m.max_scroll_x) as i32;
    let eff_sy = canvas.scroll_y.min(m.max_scroll_y) as i32;
    let vp = RenderViewport {
        scroll_x: eff_sx,
        scroll_y: eff_sy,
        clip_min_x: 0,
        clip_min_y: m.content_top as i32,
        clip_max_x: m.view_w as i32,
        clip_max_y: m.view_bot as i32,
    };

    // 1. Subtle Background Grid pattern (skipped in High-Contrast / Screen-Reader modes per WCAG 1.3 / 1.4.6)
    if !theme.hc && !theme.sr {
        for y in (m.content_top as usize)..(m.view_bot as usize).min(height) {
            for x in 0..(m.view_w as usize).min(width) {
                let wx = x as i32 + eff_sx;
                let wy = y as i32 + eff_sy;
                if wx % 6 == 0 && wy % 3 == 0 {
                    grid[y][x] = GridCell {
                        ch: '·',
                        style: Style::default().fg(Color::Rgb(60, 65, 80)),
                    };
                }
            }
        }
    }

    if canvas.cards.is_empty() {
        let msg = if theme.sr {
            "-- Blank Canvas: Press <n> or click [New Card (n)] to create custom cards --"
        } else {
            "── Blank Canvas • Press <n> or click [New Card (n)] to create custom cards ──"
        };
        let cx = (width.saturating_sub(msg.chars().count())) / 2;
        let cy = height / 2;
        stamp_string(
            &mut grid,
            cx,
            cy,
            msg,
            Style::default()
                .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
                .add_modifier(Modifier::BOLD),
            width,
        );
    }

    // 2. Render Wires (Edges) and session labels ("shared" / "fresh")
    for edge in &canvas.edges {
        render_edge_wire(edge, &canvas.cards, canvas.anim_tick, &mut grid, vp, theme);
    }
    for edge in &canvas.edges {
        render_edge_label(edge, &canvas.cards, &mut grid, vp, theme);
    }

    // 3. Render Rubber-Band Wire if currently dragging a connection
    if let DragState::Connecting { from_id: _, start, current } = canvas.drag_state {
        let path = FlowEdge::compute_wire_path(start.0, start.1, current.0, current.1);
        let drag_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
        for (px, py, ch) in path {
            let draw_ch = if theme.sr { ascii_edge_char(ch) } else { ch };
            vp.plot(&mut grid, px as i32, py as i32, draw_ch, drag_style);
        }
    }

    // 4. Render Material Cards on top of the grid
    for card in &canvas.cards {
        render_material_card(card, canvas, &mut grid, vp, theme);
    }

    // 5. Render In-Box Cloned Process Flow Balls (suppressed when Reduced-Motion / Screen-Reader is active)
    if !theme.rm {
        for card in &canvas.cards {
            render_in_box_flow_balls(card, &canvas.edges, canvas, &mut grid, vp, theme);
        }
    }

    // 6. Render Top Controls Toolbar (Row 0)
    render_toolbar(canvas, &mut grid, width, theme);

    // 7. Render Scrollbars (Right edge & Bottom-above-Card-Bar edge)
    render_scrollbars(canvas, &mut grid, &m, width, height, theme);

    // 8. Render Bottom Status / Inspector Panel
    render_bottom_panel(canvas, &mut grid, width, height, theme);

    // 9. Render Link Target Popup Overlay if active
    if canvas.is_linking() {
        render_link_popup(canvas, &mut grid, width, height, theme);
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

fn ascii_edge_char(ch: char) -> char {
    match ch {
        '│' => '|',
        '─' => '-',
        '╭' | '╮' | '╰' | '╯' => '+',
        '►' => '>',
        other => other,
    }
}

fn render_material_card(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    let is_selected = canvas.selected_card_id.as_deref() == Some(&card.id);
    let is_dragging = matches!(canvas.drag_state, DragState::Card { ref card_id, .. } if card_id == &card.id);

    let is_shared = canvas.is_card_shared_session(&card.id);
    let status_color = if theme.hc {
        if card.is_disabled || matches!(card.status, CardStatus::Disabled) {
            Color::LightGreen
        } else {
            match card.status {
                CardStatus::Running { .. } => Color::Yellow,
                CardStatus::Complete => Color::LightGreen,
                CardStatus::Failed => Color::LightRed,
                CardStatus::Pending | CardStatus::Queued => {
                    if is_selected {
                        Color::Yellow
                    } else if is_shared {
                        Color::LightCyan
                    } else {
                        Color::White
                    }
                }
                CardStatus::Disabled => Color::LightGreen,
            }
        }
    } else if !card.is_disabled
        && matches!(card.status, CardStatus::Pending | CardStatus::Queued)
        && is_shared
    {
        Color::Cyan
    } else {
        card.border_color()
    };
    let border_style = if is_dragging {
        Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)
    } else if is_selected {
        Style::default().fg(if theme.hc { Color::Yellow } else { status_color }).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(status_color)
    };

    let cx = card.x as i32;
    let cy = card.y as i32;
    let cw = card.width as i32;
    let ch = card.height as i32;

    if cw < 6 || ch < 3 {
        return;
    }

    // Clear card interior with solid background
    let bg_style = if theme.hc {
        Style::default().bg(Color::Black).fg(Color::White)
    } else {
        Style::default().bg(Color::Reset)
    };
    for row in 0..ch {
        let wy = cy + row;
        for col in 0..cw {
            vp.plot(grid, cx + col, wy, ' ', bg_style);
        }
    }

    // Row 0: Header with corners, Title (plus explicit non-color markers in accessibility mode), and Status Chip
    let (raw_badge_text, badge_color) = card.badge();
    let badge_text = if raw_badge_text.is_empty() && (theme.sr || theme.roles) && cw >= 24 {
        "[PENDING]"
    } else {
        raw_badge_text
    };
    let badge_style = Style::default()
        .fg(if theme.hc && badge_color == Color::Blue { Color::White } else { badge_color })
        .add_modifier(Modifier::BOLD);

    let (top_left, top_right) = if theme.sr {
        if is_selected {
            if cw >= 14 { ("[* ", " *]") } else { ("[*" , "*]") }
        } else if cw >= 14 {
            ("+- ", " -+")
        } else {
            ("+-", "-+")
        }
    } else if is_selected {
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
    let sel_prefix = if is_selected && !is_renaming && (theme.a11y.is_active() || theme.sr || theme.hc) {
        "* "
    } else {
        ""
    };
    let base_title = if is_renaming {
        format!("[{}_]", canvas.rename_input)
    } else if cw < 14 {
        format!("{}{}", sel_prefix, card.title).chars().take((cw - 4) as usize).collect::<String>()
    } else {
        format!("{}{}", sel_prefix, card.title)
    };
    let suffix_text = if kind_badge.is_empty() {
        String::new()
    } else {
        format!(" {}", kind_badge)
    };
    let total_title_w = (base_title.width() + suffix_text.width()) as i32;

    vp.stamp(grid, cx, cy, top_left, border_style, cx + cw);
    let title_x = cx + top_left.width() as i32;
    let title_style = if is_selected {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
    };
    if cw > 6 {
        vp.stamp(grid, title_x, cy, &base_title, title_style, cx + cw - 1);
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
            vp.stamp(
                grid,
                title_x + base_title.width() as i32,
                cy,
                &suffix_text,
                suffix_style,
                cx + cw - 1,
            );
        }
    }

    let badge_x = (cx + cw) - (badge_text.width() + top_right.width()) as i32;
    let title_end_x = title_x + total_title_w;
    let hdr_dash = if theme.sr {
        if is_selected { "=" } else { "-" }
    } else if is_selected {
        "━"
    } else {
        "─"
    };
    let hdr_end = if theme.sr {
        if is_selected { "]" } else { "+" }
    } else if is_selected {
        "┓"
    } else {
        "╮"
    };
    if !badge_text.is_empty() && cw >= 22 && badge_x > title_end_x + 1 {
        let dash_start = title_end_x + 1;
        let dashes = hdr_dash.repeat((badge_x - dash_start).max(0) as usize);
        vp.stamp(grid, dash_start, cy, &dashes, border_style, cx + cw);
        vp.stamp(grid, badge_x, cy, badge_text, badge_style, cx + cw);
        vp.stamp(grid, cx + cw - top_right.width() as i32, cy, top_right, border_style, cx + cw);
    } else {
        let dash_start = title_end_x + 1;
        if (cx + cw) > dash_start + 1 {
            let dashes = hdr_dash.repeat(((cx + cw - 1) - dash_start).max(0) as usize);
            vp.stamp(grid, dash_start, cy, &dashes, border_style, cx + cw);
        }
        vp.stamp(grid, cx + cw - 1, cy, hdr_end, border_style, cx + cw);
    }

    // Vertical Borders
    let vert_char = if theme.sr {
        if is_selected { '#' } else { '|' }
    } else if is_selected {
        '┃'
    } else {
        '│'
    };
    for row in 1..(ch - 1) {
        let wy = cy + row;
        vp.plot(grid, cx, wy, vert_char, border_style);
        vp.plot(grid, cx + cw - 1, wy, vert_char, border_style);
    }

    if card.is_expanded_loop() && ch >= 5 {
        render_loop_container_body(card, canvas, grid, cx, cy, cw, ch, vp, theme);
    } else if ch == 3 {
        let gy1 = cy + 1;
        let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
        vp.plot(grid, cx, gy1, '●', in_style);

        let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
        vp.plot(grid, cx + cw - 1, gy1, '●', out_style);

        let mid_text = if cw >= 8 {
            card.payload_kind.badge().to_string()
        } else {
            String::new()
        };
        vp.stamp(grid, cx + 1, gy1, &mid_text, Style::default().fg(Color::LightCyan), cx + cw - 1);
    } else {
        let gy1 = cy + 1;
        let sub_style = Style::default().fg(if theme.hc { Color::White } else { Color::Gray });
        let loop_btn = card.loop_toggle_button_rect();
        let row1_limit = loop_btn.map_or(cx + cw - 2, |(bx, _, _, _)| (bx as i32 - 1).max(cx + 2));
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
        vp.stamp(grid, cx + 2, gy1, &sub_text, sub_style, row1_limit);

        if let Some(ref sched) = card.schedule {
            let sched_text = format!("◷ [{}]", sched);
            let sched_style = Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD);
            let sx = row1_limit - sched_text.width() as i32;
            if sx > cx + sub_text.width() as i32 + 2 {
                vp.stamp(grid, sx, gy1, &sched_text, sched_style, row1_limit);
            }
        }
        if let Some((bx, by, _, btn_label)) = loop_btn {
            vp.stamp(
                grid,
                bx as i32,
                by as i32,
                btn_label,
                Style::default().fg(if theme.hc { Color::Yellow } else { Color::Cyan }).add_modifier(Modifier::BOLD),
                cx + cw - 1,
            );
        }

        if ch == 4 {
            let gy2 = cy + 2;
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx, gy2, '●', in_style);

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx + cw - 1, gy2, '●', out_style);

            vp.stamp(grid, cx + 2, gy2, &card.summary, Style::default().fg(Color::Yellow), cx + cw - 2);
        } else if ch <= 6 {
            let gy2 = cy + 2;
            if canvas.editing_card_id.as_deref() == Some(&card.id) {
                let edit_str = format!("> [{}_]", canvas.edit_input);
                vp.stamp(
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
                    vp.stamp(
                        grid,
                        cx + 2,
                        gy2,
                        row2_text,
                        Style::default().fg(if theme.hc { Color::White } else { Color::LightCyan }),
                        cx + cw - 2,
                    );
                }
            }

            let gy3 = cy + 3;
            if let CardStatus::Running { progress } = card.status {
                let p_bar_len = (cw - 12).max(6) as usize;
                let filled = (p_bar_len * progress as usize) / 100;
                let bar = format!("[{}{}] {}%", "█".repeat(filled), "░".repeat(p_bar_len.saturating_sub(filled)), progress);
                vp.stamp(grid, cx + 2, gy3, &bar, Style::default().fg(Color::Green), cx + cw - 2);
            } else if !card.summary.is_empty() {
                vp.stamp(grid, cx + 2, gy3, &card.summary, Style::default().fg(Color::Yellow), cx + cw - 2);
            } else if card.is_loop_container() && card.is_collapsed {
                let collapsed_hint = format!("▸ {} inner", card.inner_cards.len());
                vp.stamp(
                    grid,
                    cx + 2,
                    gy3,
                    &collapsed_hint,
                    Style::default().fg(if theme.hc { Color::White } else { Color::DarkGray }),
                    cx + cw - 2,
                );
            }

            let gy4 = cy + 4;
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx, gy4, '●', in_style);

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx + cw - 1, gy4, '●', out_style);
        } else {
            let gy2 = cy + 2;
            let div = if theme.sr { "-" } else { "─" }.repeat((cw - 2).max(0) as usize);
            vp.stamp(
                grid,
                cx + 1,
                gy2,
                &div,
                Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(92, 106, 132) }),
                cx + cw - 1,
            );

            let gy3 = cy + 3;
            if canvas.editing_card_id.as_deref() == Some(&card.id) {
                let edit_str = format!("> [{}_]", canvas.edit_input);
                vp.stamp(
                    grid,
                    cx + 2,
                    gy3,
                    &edit_str,
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    cx + cw - 2,
                );
            } else {
                let row3_text = if !card.prompt.is_empty() {
                    &card.prompt
                } else {
                    &card.policy
                };
                if !row3_text.is_empty() {
                    vp.stamp(
                        grid,
                        cx + 2,
                        gy3,
                        row3_text,
                        Style::default().fg(if theme.hc { Color::White } else { Color::LightCyan }),
                        cx + cw - 2,
                    );
                }
            }

            let gy4 = cy + 4;
            if !card.prompt.is_empty() && !card.policy.is_empty() && card.policy != card.prompt {
                vp.stamp(
                    grid,
                    cx + 2,
                    gy4,
                    &card.policy,
                    Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(148, 160, 180) }),
                    cx + cw - 2,
                );
            }

            let gy5 = cy + 5;
            if let CardStatus::Running { progress } = card.status {
                let p_bar_len = (cw - 12).max(8) as usize;
                let filled = (p_bar_len * progress as usize) / 100;
                let bar = format!("[{}{}] {}%", "█".repeat(filled), "░".repeat(p_bar_len.saturating_sub(filled)), progress);
                vp.stamp(grid, cx + 2, gy5, &bar, Style::default().fg(Color::Green), cx + cw - 2);
            } else if !card.summary.is_empty() {
                vp.stamp(grid, cx + 2, gy5, &card.summary, Style::default().fg(Color::Yellow), cx + cw - 2);
            }

            let gy6 = cy + 6;
            let in_style = Style::default().fg(Color::Green).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx, gy6, '●', in_style);

            let out_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
            vp.plot(grid, cx + cw - 1, gy6, '●', out_style);
        }
    }

    // Bottom border
    let gy_bottom = cy + ch - 1;
    let (bot_l, bot_r, bot_dash) = if theme.sr {
        if is_selected { ('[', ']', '=') } else { ('+', '+', '-') }
    } else if is_selected {
        ('┗', '┛', '━')
    } else {
        ('╰', '╯', '─')
    };
    vp.plot(grid, cx, gy_bottom, bot_l, border_style);
    for col in 1..(cw - 1) {
        vp.plot(grid, cx + col, gy_bottom, bot_dash, border_style);
    }
    vp.plot(grid, cx + cw - 1, gy_bottom, bot_r, border_style);
}

fn render_edge_wire(
    edge: &FlowEdge,
    nodes: &[FlowCard],
    anim_tick: usize,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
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
    } else if edge.session_mode == LinkSessionMode::New {
        if theme.hc { Color::LightMagenta } else { Color::Magenta }
    } else if edge.kind == ExecutionKind::Parallel {
        if theme.hc { Color::LightCyan } else { Color::Cyan }
    } else if theme.hc {
        Color::White
    } else {
        Color::DarkGray
    };
    let wire_style = Style::default().fg(wire_color);

    for (px, py, ch) in &path {
        let draw_ch = if theme.sr {
            ascii_edge_char(*ch)
        } else if edge.session_mode == LinkSessionMode::New && *ch == '─' {
            '┄'
        } else {
            *ch
        };
        vp.plot(grid, *px as i32, *py as i32, draw_ch, wire_style);
    }

    if edge.active && !path.is_empty() && !theme.rm {
        let pulse_idx = anim_tick % path.len();
        let (pulse_x, pulse_y, _) = path[pulse_idx];
        vp.plot(
            grid,
            pulse_x as i32,
            pulse_y as i32,
            '●',
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        );
    }
}

fn rect_overlaps_any_card(nodes: &[FlowCard], x: i32, y: i32, w: i32) -> bool {
    nodes.iter().any(|c| {
        let cx = c.x as i32;
        let cy = c.y as i32;
        let cw = c.width as i32;
        let ch = c.height as i32;
        y >= cy && y < cy + ch && x + w > cx && x < cx + cw
    })
}

fn edge_label_position(
    x1: u16,
    y1: u16,
    x2: u16,
    y2: u16,
    label_w: i32,
    nodes: &[FlowCard],
) -> Option<(i32, i32)> {
    if x2 >= x1 + 2 {
        let label_y = y2 as i32 - 1;
        if label_y < 0 {
            return None;
        }
        let gap_start = x1 as i32 + 1;
        let gap_w = x2 as i32 - gap_start;
        let centered_x = gap_start + (gap_w - label_w) / 2;
        if gap_w >= label_w && !rect_overlaps_any_card(nodes, centered_x, label_y, label_w) {
            return Some((centered_x, label_y));
        }
        if y1 != y2 {
            let left_of_target = x2 as i32 - label_w;
            if left_of_target >= 1 && !rect_overlaps_any_card(nodes, left_of_target, label_y, label_w) {
                return Some((left_of_target, label_y));
            }
        }
        return None;
    }

    let x_in = x2.saturating_sub(2).max(1) as i32;
    let x_out = ((x1 + 2).max(x_in as u16 + 2)) as i32;
    let seg_y = if y2 >= y1 + 4 {
        ((y1 + y2) / 2).clamp(y1 + 2, y2.saturating_sub(2)) as i32
    } else if y1 >= y2 + 4 {
        ((y1 + y2) / 2).clamp(y2 + 2, y1.saturating_sub(2)) as i32
    } else {
        y1.max(y2) as i32 + 3
    };
    let label_y = seg_y - 1;
    let start_x = (x_in + 1 + x_out) / 2 - label_w / 2;
    if label_y >= 0 && start_x >= 0 && !rect_overlaps_any_card(nodes, start_x, label_y, label_w) {
        Some((start_x, label_y))
    } else {
        None
    }
}

fn render_edge_label(
    edge: &FlowEdge,
    nodes: &[FlowCard],
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    let Some(from_card) = nodes.iter().find(|c| c.id == edge.from_id) else {
        return;
    };
    let Some(to_card) = nodes.iter().find(|c| c.id == edge.to_id) else {
        return;
    };
    let (x1, y1) = from_card.output_port_pos();
    let (x2, y2) = to_card.input_port_pos();
    let label = edge.session_mode.wire_label();
    let Some((lx, ly)) = edge_label_position(x1, y1, x2, y2, label.len() as i32, nodes) else {
        return;
    };
    let color = if edge.active {
        Color::Yellow
    } else if edge.session_mode == LinkSessionMode::New {
        if theme.hc { Color::LightMagenta } else { Color::Magenta }
    } else if theme.hc {
        Color::LightCyan
    } else {
        Color::Cyan
    };
    let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
    vp.stamp(grid, lx, ly, label, style, lx + label.len() as i32);
}

#[allow(clippy::too_many_arguments)]
fn render_loop_container_body(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    // Row 1: Optional Loop config/prompt, inline edit, schedule/progress, and [▾ Alt+z] button
    let gy1 = cy + 1;
    let loop_btn = card.loop_toggle_button_rect();
    let row1_limit = loop_btn.map_or(cx + cw - 2, |(bx, _, _, _)| (bx as i32 - 1).max(cx + 2));
    if canvas.editing_card_id.as_deref() == Some(&card.id) {
        let edit_str = format!("> [{}_]", canvas.edit_input);
        vp.stamp(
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
        let mut text_end_x = cx + 2;
        if !cfg_text.is_empty() {
            let row1_text = format!("{} {}", card.payload_kind.badge(), cfg_text);
            text_end_x = cx + 2 + row1_text.width() as i32;
            vp.stamp(
                grid,
                cx + 2,
                gy1,
                &row1_text,
                Style::default().fg(if theme.hc { Color::White } else { Color::LightCyan }),
                row1_limit,
            );
        }
        if let CardStatus::Running { progress } = card.status {
            let p_text = format!("{}%", progress);
            let px = row1_limit - p_text.width() as i32;
            if px > text_end_x.min(row1_limit) {
                vp.stamp(grid, px, gy1, &p_text, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD), row1_limit);
            }
        } else if let Some(ref sched) = card.schedule {
            let sched_text = format!("◷ [{}]", sched);
            let sx = row1_limit - sched_text.width() as i32;
            if sx > text_end_x.min(row1_limit) {
                vp.stamp(grid, sx, gy1, &sched_text, Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD), row1_limit);
            }
        }
    }
    if let Some((bx, by, _, btn_label)) = loop_btn {
        vp.stamp(
            grid,
            bx as i32,
            by as i32,
            btn_label,
            Style::default().fg(if theme.hc { Color::Yellow } else { Color::Cyan }).add_modifier(Modifier::BOLD),
            cx + cw - 1,
        );
    }

    // Interior wires & inner cards clipped inside BOTH Loop walls and screen viewport
    let inner_vp = vp.intersect_world(cx + 1, cy + 2, cx + cw - 1, cy + ch - 1);
    for edge in &card.inner_edges {
        render_edge_wire(edge, &card.inner_cards, canvas.anim_tick, grid, inner_vp, theme);
    }
    for edge in &card.inner_edges {
        render_edge_label(edge, &card.inner_cards, grid, inner_vp, theme);
    }
    for inner in &card.inner_cards {
        render_material_card(inner, canvas, grid, inner_vp, theme);
    }

    // Outer container ● ports centered vertically on the Loop walls
    let port_y = card.output_port_pos().1 as i32;
    if port_y > cy && port_y < cy + ch - 1 {
        vp.plot(grid, cx, port_y, '●', Style::default().fg(Color::Green).add_modifier(Modifier::BOLD));
        vp.plot(grid, cx + cw - 1, port_y, '●', Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD));
    }
}

fn render_in_box_flow_balls(
    card: &FlowCard,
    scope_edges: &[FlowEdge],
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    if card.is_expanded_loop() {
        for inner in &card.inner_cards {
            render_in_box_flow_balls(inner, &card.inner_edges, canvas, grid, vp, theme);
        }
    }

    let is_flowing = matches!(card.status, CardStatus::Running { .. })
        || scope_edges.iter().any(|e| e.active && e.to_id == card.id);

    if !is_flowing {
        return;
    }

    let cx = card.x as i32;
    let cy = card.y as i32;
    let cw = card.width as i32;
    let ch = card.height as i32;

    if cw < 6 || ch < 3 {
        return;
    }

    let top_y = cy;
    let bot_y = cy + ch - 1;
    let port_y = card.output_port_pos().1 as i32;

    let span = (cw + 2) as usize;
    let offset = (canvas.anim_tick % span) as i32;

    let ball_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);

    if offset == 0 {
        vp.plot(grid, cx, port_y, '●', ball_style);
        vp.plot_flow_ball(grid, cx, top_y, ball_style);
        vp.plot(grid, cx, bot_y, '●', ball_style);
    } else if offset < cw - 1 {
        let bx = cx + offset;
        vp.plot_flow_ball(grid, bx, top_y, ball_style);
        vp.plot(grid, bx, bot_y, '●', ball_style);
    } else {
        let ex = cx + cw - 1;
        vp.plot_flow_ball(grid, ex, top_y, ball_style);
        vp.plot(grid, ex, bot_y, '●', ball_style);
        vp.plot(grid, ex, port_y, '●', ball_style);
    }
}

fn render_toolbar(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    theme: CanvasRenderTheme,
) {
    if grid.is_empty() {
        return;
    }

    let delete_flow_color = if canvas.cards.is_empty() {
        if theme.hc { Color::LightRed } else { Color::Rgb(247, 118, 142) }
    } else if theme.hc {
        Color::White
    } else {
        Color::Rgb(148, 160, 180)
    };
    let palette = [
        Color::Green,
        Color::Cyan,
        Color::LightYellow,
        Color::LightGreen,
        Color::LightMagenta,
        Color::LightMagenta,
        Color::White,
        Color::Cyan,
        delete_flow_color,
    ];

    let (buttons, sep_row) = canvas.toolbar_button_layout(max_w as u16, grid.len() as u16);
    let sep_y = sep_row as usize;

    stamp_string(
        grid,
        2,
        0,
        "Flow Bar: ",
        Style::default().fg(if theme.hc { Color::Yellow } else { Color::LightCyan }).add_modifier(Modifier::BOLD),
        max_w,
    );

    for (bx, by, text, idx) in buttons {
        let color = palette.get(idx).copied().unwrap_or(Color::White);
        stamp_string(
            grid,
            bx as usize,
            by as usize,
            &text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
            max_w,
        );
    }

    if sep_y < grid.len() {
        let m = canvas.scroll_metrics_for(max_w as u16, grid.len() as u16);
        let eff_sx = canvas.scroll_x.min(m.max_scroll_x) as usize;
        let eff_sy = canvas.scroll_y.min(m.max_scroll_y) as usize;
        let sep_style = Style::default().fg(if theme.hc { Color::White } else { Color::DarkGray });
        let sep_ch = if theme.sr { '-' } else { '─' };
        for x in 0..max_w.min(grid[sep_y].len()) {
            let wx = (x + eff_sx) as u16;
            let wy = (sep_y + eff_sy) as u16;
            let in_card = canvas.cards.iter().any(|c| {
                wx >= c.x && wx < c.x + c.width && wy >= c.y && wy < c.y + c.height
            });
            if !in_card && (grid[sep_y][x].ch == ' ' || grid[sep_y][x].ch == '·') {
                grid[sep_y][x] = GridCell { ch: sep_ch, style: sep_style };
            }
        }
    }
}

fn render_scrollbars(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    m: &CanvasScrollMetrics,
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    if max_w < 12 || max_h < 7 {
        return;
    }

    let vx = m.vbar_x as usize;
    let hy = m.hbar_y as usize;
    let top = m.content_top as usize;

    let dim_style = Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(92, 106, 132) });
    let active_color = if theme.hc { Color::Yellow } else { Color::Cyan };
    let arrow_active = Style::default().fg(active_color).add_modifier(Modifier::BOLD);
    let thumb_active = Style::default().fg(active_color).add_modifier(Modifier::BOLD);
    let (up_ch, dn_ch, lf_ch, rt_ch, thumb_ch, track_ch, corner_ch) = if theme.sr {
        ('^', 'v', '<', '>', '#', '.', '+')
    } else {
        ('▲', '▼', '◄', '►', '█', '░', '┘')
    };

    // 1. Vertical scrollbar on right column
    if vx < max_w && hy > top + 1 && hy < max_h {
        let has_vscroll = m.max_scroll_y > 0;
        let arrow_style = if has_vscroll { arrow_active } else { dim_style };
        let thumb_style = if has_vscroll { thumb_active } else { dim_style };
        grid[top][vx] = GridCell { ch: up_ch, style: arrow_style };
        grid[hy - 1][vx] = GridCell { ch: dn_ch, style: arrow_style };

        let track_top = top + 1;
        let track_len = (hy - 1).saturating_sub(track_top);
        let (t_start, t_len) = scrollbar_thumb(
            track_len as u16,
            m.view_bot,
            m.content_max_y,
            canvas.scroll_y,
            m.max_scroll_y,
        );
        for row_off in 0..track_len {
            let in_thumb = row_off >= t_start as usize && row_off < (t_start + t_len) as usize;
            let (ch, style) = if in_thumb {
                (thumb_ch, thumb_style)
            } else {
                (track_ch, dim_style)
            };
            grid[track_top + row_off][vx] = GridCell { ch, style };
        }
    }

    // 2. Horizontal scrollbar directly above Card Bar divider
    if hy < max_h && vx >= 2 {
        let has_hscroll = m.max_scroll_x > 0;
        let arrow_style = if has_hscroll { arrow_active } else { dim_style };
        let thumb_style = if has_hscroll { thumb_active } else { dim_style };
        grid[hy][0] = GridCell { ch: lf_ch, style: arrow_style };
        grid[hy][vx - 1] = GridCell { ch: rt_ch, style: arrow_style };

        let track_left = 1usize;
        let track_len = (vx - 1).saturating_sub(track_left);
        let (t_start, t_len) = scrollbar_thumb(
            track_len as u16,
            m.view_w,
            m.content_max_x,
            canvas.scroll_x,
            m.max_scroll_x,
        );
        for col_off in 0..track_len {
            let in_thumb = col_off >= t_start as usize && col_off < (t_start + t_len) as usize;
            let (ch, style) = if in_thumb {
                (thumb_ch, thumb_style)
            } else {
                (track_ch, dim_style)
            };
            grid[hy][track_left + col_off] = GridCell { ch, style };
        }
    }

    // 3. Corner cell
    if vx < max_w && hy < max_h {
        grid[hy][vx] = GridCell { ch: corner_ch, style: dim_style };
    }
}

fn render_bottom_panel(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    if max_h < 4 {
        return;
    }
    let sep_y = max_h - 3;
    let info_y = max_h - 2;
    let hint_y = max_h - 1;

    let sep = if theme.sr { "-" } else { "─" }.repeat(max_w);
    stamp_string(
        grid,
        0,
        sep_y,
        &sep,
        Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(92, 106, 132) }),
        max_w,
    );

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
        let link_msg = if canvas.is_selecting_link_session() {
            "Linking Session: [1/c] Continue Session • [2/n] New Session • <Enter>: Link • <↑/↓>: Select • <Esc>: Cancel".to_string()
        } else {
            let valid_nums: Vec<String> = canvas
                .link_candidates
                .iter()
                .map(|c| c.number.to_string())
                .collect();
            format!(
                "Linking Card: enter # [{}] (valid: {}) • <Enter>: Link • <↑/↓>: Select • <Esc>: Cancel",
                canvas.link_input,
                valid_nums.join(", "),
            )
        };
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
        stamp_string(
            grid,
            2,
            info_y,
            bottom_prefix,
            Style::default().fg(if theme.hc { Color::Yellow } else { Color::LightCyan }).add_modifier(Modifier::BOLD),
            max_w,
        );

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
        let status_text = if badge.is_empty() && (theme.sr || theme.roles) {
            "[PENDING]"
        } else {
            badge
        };
        let prompt_desc = if !card.prompt.is_empty() {
            &card.prompt
        } else {
            &card.policy
        };
        let files_info = if !card.files.is_empty() {
            format!(" • ▣ Files: [{}]", card.files.join(", "))
        } else {
            String::new()
        };
        let cron_info = if let Some(ref sched) = card.schedule {
            format!(" • ◷ Cron: [{}]", sched)
        } else {
            String::new()
        };
        let container_info = if card.is_loop_container() {
            let state = if card.is_collapsed { "collapsed" } else { "expanded" };
            format!(" • ↻ {} inner ({})", card.inner_cards.len(), state)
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
        let role_prefix = if theme.roles {
            let visible = canvas.visible_cards_flat();
            let pos = visible.iter().position(|c| c.id == card.id).unwrap_or(0);
            format!("[CARD {}/{} SELECTED] ", pos + 1, visible.len().max(1))
        } else {
            String::new()
        };
        let session_info = if let Some(session_label) = canvas.incoming_link_session_summary(&card.id) {
            format!(" • ⊕ {}", session_label)
        } else {
            String::new()
        };
        let badge_sep = if !status_text.is_empty() { " • " } else { "" };
        let card_info = format!(
            "{}Card: [{}] {}{} • {} • {}{}{}: {}{}{}{}{}",
            role_prefix,
            card.id,
            card.title,
            kind_suffix,
            card.payload_kind.badge(),
            status_text,
            badge_sep,
            card.payload_kind.label(),
            prompt_desc,
            files_info,
            cron_info,
            container_info,
            session_info,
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
            format!(" • ◷ Scheduled: {}", s)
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
            Style::default().fg(if theme.hc || theme.sr { Color::White } else { Color::Rgb(148, 160, 180) }),
            max_w - 2,
        );
    }
}

fn popup_row_style(is_sel: bool, theme: CanvasRenderTheme, bg: Style) -> Style {
    if !is_sel {
        return bg;
    }
    if theme.hc {
        Style::default()
            .bg(Color::Yellow)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .bg(Color::Rgb(38, 66, 108))
            .fg(Color::Rgb(255, 213, 90))
            .add_modifier(Modifier::BOLD)
    }
}

fn render_link_popup(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    let Some(ref from_id) = canvas.linking_from_card_id else {
        return;
    };
    let selecting_session = canvas.is_selecting_link_session();
    let item_count = if selecting_session {
        2
    } else {
        canvas.link_candidates.len()
    };
    let (px, py, pw, ph, list_start_y) =
        link_popup_geometry(max_w, max_h, item_count);
    if pw < 10 || ph < 7 || py + ph > max_h || px + pw > max_w {
        return;
    }

    let popup_bg = if theme.hc { Color::Black } else { Color::Rgb(22, 27, 38) };
    let popup_fg = if theme.hc { Color::White } else { Color::Rgb(236, 241, 248) };
    let hint_fg = if theme.hc { Color::White } else { Color::Rgb(148, 160, 180) };
    let bg = Style::default().bg(popup_bg).fg(popup_fg);
    let border_style = Style::default()
        .bg(popup_bg)
        .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
        .add_modifier(Modifier::BOLD);

    for gy in py..(py + ph) {
        for gx in px..(px + pw) {
            grid[gy][gx] = GridCell { ch: ' ', style: bg };
        }
    }

    let (tl, tr, bl, br, hch, vch) = if theme.sr {
        ('+', '+', '+', '+', '-', '|')
    } else {
        ('╭', '╮', '╰', '╯', '─', '│')
    };
    grid[py][px] = GridCell { ch: tl, style: border_style };
    grid[py][px + pw - 1] = GridCell { ch: tr, style: border_style };
    grid[py + ph - 1][px] = GridCell { ch: bl, style: border_style };
    grid[py + ph - 1][px + pw - 1] = GridCell { ch: br, style: border_style };
    for gx in (px + 1)..(px + pw - 1) {
        grid[py][gx] = GridCell { ch: hch, style: border_style };
        grid[py + ph - 1][gx] = GridCell { ch: hch, style: border_style };
    }
    for gy in (py + 1)..(py + ph - 1) {
        grid[gy][px] = GridCell { ch: vch, style: border_style };
        grid[gy][px + pw - 1] = GridCell { ch: vch, style: border_style };
    }

    let link_title = match (selecting_session, theme.roles) {
        (true, true) => " [DIALOG] Link Session ",
        (true, false) => " Link Session ",
        (false, true) => " [DIALOG] Link Card Target ",
        (false, false) => " Link Card Target ",
    };
    stamp_string(grid, px + 2, py, link_title, border_style, px + pw - 2);

    let from_title = canvas
        .get_card(from_id)
        .map(|c| c.title.as_str())
        .unwrap_or(from_id.as_str());

    if selecting_session {
        let to_id = canvas.linking_target_card_id.as_deref().unwrap_or("");
        let to_title = canvas
            .get_card(to_id)
            .map(|c| c.title.as_str())
            .unwrap_or(to_id);
        let hdr = format!("From [{}] ──► [{}]", from_title, to_title);
        stamp_string(
            grid,
            px + 2,
            py + 1,
            &hdr,
            Style::default().bg(popup_bg).fg(popup_fg).add_modifier(Modifier::BOLD),
            px + pw - 1,
        );

        let selected_label = if canvas.link_session_index == 0 {
            "Continue Session"
        } else {
            "New Session"
        };
        let input_line = format!("> [{}]", selected_label);
        stamp_string(
            grid,
            px + 2,
            py + 2,
            &input_line,
            Style::default().bg(popup_bg).fg(Color::Yellow).add_modifier(Modifier::BOLD),
            px + pw - 1,
        );

        stamp_string(
            grid,
            px + 2,
            py + 3,
            "Continue Session or New Session? (1/c or 2/n):",
            Style::default().bg(popup_bg).fg(if theme.hc { Color::Yellow } else { Color::Cyan }),
            px + pw - 1,
        );

        let session_options = [
            "[1] Continue Session (share context)",
            "[2] New Session (fresh context)",
        ];
        for (idx, opt_label) in session_options.iter().enumerate() {
            let gy = list_start_y + idx;
            if gy >= py + ph - 2 {
                break;
            }
            let is_sel = idx == canvas.link_session_index;
            let row_style = popup_row_style(is_sel, theme, bg);
            for gx in (px + 1)..(px + pw - 1) {
                grid[gy][gx] = GridCell { ch: ' ', style: row_style };
            }
            let marker = if is_sel { "▶ " } else { "  " };
            let line = format!("{}{}", marker, opt_label);
            stamp_string(grid, px + 2, gy, &line, row_style, px + pw - 1);
        }

        stamp_string(
            grid,
            px + 2,
            py + ph - 2,
            "[Enter: Link | ↑/↓/1/2: Select | Esc: Cancel]",
            Style::default().bg(popup_bg).fg(hint_fg),
            px + pw - 1,
        );
        return;
    }

    let prompt_hdr = format!("From [{}] • Enter card #:", from_title);
    stamp_string(
        grid,
        px + 2,
        py + 1,
        &prompt_hdr,
        Style::default().bg(popup_bg).fg(popup_fg).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );

    let input_line = format!("> [{}_]", canvas.link_input);
    stamp_string(
        grid,
        px + 2,
        py + 2,
        &input_line,
        Style::default().bg(popup_bg).fg(Color::Yellow).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );

    stamp_string(
        grid,
        px + 2,
        py + 3,
        "Valid target cards (won't form a cycle):",
        Style::default().bg(popup_bg).fg(if theme.hc { Color::Yellow } else { Color::Cyan }),
        px + pw - 1,
    );

    let max_visible = ph.saturating_sub(6);
    let scroll = link_popup_scroll_offset(canvas.link_selected_index, max_visible);
    for row_offset in 0..max_visible {
        let idx = scroll + row_offset;
        if let Some(cand) = canvas.link_candidates.get(idx) {
            let gy = list_start_y + row_offset;
            let is_sel = idx == canvas.link_selected_index;
            let row_style = popup_row_style(is_sel, theme, bg);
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
        Style::default().bg(popup_bg).fg(hint_fg),
        px + pw - 1,
    );
}
