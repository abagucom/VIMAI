use crate::ui::icons::{
    GLYPH_BULLET_ACTIVE, GLYPH_BULLET_INACTIVE, GLYPH_CHEVRON_CLOSED, GLYPH_CHEVRON_OPEN,
    ICON_AICODER, MARKER_SELECTED, MARKER_UNSELECTED,
};

use super::text_edit::clean_chat_response;
use super::{
    compute_prompt_visual_lines, find_cursor_visual_pos, wrap_text_line, AiCoderPlugin,
    AiCoderSection, ChatTurnItem,
};

impl AiCoderPlugin {
    pub(super) fn render_plain(&self, width: u16) -> Vec<String> {
        let max_w = if width > 2 { width as usize } else { 40 };
        self.last_render_width
            .store(max_w as u16, std::sync::atomic::Ordering::Relaxed);
        let sep = "─".repeat(max_w.min(50));

        let mut lines = Vec::new();
        let header = format!("{} AI Coder ({})", ICON_AICODER, self.client.model);
        lines.extend(wrap_text_line(&header, max_w));
        lines.extend(wrap_text_line(&format!("Status: [{}]", self.status), max_w));
        lines.push(sep.clone());

        let flow_arrow = if self.custom_flow_workflow.is_expanded {
            format!("{} ", GLYPH_CHEVRON_OPEN)
        } else {
            format!("{} ", GLYPH_CHEVRON_CLOSED)
        };
        let is_flow_active = self.active_section == AiCoderSection::AddFlow;
        let flow_marker = if self.selected == 0 {
            MARKER_SELECTED
        } else {
            MARKER_UNSELECTED
        };
        let flow_active_marker = if is_flow_active { "*" } else { "" };
        lines.push(format!("{}{}[1] Flow{}", flow_marker, flow_arrow, flow_active_marker));

        if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty()
        {
            let new_flow_marker = if self.selected == 1 {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            lines.push(format!("{}  [+ Flow]", new_flow_marker));

            for (f_idx, flow) in self.custom_flow_workflow.saved_flows.iter().enumerate() {
                let marker = if self.selected == 2 + f_idx {
                    MARKER_SELECTED
                } else {
                    MARKER_UNSELECTED
                };
                let is_cur = self.custom_flow_workflow.current_flow_filename.as_deref()
                    == Some(&flow.filename);
                let bullet = if is_cur {
                    GLYPH_BULLET_ACTIVE
                } else {
                    GLYPH_BULLET_INACTIVE
                };
                let active_tag = if is_cur { " [Active]" } else { "" };
                let card_desc = if flow.card_count == 1 {
                    "1 card".to_string()
                } else {
                    format!("{} cards", flow.card_count)
                };
                if self.is_renaming_flow
                    && self.flow_rename_target.as_deref() == Some(&flow.filename)
                {
                    lines.push(format!("{}    Rename Flow: [{}_]", marker, self.flow_rename_input));
                } else {
                    lines.push(format!(
                        "{}    {} {} ({}){}",
                        marker, bullet, flow.filename, card_desc, active_tag
                    ));
                }
            }
        } else if self.is_renaming_flow {
            lines.push(format!("    Rename Flow: [{}_]", self.flow_rename_input));
        }

        let other_sections = [
            (AiCoderSection::Summarize, "[2] Summarize"),
            (AiCoderSection::Explain, "[3] Explain"),
            (AiCoderSection::UnitTests, "[4] Add Missing Unit Tests"),
            (AiCoderSection::Ask, "[5] Ask"),
        ];
        for (section, label) in other_sections {
            let item_idx = self.index_for_section(section);
            let marker = if self.selected == item_idx {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let active_marker = if self.active_section == section { "*" } else { "" };
            lines.push(format!("{}{}{}", marker, label, active_marker));
        }

        lines.push(sep.clone());

        if self.active_section == AiCoderSection::Ask {
            lines.push("Ask".to_string());
            if let Some(ref file) = self.active_file {
                lines.push(format!(
                    "Target: {}",
                    file.file_name().unwrap_or_default().to_string_lossy()
                ));
            }

            let ask_turns: Vec<&ChatTurnItem> = self
                .chat_history
                .iter()
                .filter(|t| t.section == AiCoderSection::Ask)
                .collect();
            for turn in &ask_turns {
                lines.push(sep.clone());
                lines.extend(wrap_text_line(&format!("> {}", turn.user_query), max_w));
                lines.push(String::new());
                for r_line in clean_chat_response(&turn.assistant_response).lines() {
                    lines.extend(wrap_text_line(r_line, max_w));
                }
            }

            lines.push(sep);
            if self.ask_input.is_empty() && !self.is_editing_ask {
                lines.push("Ask a question...".to_string());
            } else {
                let prompt_width = max_w.saturating_sub(2).max(10);
                let visual_lines = compute_prompt_visual_lines(&self.ask_input, prompt_width);
                let (cursor_line, cursor_col) =
                    find_cursor_visual_pos(&visual_lines, self.ask_cursor);
                for (idx, v_line) in visual_lines.iter().enumerate() {
                    let prefix = if idx == 0 { MARKER_SELECTED } else { MARKER_UNSELECTED };
                    if self.is_editing_ask && idx == cursor_line {
                        let chars: Vec<char> = v_line.text.chars().collect();
                        let before: String = chars.iter().take(cursor_col).collect();
                        let after: String = chars.iter().skip(cursor_col).collect();
                        lines.push(format!("{}{}_{}", prefix, before, after));
                    } else {
                        lines.push(format!("{}{}", prefix, v_line.text));
                    }
                }
            }
        } else if self.active_section == AiCoderSection::AddFlow {
            lines.extend(self.custom_flow_workflow.render_card_details(
                max_w,
                self.is_editing_custom_flow,
                self.custom_flow_cursor,
            ));
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::AddFlow => "Flow (Live Canvas in Editor)",
            };
            let session_info = if self.chat_history.len() > 1 {
                format!(" [Session Turn: {}]", self.chat_history.len())
            } else {
                String::new()
            };
            lines.extend(wrap_text_line(
                &format!("Active Mode: {}{}", prompt_desc, session_info),
                max_w,
            ));

            let section_response = self
                .chat_history
                .iter()
                .rev()
                .find(|t| t.section == self.active_section)
                .map(|t| t.assistant_response.as_str())
                .or_else(|| {
                    (self.active_section == AiCoderSection::Summarize && !self.response.is_empty())
                        .then_some(self.response.as_str())
                });

            if let Some(resp) = section_response {
                lines.push(sep);
                lines.push("Response:".to_string());
                for r_line in resp.lines() {
                    lines.extend(wrap_text_line(r_line, max_w));
                }
            }
        }

        lines
    }
}
