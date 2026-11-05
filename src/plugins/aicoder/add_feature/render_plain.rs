use super::flow::{ProcessIsland, animation_tick, flowing_dotted_connector, flowing_progress_bar};
use super::markdown::format_markdown_plain;
use super::{AddFeatureStage, AddFeatureWorkflow};
use crate::plugins::aicoder::wrap_text_line;

pub fn render_lines(
    wf: &AddFeatureWorkflow,
    max_w: usize,
    input: &str,
    is_editing: bool,
    target_name: Option<&str>,
) -> Vec<String> {
    let sep = "─".repeat(max_w.min(50).max(10));
    let mut lines = Vec::new();
    let tick = animation_tick();

    lines.push("Active Mode: Add Feature (Autonomous Pipeline Flow)".to_string());
    if let Some(name) = target_name {
        lines.push(format!("Target: {}", name));
    }

    // View selector & single-session tabs
    let view_str = match wf.view_mode {
        super::AddFeatureViewMode::Flow => "View: [> 🌊 Flow Graph] [💬 WhatsApp Chat]",
        super::AddFeatureViewMode::Transcript => "View: [🌊 Flow Graph] [> 💬 WhatsApp Chat]",
    };
    lines.push(view_str.to_string());

    let tab_labels = [
        (1, "1: Impl & Tests"),
        (2, "2: Standards"),
        (3, "3: Mock Audit"),
    ];
    let mut tab_str = "Sessions: ".to_string();
    for (idx, label) in tab_labels {
        let marker = if wf.active_tab == idx { "> " } else { "" };
        tab_str.push_str(&format!("[{}{}] ", marker, label));
    }
    for t_line in wrap_text_line(&tab_str, max_w) {
        lines.push(t_line);
    }
    lines.push("  (Tab / 1-3: Switch Session | v: Toggle Flow/Chat | Enter: Run)".to_string());

    // Prompt input box
    let edit_indicator = if is_editing { "_" } else { "" };
    let prompt_line = format!("💬 Feature Prompt: {}{}", input, edit_indicator);
    for p_line in wrap_text_line(&prompt_line, max_w) {
        lines.push(p_line);
    }
    if is_editing {
        lines.push("  (Enter: Execute Add Feature Pipeline | Esc: Exit)".to_string());
    } else {
        lines.push("  (Enter/i: Edit Prompt | 1-3: Select Session Tab)".to_string());
    }

    let percent = if wf.is_completed {
        100
    } else if let Some(stg) = wf.current_stage {
        (stg * 25) + 12
    } else {
        0
    };
    let (pbar, pstatus) = flowing_progress_bar(max_w, percent, tick);

    // ── Optional DAG Flow Canvas (only when view_mode is Flow) ────────────────
    if wf.view_mode == super::AddFeatureViewMode::Flow {
        lines.push(sep.clone());
        lines.push("🌊 PIPELINE FLOW CANVAS".to_string());
        lines.push(format!("Progress: [{}] {}", pbar, pstatus));
        lines.push(format!(
            "DAG Flow: [1: Impl] ──► [2: Tests] ══► [3: Verify] ══► [4: Mock Audit]"
        ));

        let islands = ProcessIsland::all();
        for (i, island) in islands.iter().enumerate() {
            let is_selected = wf.selected_island == i;
            let is_done = wf.is_completed || wf.current_stage.map_or(false, |s| s > i);
            let is_active = wf.current_stage == Some(i);

            let status_badge = if is_done {
                "[✔ COMPLETE]"
            } else if is_active {
                "[⚡ RUNNING]"
            } else {
                "[⏳ PENDING]"
            };

            let sel_marker = if is_selected { "► " } else { "  " };
            let top_border = if is_selected {
                format!("╔═ [{}] {} ═══════ {} ═╗", island.id_tag, island.title, status_badge)
            } else {
                format!("┌─ [{}] {} ─────── {} ─┐", island.id_tag, island.title, status_badge)
            };
            lines.push(top_border);
            lines.push(format!(
                "│ {}Island: [{}]  {}",
                sel_marker, island.id_tag, island.session_label
            ));
            lines.push(format!("│   Policy: {}", island.policy));
            lines.push(format!(
                "│   In: {} ──► Out: {}",
                island.in_queue, island.out_queue
            ));
            lines.push(format!("│   Summary: {}", island.output_summary));
            let bot_border = if is_selected {
                "╚════════════════════════════════════════════════════════╝"
            } else {
                "└────────────────────────────────────────────────────────┘"
            };
            lines.push(bot_border.to_string());

            if i < 3 {
                let is_cross = i == 1 || i == 2;
                let connector_lines = flowing_dotted_connector(max_w, tick + i, is_cross);
                for c in connector_lines {
                    lines.push(c);
                }
            }
        }

        if let Some(selected) = islands.get(wf.selected_island) {
            lines.push(sep.clone());
            lines.push(format!("🔎 INSPECTOR: {} (Processor Details)", selected.id_tag));
            lines.push(format!("  Target Stage: {}", selected.title));
            lines.push(format!("  Session Policy: {}", selected.policy));
            lines.push(format!("  Data Contract: In=[{}] Out=[{}]", selected.in_queue, selected.out_queue));
        }
    } else {
        lines.push(sep.clone());
        lines.push(format!("🌊 Pipeline Progress: [{}] {}", pbar, pstatus));
    }

    // ── Isolated Session WhatsApp Chat (Renders ONLY the active session) ─────
    let active_session = wf.sessions.iter().find(|s| s.session_number == wf.active_tab);

    if let Some(session) = active_session {
        lines.push(sep.clone());
        let sess_header = format!(
            "📦 SESSION {} - {} ({})",
            session.session_number,
            session.title,
            if session.is_new_session { "New Session" } else { "Continued Session" }
        );
        lines.push(sess_header);

        for turn in &session.turns {
            let stage_name = match turn.stage {
                AddFeatureStage::Implementation => "Turn 1: Feature Implementation",
                AddFeatureStage::UnitTestsInSession => "Turn 2: Unit Tests (Same Session)",
                AddFeatureStage::CompletenessVerification => "Audit: Standards Verification",
                AddFeatureStage::TestCoverageAudit => "Audit: Mocking & Branch Coverage",
            };

            // WhatsApp Chat Bubble: Outgoing User Message
            lines.push(String::new());
            lines.push(format!("┌─ 💬 You [{}] ──", stage_name));
            let user_text = if !turn.user_display_text.is_empty() {
                &turn.user_display_text
            } else {
                &turn.prompt
            };
            for p_line in wrap_text_line(user_text, max_w.saturating_sub(4)) {
                lines.push(format!("│  {}", p_line));
            }
            lines.push("└───────────────────────────────────────── ✔✔ Read ──".to_string());

            // WhatsApp Chat Bubble: Incoming Assistant Response (No raw ###, No Copilot)
            lines.push(String::new());
            lines.push("┌─ 🤖 Assistant ─────────────────────────────────────────".to_string());
            for r_line in turn.response.lines() {
                let formatted_line = format_markdown_plain(r_line);
                for wrapped in wrap_text_line(&formatted_line, max_w.saturating_sub(4)) {
                    lines.push(format!("│  {}", wrapped));
                }
            }
            lines.push("└───────────────────────────────────────── Delivered ──".to_string());
        }
    } else if wf.sessions.is_empty() {
        lines.push(sep);
        lines.push("💬 WhatsApp Chat: Ready".to_string());
        lines.push("  Enter a feature prompt above and press Enter to launch the 3-session pipeline.".to_string());
    }

    lines
}
