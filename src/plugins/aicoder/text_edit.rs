use crate::shared::prompt_cursor::{
    prompt_move_down, prompt_move_end, prompt_move_home, prompt_move_up,
};
use crate::shared::text_input::{prompt_backspace, prompt_delete, prompt_insert_char};

use super::openai::ChatMessage;
use super::{AiCoderPlugin, CustomFlowWorkflow};

/// Cleans raw agent responses by stripping verbose system/plan boilerplates,
/// leaving clean conversational assistant text like in VS Code Copilot.
pub fn clean_chat_response(raw: &str) -> String {
    let mut cleaned_lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("### AI Agent Execution")
            || trimmed.starts_with("◎ User Task:")
            || trimmed.starts_with("🎯 User Task:")
            || trimmed.starts_with("Context Target:")
            || trimmed.starts_with("▤ Autonomous Execution Plan:")
            || trimmed.starts_with("📋 Autonomous Execution Plan:")
            || trimmed.starts_with("1. [Analyzed]")
            || trimmed.starts_with("2. [Refactored]")
            || trimmed.starts_with("3. [Verified]")
            || trimmed.starts_with("◈ Applied Changes:")
            || trimmed.starts_with("💻 Applied Changes:")
            || trimmed.starts_with("✓ Status: Agent task successfully completed.")
            || trimmed.starts_with("✅ Status: Agent task successfully completed.")
        {
            continue;
        }
        cleaned_lines.push(line);
    }

    let mut start = 0;
    while start < cleaned_lines.len() && cleaned_lines[start].trim().is_empty() {
        start += 1;
    }
    let mut end = cleaned_lines.len();
    while end > start && cleaned_lines[end - 1].trim().is_empty() {
        end -= 1;
    }

    if start >= end {
        raw.trim().to_string()
    } else {
        cleaned_lines[start..end].join("\n")
    }
}

impl AiCoderPlugin {
    pub fn start_renaming_flow(&mut self, flow_name: &str) {
        let clean = flow_name.strip_suffix(".json").unwrap_or(flow_name);
        self.flow_rename_input = clean.to_string();
        self.flow_rename_target = Some(flow_name.to_string());
        self.is_renaming_flow = true;
    }

    pub fn cancel_renaming_flow(&mut self) {
        self.is_renaming_flow = false;
        self.flow_rename_input.clear();
        self.flow_rename_target = None;
    }

    pub fn confirm_renaming_flow(&mut self) -> Option<String> {
        let trimmed = self.flow_rename_input.trim();
        if trimmed.is_empty() {
            self.cancel_renaming_flow();
            return None;
        }
        let target = self.flow_rename_target.clone().unwrap_or_default();
        let new_name = trimmed.to_string();
        let result = self.custom_flow_workflow.rename_flow(&target, &new_name);
        self.is_renaming_flow = false;
        self.flow_rename_input.clear();
        self.flow_rename_target = None;
        result
    }

    /// Extract cumulative session history as OpenAI ChatMessages
    pub fn get_session_history(&self) -> Vec<ChatMessage> {
        let mut history = Vec::new();
        for turn in &self.chat_history {
            history.push(ChatMessage {
                role: "user".to_string(),
                content: turn.user_query.clone(),
            });
            history.push(ChatMessage {
                role: "assistant".to_string(),
                content: turn.assistant_response.clone(),
            });
        }
        history
    }

    /// Reset session history to start a fresh, empty conversation session
    pub fn clear_session(&mut self) {
        self.chat_history.clear();
        self.ask_input.clear();
        self.ask_cursor = 0;
        let mut new_wf = CustomFlowWorkflow::new();
        new_wf.set_cwd(&self.cwd);
        self.custom_flow_workflow = new_wf;
        self.is_editing_custom_flow = false;
        self.custom_flow_cursor = 0;
        self.response.clear();
        self.response_lines.clear();
        self.status = "New Session (History Cleared)".to_string();
    }

    /// Returns the total number of lines rendered for the current view and width
    pub fn total_lines_count(&self, width: u16) -> usize {
        use crate::plugins::SidebarPlugin;
        let w = if width > 2 {
            width
        } else {
            self.last_render_width
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(20)
        };
        self.render_styled_lines(w).len()
    }

    /// Automatically scroll to the latest message and input field at the bottom
    pub fn scroll_to_bottom(&mut self) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(4);
        self.selected = max_selectable;
    }

    pub fn set_response(&mut self, text: String) {
        self.response = text.clone();
        self.response_lines = text.lines().map(|s| s.to_string()).collect();
    }

    pub fn custom_flow_insert_char(&mut self, c: char) {
        prompt_insert_char(
            &mut self.custom_flow_workflow.prompt_input,
            &mut self.custom_flow_cursor,
            c,
        );
        self.custom_flow_workflow.sync_prompt_to_selected();
    }

    pub fn custom_flow_backspace(&mut self) {
        prompt_backspace(
            &mut self.custom_flow_workflow.prompt_input,
            &mut self.custom_flow_cursor,
        );
        self.custom_flow_workflow.sync_prompt_to_selected();
    }

    pub fn custom_flow_delete(&mut self) {
        prompt_delete(
            &mut self.custom_flow_workflow.prompt_input,
            &mut self.custom_flow_cursor,
        );
        self.custom_flow_workflow.sync_prompt_to_selected();
    }

    pub fn custom_flow_move_left(&mut self) {
        self.custom_flow_cursor = self.custom_flow_cursor.saturating_sub(1);
    }

    pub fn custom_flow_move_right(&mut self) {
        let count = self.custom_flow_workflow.prompt_input.chars().count();
        self.custom_flow_cursor = (self.custom_flow_cursor + 1).min(count);
    }

    pub fn custom_flow_move_up(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_up(
            &self.custom_flow_workflow.prompt_input,
            self.custom_flow_cursor,
            width.saturating_sub(2),
        );
    }

    pub fn custom_flow_move_down(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_down(
            &self.custom_flow_workflow.prompt_input,
            self.custom_flow_cursor,
            width.saturating_sub(2),
        );
    }

    pub fn custom_flow_move_home(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_home(
            &self.custom_flow_workflow.prompt_input,
            self.custom_flow_cursor,
            width.saturating_sub(2),
        );
    }

    pub fn custom_flow_move_end(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_end(
            &self.custom_flow_workflow.prompt_input,
            self.custom_flow_cursor,
            width.saturating_sub(2),
        );
    }

    pub fn ask_insert_char(&mut self, c: char) {
        prompt_insert_char(&mut self.ask_input, &mut self.ask_cursor, c);
    }

    pub fn ask_backspace(&mut self) {
        prompt_backspace(&mut self.ask_input, &mut self.ask_cursor);
    }

    pub fn ask_delete(&mut self) {
        prompt_delete(&mut self.ask_input, &mut self.ask_cursor);
    }

    pub fn ask_move_left(&mut self) {
        self.ask_cursor = self.ask_cursor.saturating_sub(1);
    }

    pub fn ask_move_right(&mut self) {
        let count = self.ask_input.chars().count();
        self.ask_cursor = (self.ask_cursor + 1).min(count);
    }

    pub fn ask_move_up(&mut self, wrap_width: usize) {
        self.ask_cursor = prompt_move_up(&self.ask_input, self.ask_cursor, wrap_width.saturating_sub(2));
    }

    pub fn ask_move_down(&mut self, wrap_width: usize) {
        self.ask_cursor = prompt_move_down(&self.ask_input, self.ask_cursor, wrap_width.saturating_sub(2));
    }

    pub fn ask_move_home(&mut self, wrap_width: usize) {
        self.ask_cursor = prompt_move_home(&self.ask_input, self.ask_cursor, wrap_width.saturating_sub(2));
    }

    pub fn ask_move_end(&mut self, wrap_width: usize) {
        self.ask_cursor = prompt_move_end(&self.ask_input, self.ask_cursor, wrap_width.saturating_sub(2));
    }
}
