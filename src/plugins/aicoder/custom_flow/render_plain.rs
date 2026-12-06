use crate::flow_canvas::card::CardKind;
use crate::ui::icons::{GLYPH_BULLET_ACTIVE, GLYPH_BULLET_INACTIVE};

use super::super::wrap_text_line;
use super::AddFlowWorkflow;

impl AddFlowWorkflow {
    pub fn render_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        cursor_pos: usize,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        let flow_label = match self.current_flow_filename {
            Some(ref fname) => format!(" [{}]", fname),
            None => " [Blank Canvas]".to_string(),
        };
        lines.push(format!("Flow{}", flow_label));
        lines.push(sep.clone());

        if self.is_expanded {
            lines.push("  [+ Flow]".to_string());
            lines.push("Saved Flows (flows/): [<N> New, ↑/↓ Switch]".to_string());
            if self.saved_flows.is_empty() {
                lines.push("  (No saved flows yet)".to_string());
            } else {
                for flow in &self.saved_flows {
                    let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                    let marker = if is_cur { GLYPH_BULLET_ACTIVE } else { GLYPH_BULLET_INACTIVE };
                    let active_tag = if is_cur { " [Active]" } else { "" };
                    let card_desc = if flow.card_count == 1 {
                        "1 card".to_string()
                    } else {
                        format!("{} cards", flow.card_count)
                    };
                    lines.push(format!("  {} {} ({}){}", marker, flow.filename, card_desc, active_tag));
                }
            }
            lines.push(sep);
        }

        lines.extend(self.render_card_details(max_w, is_editing, cursor_pos));
        lines
    }

    pub fn render_card_details(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        if self.canvas.cards.is_empty() {
            lines.push("Blank Canvas • 0 Cards".to_string());
            lines.push("  [+ Flow]".to_string());
            return lines;
        }

        if self.canvas.is_renaming() {
            lines.push("Rename Card:".to_string());
            lines.push(format!("> [{}_]", self.canvas.rename_input));
            lines.push("Press <Enter> to save, <Esc> to cancel".to_string());
            lines.push(sep.clone());
        }
        if let Some(card) = self.canvas.selected_card() {
            let kind_suffix = match card.card_kind {
                CardKind::Task => String::new(),
                kind => format!(" {}", kind.label()),
            };
            lines.push(format!("Card{} ({}):", kind_suffix, card.payload_kind.label()));
            if card.is_loop_container() {
                let inner_names: Vec<String> = card.inner_cards.iter().map(|c| c.title.clone()).collect();
                let mode = if card.inner_edges.is_empty() { "parallel" } else { "linked" };
                let contains_line = format!(
                    "Contains ({} {}): {}",
                    card.inner_cards.len(),
                    mode,
                    inner_names.join(", ")
                );
                lines.extend(wrap_text_line(&contains_line, max_w));
            } else if let Some(parent_id) = self.canvas.parent_loop_id_of(&card.id) {
                let parent_title = self
                    .canvas
                    .get_card(&parent_id)
                    .map(|c| c.title.as_str())
                    .unwrap_or(parent_id.as_str());
                lines.extend(wrap_text_line(&format!("Inside Loop: [{}]", parent_title), max_w));
            }
            if self.prompt_input.is_empty() && !is_editing {
                let hint = format!(
                    "Enter card {} (Press <e> to type)...",
                    card.payload_kind.label().to_lowercase()
                );
                lines.extend(wrap_text_line(&hint, max_w));
            } else {
                lines.extend(wrap_text_line(&format!("> {}", self.prompt_input), max_w));
            }

            if !card.response.is_empty() {
                lines.push(sep);
                lines.push("Output:".to_string());
                for r_line in card.response.lines().take(8) {
                    lines.extend(wrap_text_line(r_line, max_w));
                }
            }
        }

        lines
    }
}
