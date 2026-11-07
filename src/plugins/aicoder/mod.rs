pub mod add_feature;
pub mod custom_flow;
pub mod openai;
pub mod prompts;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::flow_canvas::card::{ExecutionKind, SessionKind};
use crate::plugins::{SidebarCommand, SidebarPlugin};
pub use add_feature::{
    AddFeatureSessionData, AddFeatureStage, AddFeatureTurn, AddFeatureViewMode, AddFeatureWorkflow,
    ProcessIsland,
};
pub use custom_flow::CustomFlowWorkflow;
pub use openai::{AiCoderSection, DummyOpenAiClient};
pub use prompts::PromptBook;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurnItem {
    pub section: AiCoderSection,
    pub user_query: String,
    pub assistant_response: String,
}

pub struct AiCoderPlugin {
    pub cwd: PathBuf,
    pub active_file: Option<PathBuf>,
    pub client: DummyOpenAiClient,
    pub selected: usize,               // 0: Summarize, 1: Explain, 2: UnitTests, 3: Ask, 4: AddFeature, 5: CustomFlow
    pub active_section: AiCoderSection,
    pub ask_input: String,             // Custom writable question field for Ask section
    pub ask_cursor: usize,
    pub is_editing_ask: bool,
    pub add_feature_input: String,     // Custom writable field for Add Feature section
    pub add_feature_cursor: usize,
    pub is_editing_add_feature: bool,
    pub add_feature_workflow: AddFeatureWorkflow,
    pub custom_flow_workflow: CustomFlowWorkflow,
    pub is_editing_custom_flow: bool,
    pub custom_flow_cursor: usize,
    pub chat_history: Vec<ChatTurnItem>, // Preserves past requests and responses in active session
    pub response: String,
    pub response_lines: Vec<String>,
    pub status: String,
    pub last_render_width: std::sync::atomic::AtomicU16,
}

impl AiCoderPlugin {
    pub fn new(cwd: &Path, config: &Config) -> Self {
        let model = config
            .explorer
            .ai_commit
            .as_ref()
            .map(|a| a.model.clone());
        let client = DummyOpenAiClient::new(model);

        Self {
            cwd: cwd.to_path_buf(),
            active_file: None,
            client,
            selected: 0,
            active_section: AiCoderSection::Summarize,
            ask_input: String::new(),
            ask_cursor: 0,
            is_editing_ask: false,
            add_feature_input: String::new(),
            add_feature_cursor: 0,
            is_editing_add_feature: false,
            add_feature_workflow: AddFeatureWorkflow::new(),
            custom_flow_workflow: CustomFlowWorkflow::new(),
            is_editing_custom_flow: false,
            custom_flow_cursor: 0,
            chat_history: Vec::new(),
            response: String::new(),
            response_lines: Vec::new(),
            status: "Ready".to_string(),
            last_render_width: std::sync::atomic::AtomicU16::new(40),
        }
    }

    /// Extract cumulative session history as OpenAI ChatMessages
    pub fn get_session_history(&self) -> Vec<crate::plugins::aicoder::openai::ChatMessage> {
        let mut history = Vec::new();
        for turn in &self.chat_history {
            history.push(crate::plugins::aicoder::openai::ChatMessage {
                role: "user".to_string(),
                content: turn.user_query.clone(),
            });
            history.push(crate::plugins::aicoder::openai::ChatMessage {
                role: "assistant".to_string(),
                content: turn.assistant_response.clone(),
            });
        }
        history
    }

    /// Reset session history to start a fresh, empty conversation session
    pub fn clear_session(&mut self) {
        self.chat_history.clear();
        self.add_feature_workflow.sessions.clear();
        self.add_feature_workflow.is_completed = false;
        self.add_feature_input.clear();
        self.add_feature_cursor = 0;
        self.ask_input.clear();
        self.ask_cursor = 0;
        self.custom_flow_workflow = CustomFlowWorkflow::new();
        self.is_editing_custom_flow = false;
        self.custom_flow_cursor = 0;
        self.response.clear();
        self.response_lines.clear();
        self.status = "New Session (History Cleared)".to_string();
    }

    /// Returns the total number of lines rendered for the current view and width
    pub fn total_lines_count(&self, width: u16) -> usize {
        let w = if width > 2 {
            width
        } else {
            self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20)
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

    pub fn run_active_section(&mut self) -> Vec<SidebarCommand> {
        let target_file = self.active_file.as_deref().or_else(|| {
            None
        });
        let history = self.get_session_history();

        match self.active_section {
            AiCoderSection::Summarize => {
                let query = match target_file {
                    Some(f) => format!("Summarize code in {}", f.file_name().unwrap_or_default().to_string_lossy()),
                    None => "Summarize code in workspace".to_string(),
                };
                let resp = self.client.complete_with_history(
                    AiCoderSection::Summarize,
                    None,
                    target_file,
                    &history,
                );
                self.chat_history.push(ChatTurnItem {
                    section: AiCoderSection::Summarize,
                    user_query: query,
                    assistant_response: resp.clone(),
                });
                self.set_response(resp);
                self.status = "Summary Generated".to_string();
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Code summary generated".to_string(),
                    ),
                ]
            }
            AiCoderSection::Explain => {
                let query = match target_file {
                    Some(f) => format!("Explain code step-by-step in {}", f.file_name().unwrap_or_default().to_string_lossy()),
                    None => "Explain code step-by-step in workspace".to_string(),
                };
                let resp = self.client.complete_with_history(
                    AiCoderSection::Explain,
                    None,
                    target_file,
                    &history,
                );
                self.chat_history.push(ChatTurnItem {
                    section: AiCoderSection::Explain,
                    user_query: query,
                    assistant_response: resp.clone(),
                });
                self.set_response(resp);
                self.status = "Code Explained".to_string();
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Code explanation generated".to_string(),
                    ),
                ]
            }
            AiCoderSection::UnitTests => {
                let query = match target_file {
                    Some(f) => format!("Generate missing unit tests for {}", f.file_name().unwrap_or_default().to_string_lossy()),
                    None => "Generate missing unit tests for workspace".to_string(),
                };
                let resp = self.client.complete_with_history(
                    AiCoderSection::UnitTests,
                    None,
                    target_file,
                    &history,
                );
                self.chat_history.push(ChatTurnItem {
                    section: AiCoderSection::UnitTests,
                    user_query: query,
                    assistant_response: resp.clone(),
                });
                self.set_response(resp);
                self.status = "Unit Tests Generated".to_string();
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Missing unit tests generated".to_string(),
                    ),
                ]
            }
            AiCoderSection::Ask => {
                let trimmed = self.ask_input.trim_end();
                if trimmed.is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Question cannot be empty. Please enter a question.".to_string(),
                    )];
                }
                let question = trimmed.to_string();
                self.ask_input.clear();
                self.ask_cursor = 0;
                let resp = self.client.complete_with_history(
                    AiCoderSection::Ask,
                    Some(&question),
                    target_file,
                    &history,
                );
                self.chat_history.push(ChatTurnItem {
                    section: AiCoderSection::Ask,
                    user_query: question,
                    assistant_response: resp.clone(),
                });
                self.set_response(resp);
                self.status = "Answer Generated".to_string();
                self.scroll_to_bottom();
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Copilot answered question".to_string(),
                    ),
                ]
            }
            AiCoderSection::AddFeature => {
                let trimmed = self.add_feature_input.trim_end();
                if trimmed.is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Prompt cannot be empty. Please enter a feature request.".to_string(),
                    )];
                }
                let prompt = trimmed.to_string();
                self.add_feature_input.clear();
                self.add_feature_cursor = 0;

                if self.add_feature_workflow.sessions.is_empty() {
                    self.add_feature_workflow.execute_pipeline(
                        &prompt,
                        &self.client,
                        target_file,
                    );
                } else {
                    self.add_feature_workflow.execute_turn(
                        &prompt,
                        &self.client,
                        target_file,
                    );
                }

                self.status = "Add Feature Pipeline Completed ✅".to_string();
                let all_responses: Vec<String> = self
                    .add_feature_workflow
                    .sessions
                    .iter()
                    .flat_map(|s| s.turns.iter().map(|t| t.response.clone()))
                    .collect();
                self.set_response(all_responses.join("\n\n"));
                self.scroll_to_bottom();
                vec![
                    SidebarCommand::RunFlowPipeline,
                    SidebarCommand::SetStatus(
                        "AI Coder: Feature request completed. Scrolled to latest response.".to_string(),
                    ),
                ]
            }
            AiCoderSection::CustomFlow => {
                let mut history = self.get_session_history();
                self.custom_flow_workflow.execute_pipeline(&self.client, target_file, &mut history);
                self.status = "Custom Flow Pipeline Executed ✅".to_string();
                if let Some(ref res) = self.custom_flow_workflow.last_execution_result {
                    self.set_response(res.clone());
                }
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Custom Flow pipeline executed.".to_string(),
                    ),
                ]
            }
        }
    }

    pub fn update_navigation_selection(&mut self, new_selected: usize) -> Vec<SidebarCommand> {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        let clamped = new_selected.min(max_selectable);
        self.selected = clamped;

        if clamped <= 5 {
            self.active_section = match clamped {
                0 => AiCoderSection::Summarize,
                1 => AiCoderSection::Explain,
                2 => AiCoderSection::UnitTests,
                3 => AiCoderSection::Ask,
                4 => AiCoderSection::AddFeature,
                5 => AiCoderSection::CustomFlow,
                _ => self.active_section,
            };
            self.is_editing_ask = false;
            self.is_editing_add_feature = false;
            self.is_editing_custom_flow = false;

            if self.active_section == AiCoderSection::CustomFlow {
                vec![SidebarCommand::OpenCustomFlowCanvas]
            } else if self.active_section == AiCoderSection::AddFeature {
                vec![SidebarCommand::OpenFlowCanvas]
            } else {
                vec![SidebarCommand::CloseFlowCanvas]
            }
        } else {
            if self.active_section == AiCoderSection::CustomFlow {
                vec![SidebarCommand::OpenCustomFlowCanvas]
            } else if self.active_section == AiCoderSection::AddFeature {
                vec![SidebarCommand::OpenFlowCanvas]
            } else {
                vec![SidebarCommand::CloseFlowCanvas]
            }
        }
    }

    pub fn custom_flow_insert_char(&mut self, c: char) {
        prompt_insert_char(&mut self.custom_flow_workflow.prompt_input, &mut self.custom_flow_cursor, c);
        self.custom_flow_workflow.sync_prompt_to_selected();
    }

    pub fn custom_flow_backspace(&mut self) {
        prompt_backspace(&mut self.custom_flow_workflow.prompt_input, &mut self.custom_flow_cursor);
        self.custom_flow_workflow.sync_prompt_to_selected();
    }

    pub fn custom_flow_delete(&mut self) {
        prompt_delete(&mut self.custom_flow_workflow.prompt_input, &mut self.custom_flow_cursor);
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
        self.custom_flow_cursor = prompt_move_up(&self.custom_flow_workflow.prompt_input, self.custom_flow_cursor, width.saturating_sub(2));
    }

    pub fn custom_flow_move_down(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_down(&self.custom_flow_workflow.prompt_input, self.custom_flow_cursor, width.saturating_sub(2));
    }

    pub fn custom_flow_move_home(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_home(&self.custom_flow_workflow.prompt_input, self.custom_flow_cursor, width.saturating_sub(2));
    }

    pub fn custom_flow_move_end(&mut self, width: usize) {
        self.custom_flow_cursor = prompt_move_end(&self.custom_flow_workflow.prompt_input, self.custom_flow_cursor, width.saturating_sub(2));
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

    pub fn add_feature_insert_char(&mut self, c: char) {
        prompt_insert_char(&mut self.add_feature_input, &mut self.add_feature_cursor, c);
    }

    pub fn add_feature_backspace(&mut self) {
        prompt_backspace(&mut self.add_feature_input, &mut self.add_feature_cursor);
    }

    pub fn add_feature_delete(&mut self) {
        prompt_delete(&mut self.add_feature_input, &mut self.add_feature_cursor);
    }

    pub fn add_feature_move_left(&mut self) {
        self.add_feature_cursor = self.add_feature_cursor.saturating_sub(1);
    }

    pub fn add_feature_move_right(&mut self) {
        let count = self.add_feature_input.chars().count();
        self.add_feature_cursor = (self.add_feature_cursor + 1).min(count);
    }

    pub fn add_feature_move_up(&mut self, wrap_width: usize) {
        self.add_feature_cursor = prompt_move_up(&self.add_feature_input, self.add_feature_cursor, wrap_width.saturating_sub(2));
    }

    pub fn add_feature_move_down(&mut self, wrap_width: usize) {
        self.add_feature_cursor = prompt_move_down(&self.add_feature_input, self.add_feature_cursor, wrap_width.saturating_sub(2));
    }

    pub fn add_feature_move_home(&mut self, wrap_width: usize) {
        self.add_feature_cursor = prompt_move_home(&self.add_feature_input, self.add_feature_cursor, wrap_width.saturating_sub(2));
    }

    pub fn add_feature_move_end(&mut self, wrap_width: usize) {
        self.add_feature_cursor = prompt_move_end(&self.add_feature_input, self.add_feature_cursor, wrap_width.saturating_sub(2));
    }
}

/// Wraps a single line of text so that its display width does not exceed `max_width`.
/// Preserves markdown list indentation and bullets.
pub fn wrap_text_line(line: &str, max_width: usize) -> Vec<String> {
    let max_width = max_width.max(15);
    let trimmed = line.trim();

    if trimmed.is_empty() {
        return vec![String::new()];
    }

    if line.width() <= max_width {
        return vec![line.to_string()];
    }

    // Detect bullet or numbered list prefixes for hanging indentation
    let (prefix, cont_indent_str, content): (&str, String, &str) = if let Some(rest) = line.strip_prefix("• ") {
        ("• ", "  ".to_string(), rest)
    } else if let Some(rest) = line.strip_prefix("- ") {
        ("- ", "  ".to_string(), rest)
    } else if let Some(rest) = line.strip_prefix("* ") {
        ("* ", "  ".to_string(), rest)
    } else if let Some(dot_idx) = line.find(". ") {
        let candidate = &line[..dot_idx];
        if !candidate.is_empty() && candidate.chars().all(|c| c.is_ascii_digit()) {
            let full_prefix = &line[..dot_idx + 2];
            let rest = &line[dot_idx + 2..];
            let indent = " ".repeat(full_prefix.width());
            (full_prefix, indent, rest)
        } else {
            ("", String::new(), line)
        }
    } else if let Some(rest) = line.strip_prefix("Active Mode: ") {
        ("Active Mode: ", "  ".to_string(), rest)
    } else {
        ("", String::new(), line)
    };

    let words: Vec<&str> = content.split_whitespace().collect();
    if words.is_empty() {
        return vec![line.to_string()];
    }

    let mut result = Vec::new();
    let mut current_line = String::from(prefix);
    let mut current_width = prefix.width();

    for word in words {
        let word_width = word.width();
        let space_needed = if current_line == prefix || current_line == cont_indent_str { 0 } else { 1 };

        if current_width + space_needed + word_width <= max_width {
            if space_needed > 0 {
                current_line.push(' ');
                current_width += 1;
            }
            current_line.push_str(word);
            current_width += word_width;
        } else if word_width > max_width {
            if !current_line.trim().is_empty() && current_line != prefix && current_line != cont_indent_str {
                result.push(current_line);
                current_line = format!("{}", cont_indent_str);
                current_width = cont_indent_str.width();
            }
            let mut chunk = String::new();
            let mut chunk_w = 0;
            for c in word.chars() {
                let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(1);
                if chunk_w + cw > max_width {
                    if !chunk.is_empty() {
                        result.push(chunk);
                        chunk = String::new();
                        chunk_w = 0;
                    }
                }
                chunk.push(c);
                chunk_w += cw;
            }
            if !chunk.is_empty() {
                current_line = format!("{}{}", cont_indent_str, chunk);
                current_width = cont_indent_str.width() + chunk_w;
            }
        } else {
            if !current_line.trim().is_empty() && current_line != prefix && current_line != cont_indent_str {
                result.push(current_line);
            }
            current_line = format!("{}{}", cont_indent_str, word);
            current_width = cont_indent_str.width() + word_width;
        }
    }

    if !current_line.trim().is_empty() {
        result.push(current_line);
    }

    if result.is_empty() {
        vec![line.to_string()]
    } else {
        result
    }
}

/// Cleans raw agent responses by stripping verbose system/plan boilerplates,
/// leaving clean conversational assistant text like in VS Code Copilot.
pub fn clean_chat_response(raw: &str) -> String {
    let mut cleaned_lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("### AI Agent Execution")
            || trimmed.starts_with("🎯 User Task:")
            || trimmed.starts_with("Context Target:")
            || trimmed.starts_with("📋 Autonomous Execution Plan:")
            || trimmed.starts_with("1. [Analyzed]")
            || trimmed.starts_with("2. [Refactored]")
            || trimmed.starts_with("3. [Verified]")
            || trimmed.starts_with("💻 Applied Changes:")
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptVisualLine {
    pub char_start: usize,
    pub char_end: usize,
    pub text: String,
}

pub fn compute_prompt_visual_lines(text: &str, wrap_width: usize) -> Vec<PromptVisualLine> {
    let wrap_w = wrap_width.max(10);
    if text.is_empty() {
        return vec![PromptVisualLine {
            char_start: 0,
            char_end: 0,
            text: String::new(),
        }];
    }

    let mut visual_lines = Vec::new();
    let mut global_char_idx = 0;
    let paragraphs: Vec<&str> = text.split('\n').collect();

    for (p_idx, para) in paragraphs.iter().enumerate() {
        if p_idx > 0 {
            // Count the '\n' character between paragraphs
            global_char_idx += 1;
        }
        let para_chars: Vec<char> = para.chars().collect();
        if para_chars.is_empty() {
            visual_lines.push(PromptVisualLine {
                char_start: global_char_idx,
                char_end: global_char_idx,
                text: String::new(),
            });
            continue;
        }

        let mut idx = 0;
        while idx < para_chars.len() {
            let line_start = global_char_idx + idx;
            let mut line_end_idx = idx;
            let mut cur_w = 0;
            let mut last_space = None;

            while line_end_idx < para_chars.len() {
                let ch = para_chars[line_end_idx];
                let ch_w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
                if cur_w + ch_w > wrap_w && line_end_idx > idx {
                    break;
                }
                cur_w += ch_w;
                if ch == ' ' {
                    last_space = Some(line_end_idx);
                }
                line_end_idx += 1;
            }

            let break_at = if line_end_idx < para_chars.len() {
                if let Some(sp) = last_space {
                    if sp > idx {
                        sp + 1
                    } else {
                        line_end_idx
                    }
                } else {
                    line_end_idx
                }
            } else {
                line_end_idx
            };

            let line_str: String = para_chars[idx..break_at].iter().collect();
            let line_end = global_char_idx + break_at;
            visual_lines.push(PromptVisualLine {
                char_start: line_start,
                char_end: line_end,
                text: line_str,
            });
            idx = break_at;
        }
        global_char_idx += para_chars.len();
    }

    if visual_lines.is_empty() {
        vec![PromptVisualLine {
            char_start: 0,
            char_end: 0,
            text: String::new(),
        }]
    } else {
        visual_lines
    }
}

pub fn find_cursor_visual_pos(visual_lines: &[PromptVisualLine], cursor: usize) -> (usize, usize) {
    if visual_lines.is_empty() {
        return (0, 0);
    }
    for (i, line) in visual_lines.iter().enumerate() {
        let is_last = i + 1 == visual_lines.len();
        if is_last
            || cursor < line.char_end
            || (i + 1 < visual_lines.len() && cursor < visual_lines[i + 1].char_start)
        {
            let col = cursor
                .saturating_sub(line.char_start)
                .min(line.char_end.saturating_sub(line.char_start));
            return (i, col);
        }
    }
    let last_idx = visual_lines.len() - 1;
    let col = cursor
        .saturating_sub(visual_lines[last_idx].char_start)
        .min(visual_lines[last_idx].char_end.saturating_sub(visual_lines[last_idx].char_start));
    (last_idx, col)
}

pub fn prompt_move_up(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, cur_col) = find_cursor_visual_pos(&lines, cursor);
    if cur_line > 0 {
        let target_line = &lines[cur_line - 1];
        let target_len = target_line.char_end.saturating_sub(target_line.char_start);
        target_line.char_start + cur_col.min(target_len)
    } else {
        lines[0].char_start
    }
}

pub fn prompt_move_down(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, cur_col) = find_cursor_visual_pos(&lines, cursor);
    if cur_line + 1 < lines.len() {
        let target_line = &lines[cur_line + 1];
        let target_len = target_line.char_end.saturating_sub(target_line.char_start);
        target_line.char_start + cur_col.min(target_len)
    } else {
        lines[lines.len() - 1].char_end
    }
}

pub fn prompt_move_home(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, _cur_col) = find_cursor_visual_pos(&lines, cursor);
    let target = lines[cur_line].char_start;
    if cursor == target && cur_line > 0 {
        0
    } else {
        target
    }
}

pub fn prompt_move_end(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, _cur_col) = find_cursor_visual_pos(&lines, cursor);
    let target = lines[cur_line].char_end;
    let total_chars = text.chars().count();
    if cursor == target && cur_line + 1 < lines.len() {
        total_chars
    } else {
        target
    }
}

pub fn prompt_insert_char(text: &mut String, cursor: &mut usize, c: char) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    let byte_offset = text
        .char_indices()
        .nth(clamped)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    text.insert(byte_offset, c);
    *cursor = clamped + 1;
}

pub fn prompt_backspace(text: &mut String, cursor: &mut usize) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    if clamped > 0 {
        let remove_idx = clamped - 1;
        if let Some((byte_offset, ch)) = text.char_indices().nth(remove_idx) {
            text.drain(byte_offset..byte_offset + ch.len_utf8());
            *cursor = remove_idx;
        }
    }
}

pub fn prompt_delete(text: &mut String, cursor: &mut usize) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    if clamped < total_chars {
        if let Some((byte_offset, ch)) = text.char_indices().nth(clamped) {
            text.drain(byte_offset..byte_offset + ch.len_utf8());
        }
    }
}

impl SidebarPlugin for AiCoderPlugin {
    fn id(&self) -> &'static str {
        "aicoder"
    }

    fn label(&self) -> &'static str {
        "aicoder"
    }

    fn icon(&self) -> &'static str {
        "🤖"
    }

    fn command_label(&self) -> String {
        "AI Coder".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 2 { width as usize } else { 40 };
        self.last_render_width.store(max_w as u16, std::sync::atomic::Ordering::Relaxed);
        let sep = "─".repeat(max_w.min(50));

        let mut lines = Vec::new();
        let header = format!("🤖 AI Coder ({})", self.client.model);
        for h_line in wrap_text_line(&header, max_w) {
            lines.push(h_line);
        }
        let status_str = format!("Status: [{}]", self.status);
        for s_line in wrap_text_line(&status_str, max_w) {
            lines.push(s_line);
        }
        lines.push(sep.clone());

        let sections = [
            (0, "[1] Summarize".to_string()),
            (1, "[2] Explain".to_string()),
            (2, "[3] Add Missing Unit Tests".to_string()),
            (3, "[4] Ask".to_string()),
            (4, "[5] Add Feature".to_string()),
            (5, "[6] Custom Flow".to_string()),
        ];

        for (idx, label) in &sections {
            let is_active = match (*idx, self.active_section) {
                (0, AiCoderSection::Summarize) => true,
                (1, AiCoderSection::Explain) => true,
                (2, AiCoderSection::UnitTests) => true,
                (3, AiCoderSection::Ask) => true,
                (4, AiCoderSection::AddFeature) => true,
                (5, AiCoderSection::CustomFlow) => true,
                _ => false,
            };
            let is_cursor = self.selected == *idx;
            let show_marker = if self.selected <= 5 {
                is_cursor
            } else {
                is_active
            };
            let marker = if show_marker { "> " } else { "  " };
            let active_marker = if is_active { "*" } else { "" };
            lines.push(format!("{}{}{}", marker, label, active_marker));
        }

        lines.push(sep.clone());

        if self.active_section == AiCoderSection::Ask {
            lines.push("Ask".to_string());
            if let Some(ref file) = self.active_file {
                let file_label = format!("Target: {}", file.file_name().unwrap_or_default().to_string_lossy());
                lines.push(file_label);
            }

            let ask_turns: Vec<&ChatTurnItem> = self
                .chat_history
                .iter()
                .filter(|t| t.section == AiCoderSection::Ask)
                .collect();

            if !ask_turns.is_empty() {
                for turn in &ask_turns {
                    lines.push(sep.clone());
                    let user_line = format!("> {}", turn.user_query);
                    for u_line in wrap_text_line(&user_line, max_w) {
                        lines.push(u_line);
                    }
                    lines.push(String::new());
                    let cleaned = clean_chat_response(&turn.assistant_response);
                    for r_line in cleaned.lines() {
                        for wrapped in wrap_text_line(r_line, max_w) {
                            lines.push(wrapped);
                        }
                    }
                }
            }

            lines.push(sep.clone());
            if self.ask_input.is_empty() && !self.is_editing_ask {
                lines.push("Ask a question...".to_string());
            } else {
                let prompt_width = max_w.saturating_sub(2).max(10);
                let visual_lines = compute_prompt_visual_lines(&self.ask_input, prompt_width);
                let (cursor_line, cursor_col) = find_cursor_visual_pos(&visual_lines, self.ask_cursor);
                for (idx, v_line) in visual_lines.iter().enumerate() {
                    let prefix = if idx == 0 { "> " } else { "  " };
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
        } else if self.active_section == AiCoderSection::AddFeature {
            let target_name = self.active_file.as_ref().map(|f| f.file_name().unwrap_or_default().to_string_lossy());
            let target_str = target_name.as_deref();
            let af_lines = self.add_feature_workflow.render_lines(
                max_w,
                &self.add_feature_input,
                self.is_editing_add_feature,
                target_str,
                self.add_feature_cursor,
            );
            lines.extend(af_lines);
        } else if self.active_section == AiCoderSection::CustomFlow {
            let cf_lines = self.custom_flow_workflow.render_lines(
                max_w,
                self.is_editing_custom_flow,
                self.custom_flow_cursor,
            );
            lines.extend(cf_lines);
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::AddFeature => "Add Feature",
                AiCoderSection::CustomFlow => "Custom Flow (Blank Canvas live in Editor)",
            };
            let session_info = if self.chat_history.len() > 1 {
                format!(" [Session Turn: {}]", self.chat_history.len())
            } else {
                String::new()
            };
            let active_mode_raw = format!("Active Mode: {}{}", prompt_desc, session_info);
            for m_line in wrap_text_line(&active_mode_raw, max_w) {
                lines.push(m_line);
            }

            let section_response = self
                .chat_history
                .iter()
                .rev()
                .find(|t| t.section == self.active_section)
                .map(|t| t.assistant_response.as_str())
                .or_else(|| {
                    if self.active_section == AiCoderSection::Summarize && !self.response.is_empty() {
                        Some(self.response.as_str())
                    } else {
                        None
                    }
                });

            if let Some(resp) = section_response {
                lines.push(sep.clone());
                lines.push("Response:".to_string());
                for r_line in resp.lines() {
                    for wrapped in wrap_text_line(r_line, max_w) {
                        lines.push(wrapped);
                    }
                }
            }
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let max_w = if width > 2 { width as usize } else { 40 };
        self.last_render_width.store(max_w as u16, std::sync::atomic::Ordering::Relaxed);
        let sep = "─".repeat(max_w.min(50));

        let mut lines = Vec::new();
        lines.push(Line::from(vec![
            Span::styled("🤖 AI Coder ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled(format!("({})", self.client.model), Style::default().fg(Color::DarkGray)),
        ]));
        let status_str = format!("Status: {}", self.status);
        for s_line in wrap_text_line(&status_str, max_w) {
            lines.push(Line::from(vec![
                Span::styled(s_line, Style::default().fg(Color::Green)),
            ]));
        }
        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(Color::DarkGray),
        )));

        let sections = [
            (0, "[1] Summarize".to_string()),
            (1, "[2] Explain".to_string()),
            (2, "[3] Add Missing Unit Tests".to_string()),
            (3, "[4] Ask".to_string()),
            (4, "[5] Add Feature".to_string()),
            (5, "[6] Custom Flow".to_string()),
        ];

        for (idx, label) in &sections {
            let is_active = match (*idx, self.active_section) {
                (0, AiCoderSection::Summarize) => true,
                (1, AiCoderSection::Explain) => true,
                (2, AiCoderSection::UnitTests) => true,
                (3, AiCoderSection::Ask) => true,
                (4, AiCoderSection::AddFeature) => true,
                (5, AiCoderSection::CustomFlow) => true,
                _ => false,
            };
            let is_cursor = self.selected == *idx;
            let show_marker = if self.selected <= 5 {
                is_cursor
            } else {
                is_active
            };
            let marker = if show_marker { "> " } else { "  " };
            let marker_style = if is_active {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else if is_cursor {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default()
            };
            let text_style = if is_active {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else if is_cursor {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            };
            let active_marker = if is_active { "*" } else { "" };
            lines.push(Line::from(vec![
                Span::styled(marker, marker_style),
                Span::styled(format!("{}{}", label, active_marker), text_style),
            ]));
        }

        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(Color::DarkGray),
        )));

        if self.active_section == AiCoderSection::Ask {
            lines.push(Line::from(Span::styled(
                "Ask",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            )));
            if let Some(ref file) = self.active_file {
                let file_label = format!("Target: {}", file.file_name().unwrap_or_default().to_string_lossy());
                lines.push(Line::from(Span::styled(
                    file_label,
                    Style::default().fg(Color::DarkGray),
                )));
            }

            let ask_turns: Vec<&ChatTurnItem> = self
                .chat_history
                .iter()
                .filter(|t| t.section == AiCoderSection::Ask)
                .collect();

            if !ask_turns.is_empty() {
                for turn in &ask_turns {
                    lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
                    let user_line = format!("> {}", turn.user_query);
                    for u_line in wrap_text_line(&user_line, max_w) {
                        lines.push(Line::from(Span::styled(
                            u_line,
                            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                        )));
                    }
                    lines.push(Line::from(Span::raw("")));
                    let cleaned = clean_chat_response(&turn.assistant_response);
                    for r_line in cleaned.lines() {
                        let style = if r_line.starts_with("```") {
                            Style::default().fg(Color::DarkGray)
                        } else if r_line.starts_with("### ") || r_line.starts_with("**") {
                            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(Color::White)
                        };
                        for wrapped in wrap_text_line(r_line, max_w) {
                            lines.push(Line::from(Span::styled(wrapped, style)));
                        }
                    }
                }
            }

            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
            if self.ask_input.is_empty() && !self.is_editing_ask {
                lines.push(Line::from(Span::styled(
                    "Ask a question...",
                    Style::default().fg(Color::DarkGray),
                )));
            } else {
                let prompt_width = max_w.saturating_sub(2).max(10);
                let visual_lines = compute_prompt_visual_lines(&self.ask_input, prompt_width);
                let (cursor_line, cursor_col) = find_cursor_visual_pos(&visual_lines, self.ask_cursor);
                for (idx, v_line) in visual_lines.iter().enumerate() {
                    let prefix = if idx == 0 { "> " } else { "  " };
                    let mut spans = Vec::new();
                    spans.push(Span::styled(
                        prefix,
                        if self.is_editing_ask {
                            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(Color::White)
                        },
                    ));

                    if self.is_editing_ask && idx == cursor_line {
                        let chars: Vec<char> = v_line.text.chars().collect();
                        let before: String = chars.iter().take(cursor_col).collect();
                        if !before.is_empty() {
                            spans.push(Span::styled(
                                before,
                                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                            ));
                        }
                        if cursor_col < chars.len() {
                            let c = chars[cursor_col];
                            let after: String = chars.iter().skip(cursor_col + 1).collect();
                            spans.push(Span::styled(
                                c.to_string(),
                                Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD),
                            ));
                            if !after.is_empty() {
                                spans.push(Span::styled(
                                    after,
                                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                                ));
                            }
                        } else {
                            spans.push(Span::styled(
                                "_",
                                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                            ));
                        }
                    } else {
                        spans.push(Span::styled(
                            v_line.text.clone(),
                            if self.is_editing_ask {
                                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                            } else {
                                Style::default().fg(Color::White)
                            },
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
        } else if self.active_section == AiCoderSection::AddFeature {
            let target_name = self.active_file.as_ref().map(|f| f.file_name().unwrap_or_default().to_string_lossy());
            let target_str = target_name.as_deref();
            let af_lines = self.add_feature_workflow.render_styled_lines(
                max_w,
                &self.add_feature_input,
                self.is_editing_add_feature,
                target_str,
                self.add_feature_cursor,
            );
            lines.extend(af_lines);
        } else if self.active_section == AiCoderSection::CustomFlow {
            let cf_lines = self.custom_flow_workflow.render_styled_lines(
                max_w,
                self.is_editing_custom_flow,
                self.custom_flow_cursor,
            );
            lines.extend(cf_lines);
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::AddFeature => "Add Feature",
                AiCoderSection::CustomFlow => "Custom Flow (Blank Canvas live in Editor)",
            };
            let session_info = if self.chat_history.len() > 1 {
                format!(" [Session Turn: {}]", self.chat_history.len())
            } else {
                String::new()
            };
            let active_mode_raw = format!("Active Mode: {}{}", prompt_desc, session_info);
            for m_line in wrap_text_line(&active_mode_raw, max_w) {
                lines.push(Line::from(Span::styled(
                    m_line,
                    Style::default().fg(Color::Yellow),
                )));
            }

            let section_response = self
                .chat_history
                .iter()
                .rev()
                .find(|t| t.section == self.active_section)
                .map(|t| t.assistant_response.as_str())
                .or_else(|| {
                    if self.active_section == AiCoderSection::Summarize && !self.response.is_empty() {
                        Some(self.response.as_str())
                    } else {
                        None
                    }
                });

            if let Some(resp) = section_response {
                lines.push(Line::from(Span::styled(
                    sep,
                    Style::default().fg(Color::DarkGray),
                )));
                lines.push(Line::from(Span::styled(
                    "Response:".to_string(),
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )));

                for r_line in resp.lines() {
                    let style = if r_line.starts_with("### ") || r_line.starts_with("**") {
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                    } else if r_line.starts_with("```") {
                        Style::default().fg(Color::DarkGray)
                    } else {
                        Style::default().fg(Color::White)
                    };
                    for wrapped in wrap_text_line(r_line, max_w) {
                        lines.push(Line::from(Span::styled(wrapped, style)));
                    }
                }
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        if self.is_editing_ask {
            let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            let prompt_lines = compute_prompt_visual_lines(&self.ask_input, width.saturating_sub(2));
            let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, self.ask_cursor);
            let total = self.total_lines_count(0);
            let prompt_start = total.saturating_sub(prompt_lines.len());
            let line_pos = (prompt_start + cursor_line).min(max_selectable);
            return Some(line_pos);
        }
        if self.is_editing_add_feature {
            let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            let prompt_lines = compute_prompt_visual_lines(&self.add_feature_input, width.saturating_sub(2));
            let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, self.add_feature_cursor);
            let total = self.total_lines_count(0);
            let prompt_start = total.saturating_sub(prompt_lines.len());
            let line_pos = (prompt_start + cursor_line).min(max_selectable);
            return Some(line_pos);
        }
        if self.is_editing_custom_flow {
            let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            let prompt_lines = compute_prompt_visual_lines(&self.custom_flow_workflow.prompt_input, width.saturating_sub(2));
            let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, self.custom_flow_cursor);
            let total = self.total_lines_count(0);
            let prompt_start = total.saturating_sub(prompt_lines.len());
            let line_pos = (prompt_start + cursor_line).min(max_selectable);
            return Some(line_pos);
        }
        Some(self.selected.min(max_selectable))
    }

    fn set_selected_index(&mut self, index: usize) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        let clamped = index.min(max_selectable);
        self.selected = clamped;
        if clamped <= 5 {
            self.active_section = match clamped {
                0 => AiCoderSection::Summarize,
                1 => AiCoderSection::Explain,
                2 => AiCoderSection::UnitTests,
                3 => AiCoderSection::Ask,
                4 => AiCoderSection::AddFeature,
                5 => AiCoderSection::CustomFlow,
                _ => self.active_section,
            };
            self.is_editing_ask = false;
            self.is_editing_add_feature = false;
            self.is_editing_custom_flow = false;
        }
    }

    fn scroll_by(&mut self, delta: i32) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        let new_idx = if delta < 0 {
            self.selected.saturating_sub((-delta) as usize)
        } else {
            (self.selected + delta as usize).min(max_selectable)
        };
        self.selected = new_idx;
        if new_idx <= 5 {
            self.active_section = match new_idx {
                0 => AiCoderSection::Summarize,
                1 => AiCoderSection::Explain,
                2 => AiCoderSection::UnitTests,
                3 => AiCoderSection::Ask,
                4 => AiCoderSection::AddFeature,
                5 => AiCoderSection::CustomFlow,
                _ => self.active_section,
            };
            self.is_editing_ask = false;
            self.is_editing_add_feature = false;
            self.is_editing_custom_flow = false;
        }
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index.min(5);
        match self.selected {
            0 => {
                self.active_section = AiCoderSection::Summarize;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.is_editing_custom_flow = false;
                let mut cmds = vec![SidebarCommand::CloseFlowCanvas];
                cmds.extend(self.run_active_section());
                cmds
            }
            1 => {
                self.active_section = AiCoderSection::Explain;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.is_editing_custom_flow = false;
                let mut cmds = vec![SidebarCommand::CloseFlowCanvas];
                cmds.extend(self.run_active_section());
                cmds
            }
            2 => {
                self.active_section = AiCoderSection::UnitTests;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.is_editing_custom_flow = false;
                let mut cmds = vec![SidebarCommand::CloseFlowCanvas];
                cmds.extend(self.run_active_section());
                cmds
            }
            3 => {
                self.active_section = AiCoderSection::Ask;
                self.is_editing_add_feature = false;
                self.is_editing_custom_flow = false;
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
                self.selected = 3;
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    ),
                ]
            }
            4 => {
                self.active_section = AiCoderSection::AddFeature;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                self.is_editing_add_feature = true;
                self.add_feature_cursor = self.add_feature_input.chars().count();
                self.selected = 4;
                vec![
                    SidebarCommand::OpenFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Feature (Chat in Sidebar, Flow Canvas in Editor)".to_string(),
                    ),
                ]
            }
            5 => {
                self.active_section = AiCoderSection::CustomFlow;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.is_editing_custom_flow = true;
                self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                self.selected = 5;
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Custom Flow (Type card prompt and press Enter)".to_string(),
                    ),
                ]
            }
            _ => {
                if self.active_section == AiCoderSection::Ask {
                    self.is_editing_ask = true;
                    self.ask_cursor = self.ask_input.chars().count();
                    self.selected = 3;
                    vec![
                        SidebarCommand::CloseFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                        ),
                    ]
                } else if self.active_section == AiCoderSection::AddFeature {
                    self.is_editing_add_feature = true;
                    self.add_feature_cursor = self.add_feature_input.chars().count();
                    self.selected = 4;
                    vec![
                        SidebarCommand::OpenFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Add Feature (Chat in Sidebar, Flow Canvas in Editor)".to_string(),
                        ),
                    ]
                } else if self.active_section == AiCoderSection::CustomFlow {
                    self.is_editing_custom_flow = true;
                    self.selected = 5;
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Custom Flow (Blank Canvas live in Editor)".to_string(),
                        ),
                    ]
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn custom_flow_canvas(&self) -> Option<&crate::flow_canvas::AgentFlowCanvas> {
        Some(&self.custom_flow_workflow.canvas)
    }

    fn custom_flow_canvas_mut(&mut self) -> Option<&mut crate::flow_canvas::AgentFlowCanvas> {
        Some(&mut self.custom_flow_workflow.canvas)
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.is_editing_ask {
            let wrap_w = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            match code {
                KeyCode::Esc => {
                    self.is_editing_ask = false;
                    self.selected = 3;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter if modifiers.contains(KeyModifiers::SHIFT) || modifiers.contains(KeyModifiers::ALT) || modifiers.contains(KeyModifiers::CONTROL) => {
                    self.ask_insert_char('\n');
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    let trimmed = self.ask_input.trim_end();
                    if trimmed.is_empty() {
                        return vec![SidebarCommand::SetStatus(
                            "AI Coder: Question cannot be empty. Please enter a question.".to_string(),
                        )];
                    }
                    self.is_editing_ask = true;
                    return self.run_active_section();
                }
                KeyCode::Backspace => {
                    self.ask_backspace();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Delete => {
                    self.ask_delete();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Left => {
                    self.ask_move_left();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right => {
                    self.ask_move_right();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.ask_move_up(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.ask_move_down(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Home => {
                    self.ask_move_home(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::End => {
                    self.ask_move_end(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    for _ in 0..5 {
                        self.ask_move_up(wrap_w);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    for _ in 0..5 {
                        self.ask_move_down(wrap_w);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('a') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.ask_move_home(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('e') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.ask_move_end(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('l') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.ask_insert_char(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if self.is_editing_add_feature {
            let wrap_w = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            match code {
                KeyCode::Esc => {
                    self.is_editing_add_feature = false;
                    self.selected = 4;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter if modifiers.contains(KeyModifiers::SHIFT) || modifiers.contains(KeyModifiers::ALT) || modifiers.contains(KeyModifiers::CONTROL) => {
                    self.add_feature_insert_char('\n');
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    let trimmed = self.add_feature_input.trim_end();
                    if trimmed.is_empty() {
                        return vec![SidebarCommand::SetStatus(
                            "AI Coder: Prompt cannot be empty. Please enter a feature request.".to_string(),
                        )];
                    }
                    self.is_editing_add_feature = true;
                    return self.run_active_section();
                }
                KeyCode::Tab => {
                    self.add_feature_workflow.next_tab();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab => {
                    self.add_feature_workflow.prev_tab();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.add_feature_backspace();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Delete => {
                    self.add_feature_delete();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Left => {
                    self.add_feature_move_left();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right => {
                    self.add_feature_move_right();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.add_feature_move_up(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.add_feature_move_down(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Home => {
                    self.add_feature_move_home(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::End => {
                    self.add_feature_move_end(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    for _ in 0..5 {
                        self.add_feature_move_up(wrap_w);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    for _ in 0..5 {
                        self.add_feature_move_down(wrap_w);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('a') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.add_feature_move_home(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('e') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.add_feature_move_end(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('l') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.add_feature_insert_char(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if self.is_editing_custom_flow {
            let wrap_w = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            match code {
                KeyCode::Esc => {
                    self.is_editing_custom_flow = false;
                    self.selected = 5;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter if modifiers.contains(KeyModifiers::SHIFT) || modifiers.contains(KeyModifiers::ALT) || modifiers.contains(KeyModifiers::CONTROL) => {
                    self.custom_flow_insert_char('\n');
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    self.is_editing_custom_flow = false;
                    return self.run_active_section();
                }
                KeyCode::Backspace => {
                    self.custom_flow_backspace();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Delete => {
                    self.custom_flow_delete();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Left => {
                    self.custom_flow_move_left();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right => {
                    self.custom_flow_move_right();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.custom_flow_move_up(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.custom_flow_move_down(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Home => {
                    self.custom_flow_move_home(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::End => {
                    self.custom_flow_move_end(wrap_w);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.custom_flow_insert_char(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        // Control navigation: Ctrl+l (clear session), Ctrl+d, Ctrl+u, Ctrl+f, Ctrl+b
        if modifiers.contains(KeyModifiers::CONTROL) {
            match code {
                KeyCode::Char('l') => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
                }
                KeyCode::Char('d') | KeyCode::Char('f') => {
                    return self.update_navigation_selection(self.selected + 10);
                }
                KeyCode::Char('u') | KeyCode::Char('b') => {
                    return self.update_navigation_selection(self.selected.saturating_sub(10));
                }
                _ => {}
            }
        }

        // Shift navigation: Shift+G or Char('G') jumps to bottom
        if modifiers.contains(KeyModifiers::SHIFT) {
            match code {
                KeyCode::Char('G') | KeyCode::Char('g') => {
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    return self.update_navigation_selection(max_selectable);
                }
                _ => {}
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up => {
                    return self.update_navigation_selection(self.selected.saturating_sub(1));
                }
                KeyCode::Down => {
                    return self.update_navigation_selection(self.selected + 1);
                }
                KeyCode::PageUp => {
                    return self.update_navigation_selection(self.selected.saturating_sub(10));
                }
                KeyCode::PageDown => {
                    return self.update_navigation_selection(self.selected + 10);
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    return self.update_navigation_selection(0);
                }
                KeyCode::End | KeyCode::Char('G') => {
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    return self.update_navigation_selection(max_selectable);
                }
                KeyCode::Enter => {
                    if self.selected <= 5 {
                        return self.execute_by_index(self.selected, config);
                    }
                    if self.active_section == AiCoderSection::AddFeature {
                        self.is_editing_add_feature = true;
                        self.add_feature_cursor = self.add_feature_input.chars().count();
                        self.scroll_to_bottom();
                        return vec![SidebarCommand::OpenFlowCanvas];
                    } else if self.active_section == AiCoderSection::Ask {
                        self.is_editing_ask = true;
                        self.ask_cursor = self.ask_input.chars().count();
                        self.scroll_to_bottom();
                        return vec![SidebarCommand::CloseFlowCanvas];
                    } else if self.active_section == AiCoderSection::CustomFlow {
                        self.is_editing_custom_flow = true;
                        self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                        return vec![SidebarCommand::OpenCustomFlowCanvas];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::Ask => {
                    self.active_section = AiCoderSection::Ask;
                    self.is_editing_ask = true;
                    self.ask_cursor = self.ask_input.chars().count();
                    self.scroll_to_bottom();
                    return vec![
                        SidebarCommand::CloseFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                        ),
                    ];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::AddFeature => {
                    self.active_section = AiCoderSection::AddFeature;
                    self.is_editing_add_feature = true;
                    self.add_feature_cursor = self.add_feature_input.chars().count();
                    self.scroll_to_bottom();
                    return vec![
                        SidebarCommand::OpenFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Add Feature (Type prompt and press Enter to run pipeline)".to_string(),
                        ),
                    ];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::CustomFlow => {
                    self.active_section = AiCoderSection::CustomFlow;
                    self.is_editing_custom_flow = true;
                    self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Custom Flow (Type card prompt and press Enter)".to_string(),
                        ),
                    ];
                }
                KeyCode::Char('1') => {
                    return self.execute_by_index(0, config);
                }
                KeyCode::Char('2') => {
                    return self.execute_by_index(1, config);
                }
                KeyCode::Char('3') => {
                    return self.execute_by_index(2, config);
                }
                KeyCode::Char('4') => {
                    return self.execute_by_index(3, config);
                }
                KeyCode::Char('5') => {
                    return self.execute_by_index(4, config);
                }
                KeyCode::Char('6') => {
                    return self.execute_by_index(5, config);
                }
                KeyCode::Char('n') if self.active_section == AiCoderSection::CustomFlow => {
                    let new_id = self.custom_flow_workflow.add_card("", ExecutionKind::Parallel, SessionKind::Old);
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Added card [{}] to Custom Flow", new_id)),
                    ];
                }
                KeyCode::Char('c') if self.active_section == AiCoderSection::CustomFlow => {
                    let cur_sel = self.custom_flow_workflow.canvas.selected_card_id.clone();
                    if let Some(from) = cur_sel {
                        self.custom_flow_workflow.select_next_card();
                        if let Some(to) = self.custom_flow_workflow.canvas.selected_card_id.clone() {
                            if from != to {
                                self.custom_flow_workflow.connect_sequential(&from, &to);
                                return vec![SidebarCommand::SetStatus(format!("Connected [{}] ──► [{}] (Sequential)", from, to))];
                            }
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('p') if self.active_section == AiCoderSection::CustomFlow => {
                    let cur_sel = self.custom_flow_workflow.canvas.selected_card_id.clone();
                    if let Some(from) = cur_sel {
                        self.custom_flow_workflow.select_next_card();
                        if let Some(to) = self.custom_flow_workflow.canvas.selected_card_id.clone() {
                            if from != to {
                                self.custom_flow_workflow.connect_parallel(&from, &to);
                                return vec![SidebarCommand::SetStatus(format!("Connected [{}] ══► [{}] (Parallel)", from, to))];
                            }
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('d') if self.active_section == AiCoderSection::CustomFlow => {
                    if let Some(title) = self.custom_flow_workflow.disconnect_selected() {
                        return vec![SidebarCommand::SetStatus(format!("Disconnected card [{}]. Will run in parallel.", title))];
                    }
                    return vec![SidebarCommand::SetStatus("Card is disconnected. Will run in parallel.".to_string())];
                }
                KeyCode::Char('s') if self.active_section == AiCoderSection::CustomFlow => {
                    if let Some(kind) = self.custom_flow_workflow.toggle_selected_session() {
                        return vec![SidebarCommand::SetStatus(format!("Card session set to {}", kind.label()))];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('x') | KeyCode::Delete if self.active_section == AiCoderSection::CustomFlow => {
                    self.custom_flow_workflow.delete_selected();
                    return vec![SidebarCommand::SetStatus("Card deleted from custom flow".to_string())];
                }
                KeyCode::Char('r') if self.active_section == AiCoderSection::CustomFlow => {
                    return self.run_active_section();
                }
                KeyCode::Tab if self.active_section == AiCoderSection::CustomFlow => {
                    self.custom_flow_workflow.select_next_card();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab if self.active_section == AiCoderSection::CustomFlow => {
                    self.custom_flow_workflow.select_prev_card();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('c') => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
                }
                KeyCode::Tab if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.next_tab();
                    self.selected = 4;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.prev_tab();
                    self.selected = 4;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if self.active_section == AiCoderSection::AddFeature && ('1'..='3').contains(&c) => {
                    let tab = (c as usize) - ('0' as usize);
                    self.add_feature_workflow.set_tab(tab);
                    self.selected = 4;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('v') if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.toggle_view_mode();
                    return vec![
                        SidebarCommand::OpenFlowCanvas,
                        SidebarCommand::SetStatus(format!(
                            "AI Coder: Switched view to {:?} (Flow Canvas live in Editor)",
                            self.add_feature_workflow.view_mode
                        )),
                    ];
                }
                KeyCode::Left if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.prev_island();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.next_island();
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        }

        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20);
        let rendered = self.render_lines(width);

        if let Some(line) = rendered.get(row) {
            // Section menu items
            if line.contains("[1] Summarize") {
                return self.execute_by_index(0, config);
            } else if line.contains("[2] Explain") {
                return self.execute_by_index(1, config);
            } else if line.contains("[3] Add Missing Unit Tests") {
                return self.execute_by_index(2, config);
            } else if line.contains("[4] Ask") {
                return self.execute_by_index(3, config);
            } else if line.contains("[5] Add Feature") {
                return self.execute_by_index(4, config);
            } else if line.contains("[6] Custom Flow") {
                return self.execute_by_index(5, config);
            }

            // Stages tab bar click in AddFeature
            if self.active_section == AiCoderSection::AddFeature && (line.contains("Stages:") || line.contains("Chats:")) {
                let tab_idx = if col < 17 {
                    1
                } else if col < 32 {
                    2
                } else {
                    3
                };
                self.add_feature_workflow.set_tab(tab_idx);
                self.selected = 4;
                return vec![SidebarCommand::SetStatus(format!("AI Coder: Switched to Stage {}", tab_idx))];
            }

            // View switcher in AddFeature
            if self.active_section == AiCoderSection::AddFeature && line.contains("View:") {
                if col < 12 {
                    self.add_feature_workflow.view_mode = add_feature::AddFeatureViewMode::Flow;
                    self.selected = 4;
                    return vec![
                        SidebarCommand::OpenFlowCanvas,
                        SidebarCommand::SetStatus("AI Coder: Flow details in sidebar (Canvas live in Editor)".to_string()),
                    ];
                } else {
                    self.add_feature_workflow.view_mode = add_feature::AddFeatureViewMode::Transcript;
                    self.selected = 4;
                    return vec![
                        SidebarCommand::OpenFlowCanvas,
                        SidebarCommand::SetStatus("AI Coder: Chat view in sidebar (Canvas live in Editor)".to_string()),
                    ];
                }
            }

            // Ask input field click
            if self.active_section == AiCoderSection::Ask && (line.starts_with("> ") || line.contains("Ask a question...")) {
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    ),
                ];
            }

            // Add Feature input field click
            if self.active_section == AiCoderSection::AddFeature && (line.starts_with("> ") || line.contains("Describe a feature to build...")) {
                self.is_editing_add_feature = true;
                self.add_feature_cursor = self.add_feature_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::OpenFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Feature (Type prompt and press Enter to run pipeline)".to_string(),
                    ),
                ];
            }

            // Custom Flow input field click
            if self.active_section == AiCoderSection::CustomFlow && (line.starts_with("> ") || line.contains("Enter prompt for selected card...")) {
                self.is_editing_custom_flow = true;
                self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Custom Flow (Type card prompt and press Enter)".to_string(),
                    ),
                ];
            }
        }

        // Fallback for direct row clicks (e.g. legacy row numbers or clicking inside body)
        if (3..=8).contains(&row) {
            let index = row - 3;
            return self.execute_by_index(index, config);
        }

        if self.active_section == AiCoderSection::AddFeature && (8..=13).contains(&row) {
            let tab_idx = if col < 17 {
                1
            } else if col < 32 {
                2
            } else {
                3
            };
            self.add_feature_workflow.set_tab(tab_idx);
            self.selected = 4;
            return vec![SidebarCommand::Noop];
        }

        if self.active_section == AiCoderSection::AddFeature && (17..=60).contains(&row) {
            let island_idx = ((row - 17) / 8).min(3);
            self.add_feature_workflow.set_island(island_idx);
            return vec![SidebarCommand::Noop];
        }

        let total = self.total_lines_count(0);
        let max_selectable = total.saturating_sub(1).max(5);

        if row <= max_selectable {
            self.selected = row;
        }

        Vec::new()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if self.active_section == AiCoderSection::AddFeature {
            cmds.push(SidebarCommand::OpenFlowCanvas);
        } else if self.active_section == AiCoderSection::CustomFlow {
            cmds.push(SidebarCommand::OpenCustomFlowCanvas);
        } else {
            cmds.push(SidebarCommand::CloseFlowCanvas);
        }
        cmds
    }

    fn on_deactivated(&mut self) -> Vec<SidebarCommand> {
        self.is_editing_ask = false;
        self.is_editing_add_feature = false;
        self.is_editing_custom_flow = false;
        vec![SidebarCommand::CloseFlowCanvas]
    }

    fn set_active_file(&mut self, path: Option<&Path>) {
        self.active_file = path.map(|p| p.to_path_buf());
    }

    fn poll_events(&mut self) -> bool {
        false
    }
}
