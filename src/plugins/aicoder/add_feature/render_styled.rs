use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::flow::{ProcessIsland, animation_tick, flowing_progress_bar, styled_flowing_dotted_connector};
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

    // Session tabs
    let tab_labels = [
        (0, "All (S1-S3)"),
        (1, "S1: Impl & Tests"),
        (2, "S2: Standards"),
        (3, "S3: Mock Audit"),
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

    // Prompt input box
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

    // Flow Progress Bar
    let percent = if wf.is_completed {
        100
    } else if let Some(stg) = wf.current_stage {
        (stg * 25) + 12
    } else {
        0
    };
    let (pbar, pstatus) = flowing_progress_bar(max_w, percent, tick);

    lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
    lines.push(Line::from(vec![
        Span::styled("🌊 PIPELINE FLOW CANVAS", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Progress: [", Style::default().fg(Color::DarkGray)),
        Span::styled(pbar, Style::default().fg(Color::LightGreen)),
        Span::styled(format!("] {}", pstatus), Style::default().fg(Color::Yellow)),
    ]));

    // Islands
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

        let border_color = if is_selected {
            Color::Cyan
        } else if is_done {
            Color::Green
        } else {
            Color::DarkGray
        };

        let top = if is_selected {
            format!("╔═ [{}] {} ═══════ {} ═╗", island.id_tag, island.title, badge_text)
        } else {
            format!("┌─ [{}] {} ─────── {} ─┐", island.id_tag, island.title, badge_text)
        };
        lines.push(Line::from(Span::styled(top, Style::default().fg(border_color).add_modifier(Modifier::BOLD))));

        lines.push(Line::from(vec![
            Span::styled("│ ", Style::default().fg(border_color)),
            Span::styled(
                if is_selected { "► " } else { "  " },
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("Island: [{}]  ", island.id_tag), Style::default().fg(Color::White)),
            Span::styled(island.session_label, Style::default().fg(badge_color)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("│   Policy: ", Style::default().fg(border_color)),
            Span::styled(island.policy, Style::default().fg(Color::LightCyan)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("│   In: ", Style::default().fg(border_color)),
            Span::styled(island.in_queue, Style::default().fg(Color::Gray)),
            Span::styled(" ──► Out: ", Style::default().fg(Color::Yellow)),
            Span::styled(island.out_queue, Style::default().fg(Color::White)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("│   Summary: ", Style::default().fg(border_color)),
            Span::styled(island.output_summary, Style::default().fg(Color::LightGreen)),
        ]));

        let bot = if is_selected {
            "╚════════════════════════════════════════════════════════╝"
        } else {
            "└────────────────────────────────────────────────────────┘"
        };
        lines.push(Line::from(Span::styled(bot, Style::default().fg(border_color))));

        if i < 3 {
            let is_cross = i == 1 || i == 2;
            let conn = styled_flowing_dotted_connector(max_w, tick + i, is_cross);
            lines.extend(conn);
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

    // Sessions Transcript
    let sessions_to_show: Vec<&super::AddFeatureSessionData> = match wf.active_tab {
        1 => wf.sessions.iter().filter(|s| s.session_number == 1).collect(),
        2 => wf.sessions.iter().filter(|s| s.session_number == 2).collect(),
        3 => wf.sessions.iter().filter(|s| s.session_number == 3).collect(),
        _ => wf.sessions.iter().collect(),
    };

    for session in sessions_to_show {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        let sess_header = format!(
            "📦 SESSION {} - {} ({})",
            session.session_number,
            session.title,
            if session.is_new_session { "New Session" } else { "Continued Session" }
        );
        lines.push(Line::from(Span::styled(sess_header, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));

        for turn in &session.turns {
            let stage_name = match turn.stage {
                AddFeatureStage::Implementation => "Turn 1: Implementation & 300L Breakdown",
                AddFeatureStage::UnitTestsInSession => "Turn 2: Unit Tests (Same Session)",
                AddFeatureStage::CompletenessVerification => "New Session: Completeness Verification",
                AddFeatureStage::TestCoverageAudit => "New Session: Test Coverage & Mocking Audit",
            };

            // WhatsApp Chat Bubble: Outgoing User Prompt (Signature WhatsApp Green Card)
            lines.push(Line::from(Span::raw("")));
            lines.push(Line::from(vec![
                Span::styled("┌─ 💬 You [", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::styled(stage_name, Style::default().fg(Color::LightGreen)),
                Span::styled("] ──", Style::default().fg(Color::Green)),
            ]));
            for p_line in wrap_text_line(&turn.prompt, max_w.saturating_sub(4)) {
                lines.push(Line::from(vec![
                    Span::styled("│  ", Style::default().fg(Color::Green)),
                    Span::styled(p_line, Style::default().fg(Color::White)),
                ]));
            }
            lines.push(Line::from(vec![
                Span::styled("└───────────────────────────────────────── ", Style::default().fg(Color::Green)),
                Span::styled("✔✔ Read ──", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));

            // WhatsApp Chat Bubble: Incoming Copilot Response (Cyan Card)
            lines.push(Line::from(Span::raw("")));
            lines.push(Line::from(vec![
                Span::styled("┌─ 🤖 Copilot ─────────────────────────────────────────", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));
            for r_line in turn.response.lines() {
                let style = if r_line.starts_with("```") {
                    Style::default().fg(Color::DarkGray)
                } else if r_line.starts_with("### ") || r_line.starts_with("📦 ") || r_line.starts_with("🧪 ") {
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                } else if r_line.starts_with("//") {
                    Style::default().fg(Color::LightGreen)
                } else if r_line.starts_with("✅") || r_line.starts_with("• [PASS]") {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::White)
                };
                for wrapped in wrap_text_line(r_line, max_w.saturating_sub(4)) {
                    lines.push(Line::from(vec![
                        Span::styled("│  ", Style::default().fg(Color::Cyan)),
                        Span::styled(wrapped, style),
                    ]));
                }
            }
            lines.push(Line::from(vec![
                Span::styled("└───────────────────────────────────────── Delivered ──", Style::default().fg(Color::DarkGray)),
            ]));
        }
    }

    lines
}
