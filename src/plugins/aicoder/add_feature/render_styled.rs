use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::flow::{
    ProcessIsland, animation_tick, flowing_progress_bar, styled_flowing_dotted_connector,
};
use super::markdown::format_markdown_styled;
use super::{AddFeatureStage, AddFeatureWorkflow};
use crate::plugins::aicoder::wrap_text_line;

pub fn render_styled_lines(
    wf: &AddFeatureWorkflow,
    max_w: usize,
    input: &str,
    is_editing: bool,
    target_name: Option<&str>,
) -> Vec<Line<'static>> {
    let sep = "─".repeat(max_w.min(50).max(10));
    let mut lines = Vec::new();
    let tick = animation_tick();

    lines.push(Line::from(vec![
        Span::styled("Active Mode: ", Style::default().fg(Color::Cyan)),
        Span::styled(
            "Add Feature (Autonomous Pipeline Flow)",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        ),
    ]));

    if let Some(name) = target_name {
        lines.push(Line::from(vec![
            Span::styled("Target: ", Style::default().fg(Color::DarkGray)),
            Span::styled(name.to_string(), Style::default().fg(Color::Green)),
        ]));
    }

    // View selector
    let (f_marker, t_marker) = match wf.view_mode {
        super::AddFeatureViewMode::Flow => ("> 🌊 Flow Graph", "💬 WhatsApp Chat"),
        super::AddFeatureViewMode::Transcript => ("🌊 Flow Graph", "> 💬 WhatsApp Chat"),
    };
    lines.push(Line::from(vec![
        Span::styled("View: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("[{}] ", f_marker),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("[{}]", t_marker),
            Style::default().fg(Color::Gray),
        ),
    ]));

    // Session tabs: Only individual sessions (1, 2, 3), strictly isolated
    let tab_labels = [
        (1, "1: Impl & Tests"),
        (2, "2: Standards"),
        (3, "3: Mock Audit"),
    ];
    let mut tab_spans = vec![Span::styled("Sessions: ", Style::default().fg(Color::DarkGray))];
    for (idx, label) in tab_labels {
        let is_active = wf.active_tab == idx;
        let style = if is_active {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        let marker = if is_active { "> " } else { "" };
        tab_spans.push(Span::styled(format!("[{}{}] ", marker, label), style));
    }
    lines.push(Line::from(tab_spans));

    // Feature Prompt input box
    let edit_indicator = if is_editing { "_" } else { "" };
    let prompt_styled = format!("💬 Feature Prompt: {}{}", input, edit_indicator);
    for p_line in wrap_text_line(&prompt_styled, max_w) {
        lines.push(Line::from(Span::styled(
            p_line,
            if is_editing {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            },
        )));
    }

    let percent = if wf.is_completed {
        100
    } else if let Some(stg) = wf.current_stage {
        (stg * 25) + 12
    } else {
        0
    };
    let (pbar, pstatus) = flowing_progress_bar(max_w, percent, tick);

    // ── Optional DAG Flow Canvas (when view_mode is Flow) ─────────────────────
    if wf.view_mode == super::AddFeatureViewMode::Flow {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        lines.push(Line::from(vec![
            Span::styled(
                "🌊 PIPELINE FLOW CANVAS",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Progress: [", Style::default().fg(Color::DarkGray)),
            Span::styled(pbar, Style::default().fg(Color::Green)),
            Span::styled(format!("] {}", pstatus), Style::default().fg(Color::LightCyan)),
        ]));

        let islands = ProcessIsland::all();
        for (i, island) in islands.iter().enumerate() {
            let is_selected = wf.selected_island == i;
            let is_done = wf.is_completed || wf.current_stage.map_or(false, |s| s > i);
            let is_active = wf.current_stage == Some(i);

            let (badge_text, badge_color) = if is_done {
                ("[✔ COMPLETE]", Color::Green)
            } else if is_active {
                ("[⚡ RUNNING]", Color::Yellow)
            } else {
                ("[⏳ PENDING]", Color::DarkGray)
            };

            let sel_color = if is_selected { Color::Cyan } else { Color::DarkGray };
            let top_border = if is_selected {
                format!("╔═ [{}] {} ═══════ ", island.id_tag, island.title)
            } else {
                format!("┌─ [{}] {} ─────── ", island.id_tag, island.title)
            };
            lines.push(Line::from(vec![
                Span::styled(top_border, Style::default().fg(sel_color)),
                Span::styled(badge_text, Style::default().fg(badge_color).add_modifier(Modifier::BOLD)),
                Span::styled(if is_selected { " ═╗" } else { " ─┐" }, Style::default().fg(sel_color)),
            ]));

            let sel_marker = if is_selected { "► " } else { "  " };
            lines.push(Line::from(vec![
                Span::styled(format!("│ {}Island: [{}]  ", sel_marker, island.id_tag), Style::default().fg(sel_color)),
                Span::styled(island.session_label, Style::default().fg(Color::White)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("│   Policy: ", Style::default().fg(Color::DarkGray)),
                Span::styled(island.policy, Style::default().fg(Color::LightCyan)),
            ]));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("│   In: {} ──► Out: {}", island.in_queue, island.out_queue),
                    Style::default().fg(Color::Yellow),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::styled(format!("│   Summary: {}", island.output_summary), Style::default().fg(Color::DarkGray)),
            ]));

            let bot_border = if is_selected {
                "╚════════════════════════════════════════════════════════╝"
            } else {
                "└────────────────────────────────────────────────────────┘"
            };
            lines.push(Line::from(Span::styled(bot_border.to_string(), Style::default().fg(sel_color))));

            if i < 3 {
                let is_cross = i == 1 || i == 2;
                let styled_connector = styled_flowing_dotted_connector(max_w, tick + i, is_cross);
                for c_line in styled_connector {
                    lines.push(c_line);
                }
            }
        }

        // Inspector
        if let Some(selected) = islands.get(wf.selected_island) {
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(vec![
                Span::styled("🔎 INSPECTOR: ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(selected.id_tag, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(" (Processor Node Properties)", Style::default().fg(Color::Gray)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  Node: ", Style::default().fg(Color::DarkGray)),
                Span::styled(selected.title, Style::default().fg(Color::White)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  Policy: ", Style::default().fg(Color::DarkGray)),
                Span::styled(selected.policy, Style::default().fg(Color::LightCyan)),
            ]));
        }
    } else {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        lines.push(Line::from(vec![
            Span::styled("🌊 Pipeline Progress: [", Style::default().fg(Color::DarkGray)),
            Span::styled(pbar, Style::default().fg(Color::Green)),
            Span::styled(format!("] {}", pstatus), Style::default().fg(Color::LightCyan)),
        ]));
    }

    // ── Single Isolated Session WhatsApp Chat (active_tab only) ──────────────
    let active_session = wf.sessions.iter().find(|s| s.session_number == wf.active_tab);

    if let Some(session) = active_session {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        let sess_header = format!(
            "📦 SESSION {} - {} ({})",
            session.session_number,
            session.title,
            if session.is_new_session { "New Session" } else { "Continued Session" }
        );
        lines.push(Line::from(Span::styled(
            sess_header,
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )));

        for turn in &session.turns {
            let stage_name = match turn.stage {
                AddFeatureStage::Implementation => "Turn 1: Feature Implementation",
                AddFeatureStage::UnitTestsInSession => "Turn 2: Unit Tests (Same Session)",
                AddFeatureStage::CompletenessVerification => "Audit: Standards Verification",
                AddFeatureStage::TestCoverageAudit => "Audit: Mocking & Branch Coverage",
            };

            // WhatsApp Chat Bubble: Outgoing User Message (Signature Green Card)
            lines.push(Line::from(Span::raw("")));
            lines.push(Line::from(vec![
                Span::styled("┌─ 💬 You [", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::styled(stage_name, Style::default().fg(Color::LightGreen)),
                Span::styled("] ──", Style::default().fg(Color::Green)),
            ]));
            let user_text = if !turn.user_display_text.is_empty() {
                &turn.user_display_text
            } else {
                &turn.prompt
            };
            for p_line in wrap_text_line(user_text, max_w.saturating_sub(4)) {
                lines.push(Line::from(vec![
                    Span::styled("│  ", Style::default().fg(Color::Green)),
                    Span::styled(p_line, Style::default().fg(Color::White)),
                ]));
            }
            lines.push(Line::from(vec![
                Span::styled("└───────────────────────────────────────── ", Style::default().fg(Color::Green)),
                Span::styled("✔✔ Read ──", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));

            // WhatsApp Chat Bubble: Incoming Assistant Response (Cyan Card, No raw ###, No Copilot)
            lines.push(Line::from(Span::raw("")));
            lines.push(Line::from(vec![
                Span::styled(
                    "┌─ 🤖 Assistant ─────────────────────────────────────────",
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
            ]));
            for r_line in turn.response.lines() {
                let (formatted_text, style) = format_markdown_styled(r_line);
                for wrapped in wrap_text_line(&formatted_text, max_w.saturating_sub(4)) {
                    lines.push(Line::from(vec![
                        Span::styled("│  ", Style::default().fg(Color::Cyan)),
                        Span::styled(wrapped, style),
                    ]));
                }
            }
            lines.push(Line::from(vec![
                Span::styled(
                    "└───────────────────────────────────────── Delivered ──",
                    Style::default().fg(Color::DarkGray),
                ),
            ]));
        }
    } else if wf.sessions.is_empty() {
        lines.push(Line::from(Span::styled(sep, Style::default().fg(Color::DarkGray))));
        lines.push(Line::from(vec![
            Span::styled("💬 WhatsApp Chat: ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::styled("Ready", Style::default().fg(Color::White)),
        ]));
        lines.push(Line::from(Span::styled(
            "  Enter a feature prompt above and press Enter to launch the 3-session pipeline.",
            Style::default().fg(Color::DarkGray),
        )));
    }

    lines
}
