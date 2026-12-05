pub mod add_feature;
pub mod custom_flow;
pub mod openai;
pub mod prompts;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::flow_canvas::card::{CardKind, CardPayloadKind};
use crate::plugins::{SidebarCommand, SidebarPlugin};
pub use add_feature::{
    AddFeatureSessionData, AddFeatureStage, AddFeatureTurn, AddFeatureViewMode, AddFeatureWorkflow,
    ProcessIsland,
};
pub use custom_flow::{AddFlowWorkflow, CustomFlowWorkflow};
pub use openai::{AiCoderSection, DummyOpenAiClient};
pub use prompts::PromptBook;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurnItem {
    pub section: AiCoderSection,
    pub user_query: String,
    pub assistant_response: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCoderNavTarget {
    FlowHeader,
    NewFlow,
    FlowItem(usize),
    Section(AiCoderSection),
}

pub struct AiCoderPlugin {
    pub cwd: PathBuf,
    pub active_file: Option<PathBuf>,
    pub client: DummyOpenAiClient,
    pub selected: usize,               // 0: Summarize, 1: Explain, 2: UnitTests, 3: Ask, 4: AddFlow
    pub active_section: AiCoderSection,
    pub ask_input: String,             // Custom writable question field for Ask section
    pub ask_cursor: usize,
    pub is_editing_ask: bool,
    pub custom_flow_workflow: CustomFlowWorkflow,
    pub is_editing_custom_flow: bool,
    pub custom_flow_cursor: usize,
    pub chat_history: Vec<ChatTurnItem>, // Preserves past requests and responses in active session
    pub response: String,
    pub response_lines: Vec<String>,
    pub status: String,
    pub last_render_width: std::sync::atomic::AtomicU16,
    pub is_renaming_flow: bool,
    pub flow_rename_input: String,
    pub flow_rename_target: Option<String>,
    pub last_click_row: Option<usize>,
    pub last_click_time: Option<std::time::Instant>,
}

impl AiCoderPlugin {
    pub fn new(cwd: &Path, config: &Config) -> Self {
        let model = config
            .explorer
            .ai_commit
            .as_ref()
            .map(|a| a.model.clone());
        let client = DummyOpenAiClient::new(model);
        let mut custom_flow_workflow = CustomFlowWorkflow::new();
        custom_flow_workflow.set_cwd(cwd);
        let selected = if custom_flow_workflow.saved_flows.is_empty() {
            0
        } else {
            2
        };

        Self {
            cwd: cwd.to_path_buf(),
            active_file: None,
            client,
            selected,
            active_section: AiCoderSection::AddFlow,
            ask_input: String::new(),
            ask_cursor: 0,
            is_editing_ask: false,
            custom_flow_workflow,
            is_editing_custom_flow: false,
            custom_flow_cursor: 0,
            chat_history: Vec::new(),
            response: String::new(),
            response_lines: Vec::new(),
            status: "Ready".to_string(),
            last_render_width: std::sync::atomic::AtomicU16::new(40),
            is_renaming_flow: false,
            flow_rename_input: String::new(),
            flow_rename_target: None,
            last_click_row: None,
            last_click_time: None,
        }
    }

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
            AiCoderSection::AddFlow => {
                self.custom_flow_workflow.execute_pipeline(&self.client, target_file);
                self.status = "Add Flow Pipeline Executed ✓".to_string();
                if let Some(ref res) = self.custom_flow_workflow.last_execution_result {
                    self.set_response(res.clone());
                }
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Flow pipeline executed.".to_string(),
                    ),
                ]
            }
        }
    }

    pub fn has_add_flow_item(&self) -> bool {
        self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty()
    }

    pub fn num_saved_flows(&self) -> usize {
        if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty() {
            self.custom_flow_workflow.saved_flows.len()
        } else {
            0
        }
    }

    pub fn max_menu_index(&self) -> usize {
        let add_flow_offset = if self.has_add_flow_item() { 1 } else { 0 };
        add_flow_offset + self.num_saved_flows() + 4
    }

    pub fn nav_target_at(&self, idx: usize) -> AiCoderNavTarget {
        let has_add = self.has_add_flow_item();
        let num_flows = self.num_saved_flows();
        if idx == 0 {
            AiCoderNavTarget::FlowHeader
        } else if has_add && idx == 1 {
            AiCoderNavTarget::NewFlow
        } else {
            let flow_base = if has_add { 2 } else { 1 };
            if idx >= flow_base && idx < flow_base + num_flows {
                AiCoderNavTarget::FlowItem(idx - flow_base)
            } else {
                let section_idx = idx.saturating_sub(flow_base + num_flows);
                match section_idx {
                    0 => AiCoderNavTarget::Section(AiCoderSection::Summarize),
                    1 => AiCoderNavTarget::Section(AiCoderSection::Explain),
                    2 => AiCoderNavTarget::Section(AiCoderSection::UnitTests),
                    _ => AiCoderNavTarget::Section(AiCoderSection::Ask),
                }
            }
        }
    }

    pub fn index_for_section(&self, section: AiCoderSection) -> usize {
        let has_add = self.has_add_flow_item();
        let flow_base = if has_add { 2 } else { 1 };
        let num_flows = self.num_saved_flows();
        match section {
            AiCoderSection::AddFlow => 0,
            AiCoderSection::Summarize => flow_base + num_flows,
            AiCoderSection::Explain => flow_base + num_flows + 1,
            AiCoderSection::UnitTests => flow_base + num_flows + 2,
            AiCoderSection::Ask => flow_base + num_flows + 3,
        }
    }

    pub fn update_navigation_selection(&mut self, new_selected: usize) -> Vec<SidebarCommand> {
        self.custom_flow_workflow.refresh_saved_flows();
        let max_selectable = self.max_menu_index();
        let clamped = new_selected.min(max_selectable);
        self.selected = clamped;

        match self.nav_target_at(clamped) {
            AiCoderNavTarget::FlowHeader => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                self.custom_flow_workflow.canvas.rearrange_cards();
                vec![SidebarCommand::OpenCustomFlowCanvas]
            }
            AiCoderNavTarget::NewFlow => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus("AI Coder: [+ Flow] (Press <Enter> to create a new flow)".to_string()),
                ]
            }
            AiCoderNavTarget::FlowItem(flow_idx) => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                if let Some(target_flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                    let fname = target_flow.filename.clone();
                    if self.custom_flow_workflow.current_flow_filename.as_deref() != Some(&fname) {
                        self.custom_flow_workflow.switch_to_flow(&fname);
                    } else {
                        self.custom_flow_workflow.canvas.rearrange_cards();
                    }
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Loaded flow [{}] (Switched to flow)", fname)),
                    ];
                }
                vec![SidebarCommand::OpenCustomFlowCanvas]
            }
            AiCoderNavTarget::Section(section) => {
                self.active_section = section;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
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
        "✦"
    }

    fn command_label(&self) -> String {
        "AI Coder".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 2 { width as usize } else { 40 };
        self.last_render_width.store(max_w as u16, std::sync::atomic::Ordering::Relaxed);
        let sep = "─".repeat(max_w.min(50));

        let mut lines = Vec::new();
        let header = format!("✦ AI Coder ({})", self.client.model);
        for h_line in wrap_text_line(&header, max_w) {
            lines.push(h_line);
        }
        let status_str = format!("Status: [{}]", self.status);
        for s_line in wrap_text_line(&status_str, max_w) {
            lines.push(s_line);
        }
        lines.push(sep.clone());

        let flow_arrow = if self.custom_flow_workflow.is_expanded { "▾ " } else { "▸ " };
        let is_flow_active = self.active_section == AiCoderSection::AddFlow;
        let is_flow_cursor = self.selected == 0;
        let flow_marker = if is_flow_cursor { "> " } else { "  " };
        let flow_active_marker = if is_flow_active { "*" } else { "" };
        lines.push(format!("{}{}[1] Flow{}", flow_marker, flow_arrow, flow_active_marker));

        if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty() {
            let is_new_flow_cursor = self.selected == 1;
            let new_flow_marker = if is_new_flow_cursor { "> " } else { "  " };
            lines.push(format!("{}  [+ Flow]", new_flow_marker));

            let flow_base = 2;
            for (f_idx, flow) in self.custom_flow_workflow.saved_flows.iter().enumerate() {
                let item_idx = flow_base + f_idx;
                let is_cursor = self.selected == item_idx;
                let marker = if is_cursor { "> " } else { "  " };
                let is_cur = self.custom_flow_workflow.current_flow_filename.as_deref() == Some(&flow.filename);
                let bullet = if is_cur { "●" } else { "○" };
                let active_tag = if is_cur { " [Active]" } else { "" };
                let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };
                if self.is_renaming_flow && self.flow_rename_target.as_deref() == Some(&flow.filename) {
                    lines.push(format!("{}    Rename Flow: [{}_]", marker, self.flow_rename_input));
                } else {
                    lines.push(format!("{}    {} {} ({}){}", marker, bullet, flow.filename, card_desc, active_tag));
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

        for (section, label) in other_sections.iter() {
            let item_idx = self.index_for_section(*section);
            let is_cursor = self.selected == item_idx;
            let is_active = self.active_section == *section;
            let marker = if is_cursor { "> " } else { "  " };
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
        } else if self.active_section == AiCoderSection::AddFlow {
            let cf_lines = self.custom_flow_workflow.render_card_details(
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
                AiCoderSection::AddFlow => "Flow (Live Canvas in Editor)",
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
        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let success_fg = Color::Rgb(102, 217, 142);
        let sel_bg = Color::Rgb(38, 66, 108);

        let mut lines = Vec::new();
        lines.push(Line::from(vec![
            Span::styled("✦ AI Coder ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("({})", self.client.model), Style::default().fg(muted_fg)),
        ]));
        let status_str = format!("Status: {}", self.status);
        for s_line in wrap_text_line(&status_str, max_w) {
            lines.push(Line::from(vec![
                Span::styled(s_line, Style::default().fg(success_fg)),
            ]));
        }
        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(border_fg),
        )));

        let flow_arrow = if self.custom_flow_workflow.is_expanded { "▾ " } else { "▸ " };
        let is_flow_active = self.active_section == AiCoderSection::AddFlow;
        let is_flow_cursor = self.selected == 0;
        let flow_marker = if is_flow_cursor { "> " } else { "  " };
        let flow_bg = if is_flow_cursor { Some(sel_bg) } else { None };
        let apply_flow_bg = |s: Style| if let Some(b) = flow_bg { s.bg(b) } else { s };
        let flow_marker_style = apply_flow_bg(if is_flow_active {
            Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
        } else if is_flow_cursor {
            Style::default().fg(accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        });
        let flow_text_style = apply_flow_bg(if is_flow_active {
            Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
        } else if is_flow_cursor {
            Style::default().fg(accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(primary_fg)
        });
        let flow_active_marker = if is_flow_active { "*" } else { "" };
        lines.push(Line::from(vec![
            Span::styled(flow_marker, flow_marker_style),
            Span::styled(format!("{}[1] Flow{}", flow_arrow, flow_active_marker), flow_text_style),
        ]));

        if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty() {
            let is_new_flow_cursor = self.selected == 1;
            let new_flow_marker = if is_new_flow_cursor { "> " } else { "  " };
            let nf_bg = if is_new_flow_cursor { Some(sel_bg) } else { None };
            let apply_nf_bg = |s: Style| if let Some(b) = nf_bg { s.bg(b) } else { s };
            let new_flow_marker_style = apply_nf_bg(if is_new_flow_cursor {
                Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            });
            let new_flow_text_style = apply_nf_bg(if is_new_flow_cursor {
                Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(accent)
            });
            lines.push(Line::from(vec![
                Span::styled(new_flow_marker, new_flow_marker_style),
                Span::styled("  [+ Flow]", new_flow_text_style),
            ]));

            let flow_base = 2;
            for (f_idx, flow) in self.custom_flow_workflow.saved_flows.iter().enumerate() {
                let item_idx = flow_base + f_idx;
                let is_cursor = self.selected == item_idx;
                let marker = if is_cursor { "> " } else { "  " };
                let row_bg = if is_cursor { Some(sel_bg) } else { None };
                let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
                let marker_style = apply_bg(if is_cursor {
                    Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                });

                let is_cur = self.custom_flow_workflow.current_flow_filename.as_deref() == Some(&flow.filename);
                let (bullet, bullet_color, title_color) = if is_cur {
                    ("●", focus_fg, primary_fg)
                } else {
                    ("○", muted_fg, muted_fg)
                };
                let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };

                if self.is_renaming_flow && self.flow_rename_target.as_deref() == Some(&flow.filename) {
                    lines.push(Line::from(vec![
                        Span::styled(marker, marker_style),
                        Span::raw("    "),
                        Span::styled("Rename Flow: ", Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                        Span::styled(format!("[{}_]", self.flow_rename_input), Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
                    ]));
                } else {
                    let mut spans = vec![
                        Span::styled(marker, marker_style),
                        Span::styled("    ", apply_bg(Style::default())),
                        Span::styled(bullet, apply_bg(Style::default().fg(bullet_color).add_modifier(Modifier::BOLD))),
                        Span::styled(" ", apply_bg(Style::default())),
                        Span::styled(
                            flow.filename.clone(),
                            apply_bg(Style::default().fg(if is_cursor { focus_fg } else { title_color }).add_modifier(if is_cur || is_cursor { Modifier::BOLD } else { Modifier::empty() })),
                        ),
                        Span::styled(format!(" ({})", card_desc), apply_bg(Style::default().fg(muted_fg))),
                    ];
                    if is_cur {
                        spans.push(Span::styled(" [Active]", apply_bg(Style::default().fg(success_fg).add_modifier(Modifier::BOLD))));
                    }
                    lines.push(Line::from(spans));
                }
            }
        } else if self.is_renaming_flow {
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled("Rename Flow: ", Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                Span::styled(format!("[{}_]", self.flow_rename_input), Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
            ]));
        }

        let other_sections = [
            (AiCoderSection::Summarize, "[2] Summarize"),
            (AiCoderSection::Explain, "[3] Explain"),
            (AiCoderSection::UnitTests, "[4] Add Missing Unit Tests"),
            (AiCoderSection::Ask, "[5] Ask"),
        ];

        for (section, label) in other_sections.iter() {
            let item_idx = self.index_for_section(*section);
            let is_cursor = self.selected == item_idx;
            let is_active = self.active_section == *section;
            let marker = if is_cursor { "> " } else { "  " };
            let row_bg = if is_cursor { Some(sel_bg) } else { None };
            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
            let marker_style = apply_bg(if is_active {
                Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
            } else if is_cursor {
                Style::default().fg(accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            });
            let text_style = apply_bg(if is_active {
                Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
            } else if is_cursor {
                Style::default().fg(accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(primary_fg)
            });
            let active_marker = if is_active { "*" } else { "" };
            lines.push(Line::from(vec![
                Span::styled(marker, marker_style),
                Span::styled(format!("{}{}", label, active_marker), text_style),
            ]));
        }

        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(border_fg),
        )));

        if self.active_section == AiCoderSection::Ask {
            lines.push(Line::from(Span::styled(
                "Ask",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )));
            if let Some(ref file) = self.active_file {
                let file_label = format!("Target: {}", file.file_name().unwrap_or_default().to_string_lossy());
                lines.push(Line::from(Span::styled(
                    file_label,
                    Style::default().fg(muted_fg),
                )));
            }

            let ask_turns: Vec<&ChatTurnItem> = self
                .chat_history
                .iter()
                .filter(|t| t.section == AiCoderSection::Ask)
                .collect();

            if !ask_turns.is_empty() {
                for turn in &ask_turns {
                    lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
                    let user_line = format!("> {}", turn.user_query);
                    for u_line in wrap_text_line(&user_line, max_w) {
                        lines.push(Line::from(Span::styled(
                            u_line,
                            Style::default().fg(accent).add_modifier(Modifier::BOLD),
                        )));
                    }
                    lines.push(Line::from(Span::raw("")));
                    let cleaned = clean_chat_response(&turn.assistant_response);
                    for r_line in cleaned.lines() {
                        let (formatted, style) = crate::plugins::aicoder::add_feature::markdown::format_markdown_styled(r_line);
                        for wrapped in wrap_text_line(&formatted, max_w) {
                            lines.push(Line::from(Span::styled(wrapped, style)));
                        }
                    }
                }
            }

            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
            if self.ask_input.is_empty() && !self.is_editing_ask {
                lines.push(Line::from(Span::styled(
                    "Ask a question...",
                    Style::default().fg(muted_fg),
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
        } else if self.active_section == AiCoderSection::AddFlow {
            let cf_lines = self.custom_flow_workflow.render_styled_card_details(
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
                AiCoderSection::AddFlow => "Flow (Live Canvas in Editor)",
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
                    Style::default().fg(border_fg),
                )));
                lines.push(Line::from(Span::styled(
                    "Response:".to_string(),
                    Style::default().fg(success_fg).add_modifier(Modifier::BOLD),
                )));

                for r_line in resp.lines() {
                    let (formatted, style) = crate::plugins::aicoder::add_feature::markdown::format_markdown_styled(r_line);
                    for wrapped in wrap_text_line(&formatted, max_w) {
                        lines.push(Line::from(Span::styled(wrapped, style)));
                    }
                }
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        let max_selectable = self.max_menu_index();
        if self.is_editing_ask {
            let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            let prompt_lines = compute_prompt_visual_lines(&self.ask_input, width.saturating_sub(2));
            let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, self.ask_cursor);
            let total = self.total_lines_count(0);
            let prompt_start = total.saturating_sub(prompt_lines.len());
            let line_pos = (prompt_start + cursor_line).min(total.saturating_sub(1));
            return Some(line_pos);
        }

        if self.is_editing_custom_flow {
            let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            let prompt_lines = compute_prompt_visual_lines(&self.custom_flow_workflow.prompt_input, width.saturating_sub(2));
            let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, self.custom_flow_cursor);
            let total = self.total_lines_count(0);
            let prompt_start = total.saturating_sub(prompt_lines.len());
            let line_pos = (prompt_start + cursor_line).min(total.saturating_sub(1));
            return Some(line_pos);
        }

        Some(self.selected.min(max_selectable))
    }

    fn set_selected_index(&mut self, index: usize) {
        let max_selectable = self.max_menu_index();
        let clamped = index.min(max_selectable);
        self.selected = clamped;
        match self.nav_target_at(clamped) {
            AiCoderNavTarget::FlowHeader
            | AiCoderNavTarget::NewFlow
            | AiCoderNavTarget::FlowItem(_) => {
                self.active_section = AiCoderSection::AddFlow;
            }
            AiCoderNavTarget::Section(s) => {
                self.active_section = s;
            }
        }
        self.is_editing_ask = false;
        self.is_editing_custom_flow = false;
    }

    fn scroll_by(&mut self, delta: i32) {
        let max_selectable = self.max_menu_index();
        let new_idx = if delta < 0 {
            self.selected.saturating_sub((-delta) as usize)
        } else {
            (self.selected + delta as usize).min(max_selectable)
        };
        self.selected = new_idx;
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        let max_idx = self.max_menu_index();
        let target_idx = index.min(max_idx);
        let is_already_add_flow = self.active_section == AiCoderSection::AddFlow;
        let mut cmds = self.update_navigation_selection(target_idx);
        match self.nav_target_at(target_idx) {
            AiCoderNavTarget::FlowHeader => {
                if is_already_add_flow {
                    let fname = self.custom_flow_workflow.new_flow();
                    cmds.push(SidebarCommand::SetStatus(format!(
                        "Created new flow [{}] (Total flows: {})",
                        fname,
                        self.custom_flow_workflow.saved_flows.len()
                    )));
                } else {
                    cmds.push(SidebarCommand::FocusEditor);
                }
            }
            AiCoderNavTarget::NewFlow => {
                let fname = self.custom_flow_workflow.new_flow();
                cmds.push(SidebarCommand::SetStatus(format!(
                    "Created new flow [{}] (Total flows: {})",
                    fname,
                    self.custom_flow_workflow.saved_flows.len()
                )));
            }
            AiCoderNavTarget::FlowItem(_) => {
                cmds.push(SidebarCommand::FocusEditor);
            }
            AiCoderNavTarget::Section(AiCoderSection::Ask) => {
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
            }
            AiCoderNavTarget::Section(_) => {
                cmds.extend(self.run_active_section());
            }
        }
        cmds
    }

    fn custom_flow_canvas(&self) -> Option<&crate::flow_canvas::AgentFlowCanvas> {
        Some(&self.custom_flow_workflow.canvas)
    }

    fn custom_flow_canvas_mut(&mut self) -> Option<&mut crate::flow_canvas::AgentFlowCanvas> {
        Some(&mut self.custom_flow_workflow.canvas)
    }

    fn autosave_custom_flow(&mut self) {
        self.custom_flow_workflow.autosave();
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.is_editing_ask {
            let wrap_w = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20) as usize;
            match code {
                KeyCode::Esc => {
                    self.is_editing_ask = false;
                    self.selected = 4;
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

        if self.custom_flow_workflow.canvas.is_renaming() {
            match code {
                KeyCode::Esc => {
                    self.custom_flow_workflow.cancel_rename();
                    return vec![SidebarCommand::SetStatus("Rename cancelled".to_string())];
                }
                KeyCode::Enter => {
                    if let Some(title) = self.custom_flow_workflow.confirm_rename() {
                        return vec![SidebarCommand::SetStatus(format!("Renamed card to [{}]", title))];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.custom_flow_workflow.canvas.rename_input.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.custom_flow_workflow.canvas.rename_input.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if self.custom_flow_workflow.canvas.is_linking() {
            return match self.custom_flow_workflow.handle_link_popup_key(code, modifiers) {
                crate::flow_canvas::CanvasAction::StatusMessage(msg) => vec![SidebarCommand::SetStatus(msg)],
                _ => vec![SidebarCommand::Noop],
            };
        }

        if self.is_renaming_flow {
            match code {
                KeyCode::Esc => {
                    self.cancel_renaming_flow();
                    return vec![SidebarCommand::SetStatus("Flow rename cancelled".to_string())];
                }
                KeyCode::Enter => {
                    if let Some(new_title) = self.confirm_renaming_flow() {
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Renamed flow to [{}]", new_title)),
                        ];
                    } else {
                        return vec![SidebarCommand::SetStatus("Flow rename cancelled".to_string())];
                    }
                }
                KeyCode::Backspace => {
                    self.flow_rename_input.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.flow_rename_input.push(c);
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
                    self.selected = 0;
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
                    return vec![SidebarCommand::ScrollSidebar(8)];
                }
                KeyCode::Char('u') | KeyCode::Char('b') => {
                    return vec![SidebarCommand::ScrollSidebar(-8)];
                }
                _ => {}
            }
        }

        // Shift navigation: Shift+G or Char('G') jumps to bottom
        if modifiers.contains(KeyModifiers::SHIFT) {
            match code {
                KeyCode::Char('G') | KeyCode::Char('g') => {
                    let max_selectable = self.max_menu_index();
                    return self.update_navigation_selection(max_selectable);
                }
                _ => {}
            }
        }

        if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT {
            match code {
                KeyCode::Esc if self.active_section == AiCoderSection::AddFlow => {
                    self.custom_flow_workflow.canvas.drag_state = crate::flow_canvas::DragState::None;
                    self.custom_flow_workflow.canvas.selected_card_id = None;
                    self.custom_flow_workflow.sync_prompt_from_selected();
                    return vec![SidebarCommand::SetStatus("Cleared card selection".to_string())];
                }
                KeyCode::Left | KeyCode::Right => {
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    if self.selected > 0 {
                        return self.update_navigation_selection(self.selected - 1);
                    } else {
                        return vec![SidebarCommand::FocusSidebarNav];
                    }
                }
                KeyCode::Down => {
                    let max_idx = self.max_menu_index();
                    if self.selected < max_idx {
                        return self.update_navigation_selection(self.selected + 1);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    return vec![SidebarCommand::ScrollSidebar(-8)];
                }
                KeyCode::PageDown => {
                    return vec![SidebarCommand::ScrollSidebar(8)];
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    return self.update_navigation_selection(0);
                }
                KeyCode::End | KeyCode::Char('G') => {
                    let max_selectable = self.max_menu_index();
                    return self.update_navigation_selection(max_selectable);
                }
                KeyCode::Enter => {
                    match self.nav_target_at(self.selected) {
                        AiCoderNavTarget::FlowHeader => {
                            self.active_section = AiCoderSection::AddFlow;
                            self.is_editing_custom_flow = false;
                            return vec![
                                SidebarCommand::OpenCustomFlowCanvas,
                                SidebarCommand::FocusEditor,
                            ];
                        }
                        AiCoderNavTarget::NewFlow => {
                            self.active_section = AiCoderSection::AddFlow;
                            self.is_editing_ask = false;
                            self.is_editing_custom_flow = false;
                            let fname = self.custom_flow_workflow.new_flow();
                            return vec![
                                SidebarCommand::OpenCustomFlowCanvas,
                                SidebarCommand::SetStatus(format!(
                                    "Created new flow [{}] (Total flows: {})",
                                    fname,
                                    self.custom_flow_workflow.saved_flows.len()
                                )),
                            ];
                        }
                        AiCoderNavTarget::FlowItem(flow_idx) => {
                            self.active_section = AiCoderSection::AddFlow;
                            self.is_editing_custom_flow = false;
                            if let Some(target_flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                                let fname = target_flow.filename.clone();
                                self.custom_flow_workflow.switch_to_flow(&fname);
                            }
                            return vec![
                                SidebarCommand::OpenCustomFlowCanvas,
                                SidebarCommand::FocusEditor,
                            ];
                        }
                        AiCoderNavTarget::Section(AiCoderSection::Summarize) => {
                            return self.run_active_section();
                        }
                        AiCoderNavTarget::Section(AiCoderSection::Explain) => {
                            return self.run_active_section();
                        }
                        AiCoderNavTarget::Section(AiCoderSection::UnitTests) => {
                            return self.run_active_section();
                        }
                        AiCoderNavTarget::Section(AiCoderSection::Ask) => {
                            self.active_section = AiCoderSection::Ask;
                            self.is_editing_ask = true;
                            self.ask_cursor = self.ask_input.chars().count();
                            return vec![SidebarCommand::CloseFlowCanvas];
                        }
                        _ => return vec![SidebarCommand::Noop],
                    }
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
                KeyCode::Char('e') if self.active_section == AiCoderSection::AddFlow => {
                    self.active_section = AiCoderSection::AddFlow;
                    self.is_editing_custom_flow = true;
                    self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(
                            "AI Coder: Add Flow (Type card prompt and press Enter)".to_string(),
                        ),
                    ];
                }
                KeyCode::Char('1') => {
                    return self.update_navigation_selection(0);
                }
                KeyCode::Char('2') => {
                    let mut cmds = self.update_navigation_selection(self.index_for_section(AiCoderSection::Summarize));
                    cmds.extend(self.run_active_section());
                    return cmds;
                }
                KeyCode::Char('3') => {
                    let mut cmds = self.update_navigation_selection(self.index_for_section(AiCoderSection::Explain));
                    cmds.extend(self.run_active_section());
                    return cmds;
                }
                KeyCode::Char('4') => {
                    let mut cmds = self.update_navigation_selection(self.index_for_section(AiCoderSection::UnitTests));
                    cmds.extend(self.run_active_section());
                    return cmds;
                }
                KeyCode::Char('5') => {
                    let mut cmds = self.update_navigation_selection(self.index_for_section(AiCoderSection::Ask));
                    self.is_editing_ask = true;
                    self.ask_cursor = self.ask_input.chars().count();
                    cmds.push(SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    ));
                    return cmds;
                }
                KeyCode::Char('n') if self.active_section == AiCoderSection::AddFlow => {
                    let (new_id, inside_loop) = self.custom_flow_workflow.add_card_for_context();
                    let msg = if inside_loop {
                        format!("Added inner card [{}] inside Loop", new_id)
                    } else {
                        format!("Added card [{}] to Add Flow", new_id)
                    };
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(msg),
                    ];
                }
                KeyCode::Char('m') if modifiers.is_empty() && self.active_section == AiCoderSection::AddFlow => {
                    if let Some((loop_id, new_id)) = self.custom_flow_workflow.add_inner_card_for_selection() {
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Added inner card [{}] inside Loop [{}]", new_id, loop_id)),
                        ];
                    }
                    return vec![SidebarCommand::SetStatus("Select a Loop card to add an inner card.".to_string())];
                }
                KeyCode::Char('N') if self.active_section == AiCoderSection::AddFlow => {
                    let fname = self.custom_flow_workflow.new_flow();
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Created new flow [{}]", fname)),
                    ];
                }
                KeyCode::Char('F') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some(fname) = self.custom_flow_workflow.cycle_flow() {
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Switched to flow [{}]", fname)),
                        ];
                    } else {
                        return vec![SidebarCommand::SetStatus("No saved flows in flows/ directory".to_string())];
                    }
                }
                KeyCode::Char('k') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some(kind) = self.custom_flow_workflow.toggle_selected_card_kind() {
                        return vec![SidebarCommand::SetStatus(format!("Card kind set to {}", kind.status_display()))];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('f') if modifiers.is_empty() && self.active_section == AiCoderSection::AddFlow => {
                    if let Some(kind) = self.custom_flow_workflow.set_selected_card_kind(CardKind::Loop) {
                        return vec![SidebarCommand::SetStatus(format!("Card set to {}", kind.status_display()))];
                    } else {
                        let new_id = self.custom_flow_workflow.add_loop_card("", CardPayloadKind::Prompt);
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Added Loop card [{}] to Add Flow", new_id)),
                        ];
                    }
                }
                KeyCode::Char('i') | KeyCode::Char('o') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some(kind) = self.custom_flow_workflow.set_selected_card_kind(CardKind::Condition) {
                        return vec![SidebarCommand::SetStatus(format!("Card set to {}", kind.status_display()))];
                    } else {
                        let new_id = self.custom_flow_workflow.add_condition_card("", CardPayloadKind::Prompt);
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Added If card [{}] to Add Flow", new_id)),
                        ];
                    }
                }
                KeyCode::Char('l') | KeyCode::Char('c') if self.active_section == AiCoderSection::AddFlow => {
                    return match self.custom_flow_workflow.start_linking_or_auto_link() {
                        crate::flow_canvas::CanvasAction::StatusMessage(msg) => vec![SidebarCommand::SetStatus(msg)],
                        _ => vec![SidebarCommand::Noop],
                    };
                }
                KeyCode::Char('u') | KeyCode::Char('d') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some((title, removed)) = self.custom_flow_workflow.disconnect_selected() {
                        if removed {
                            return vec![SidebarCommand::SetStatus(format!("Unlinked right-side cards from [{}].", title))];
                        } else {
                            return vec![SidebarCommand::SetStatus(format!("Card [{}] has no right-side connections to unlink.", title))];
                        }
                    }
                    return vec![SidebarCommand::SetStatus("No card selected. Select a card to unlink its right-side cards.".to_string())];
                }
                KeyCode::F(2) | KeyCode::Char('R') if self.active_section == AiCoderSection::AddFlow => {
                    if let AiCoderNavTarget::FlowItem(flow_idx) = self.nav_target_at(self.selected) {
                        if let Some(flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                            let fname = flow.filename.clone();
                            self.start_renaming_flow(&fname);
                            return vec![
                                SidebarCommand::OpenCustomFlowCanvas,
                                SidebarCommand::SetStatus(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", fname)),
                            ];
                        }
                    }
                    if self.custom_flow_workflow.start_renaming_selected() {
                        return vec![SidebarCommand::SetStatus("Type new card name, press <Enter> to save, <Esc> to cancel".to_string())];
                    }
                    return vec![SidebarCommand::SetStatus("No card selected. Select a card to rename.".to_string())];
                }
                KeyCode::F(3) if self.active_section == AiCoderSection::AddFlow => {
                    let cur_name = self.custom_flow_workflow.current_flow_filename.clone()
                        .unwrap_or_else(|| self.custom_flow_workflow.canvas.flow_name.clone());
                    self.start_renaming_flow(&cur_name);
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", cur_name)),
                    ];
                }
                KeyCode::Char('t') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some(payload) = self.custom_flow_workflow.toggle_selected_payload_kind() {
                        return vec![SidebarCommand::SetStatus(format!("Card payload set to {}", payload.label()))];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('C') if self.active_section == AiCoderSection::AddFlow => {
                    if let Some(sched) = self.custom_flow_workflow.toggle_selected_schedule() {
                        if let Some(cron) = sched {
                            return vec![SidebarCommand::SetStatus(format!("Card scheduled: {}", cron))];
                        } else {
                            return vec![SidebarCommand::SetStatus("Card schedule disabled".to_string())];
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('a') if self.active_section == AiCoderSection::AddFlow => {
                    self.custom_flow_workflow.rearrange_cards();
                    return vec![SidebarCommand::SetStatus("Rearranged cards cleanly in topological layers".to_string())];
                }
                KeyCode::Char('x') | KeyCode::Delete if self.active_section == AiCoderSection::AddFlow => {
                    return match self.custom_flow_workflow.try_delete_selected() {
                        Ok(_) => vec![SidebarCommand::SetStatus("Card deleted from Add Flow".to_string())],
                        Err(err) => vec![SidebarCommand::SetStatus(err)],
                    };
                }
                KeyCode::Char('r') if self.active_section == AiCoderSection::AddFlow => {
                    return self.run_active_section();
                }
                KeyCode::Tab if self.active_section == AiCoderSection::AddFlow => {
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::FocusEditor,
                    ];
                }
                KeyCode::BackTab if self.active_section == AiCoderSection::AddFlow => {
                    self.custom_flow_workflow.select_prev_card();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(' ') => {
                    match self.nav_target_at(self.selected) {
                        AiCoderNavTarget::FlowHeader
                        | AiCoderNavTarget::NewFlow
                        | AiCoderNavTarget::FlowItem(_) => {
                            self.custom_flow_workflow.is_expanded = !self.custom_flow_workflow.is_expanded;
                            if !self.custom_flow_workflow.is_expanded {
                                self.selected = 0;
                            }
                            let msg = if self.custom_flow_workflow.is_expanded {
                                "Flow expanded".to_string()
                            } else {
                                "Flow collapsed".to_string()
                            };
                            return vec![SidebarCommand::SetStatus(msg)];
                        }
                        _ => return vec![SidebarCommand::Noop],
                    }
                }
                KeyCode::Char('c') => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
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
        _col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        let width = self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20);
        let rendered = self.render_lines(width);

        let now = std::time::Instant::now();
        let is_double_click = if let (Some(last_row), Some(last_time)) = (self.last_click_row, self.last_click_time) {
            last_row == row && now.duration_since(last_time).as_millis() < 600
        } else {
            false
        };
        self.last_click_row = Some(row);
        self.last_click_time = Some(now);

        if let Some(line) = rendered.get(row) {
            // Section menu items
            if line.contains("[1] Flow") || line.contains("[1] Add Flow") {
                return self.execute_by_index(0, config);
            }

            // Saved flow item click: double-click on a saved flow renames that flow!
            let matched_flow = if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty() {
                let flow_base = if self.has_add_flow_item() { 2 } else { 1 };
                self.custom_flow_workflow.saved_flows.iter().enumerate().find_map(|(f_idx, flow)| {
                    if line.contains(&flow.filename) || (self.is_renaming_flow && self.flow_rename_target.as_deref() == Some(&flow.filename)) {
                        Some((flow_base + f_idx, flow.filename.clone()))
                    } else {
                        None
                    }
                })
            } else {
                None
            };

            if let Some((target_nav_idx, flow_filename)) = matched_flow {
                if is_double_click {
                    self.start_renaming_flow(&flow_filename);
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", flow_filename)),
                    ];
                }
                return self.update_navigation_selection(target_nav_idx);
            }

            // Check if line contains active flow filename even if not yet saved to disk
            if let Some(ref cur_name) = self.custom_flow_workflow.current_flow_filename.clone() {
                if line.contains(cur_name) {
                    if is_double_click {
                        self.start_renaming_flow(cur_name);
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", cur_name)),
                        ];
                    }
                }
            }

            if line.contains("[2] Summarize") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Summarize), config);
            } else if line.contains("[3] Explain") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Explain), config);
            } else if line.contains("[4] Add Missing Unit Tests") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::UnitTests), config);
            } else if line.contains("[5] Ask") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Ask), config);
            }

            // Flow buttons
            if line.contains("[+ Flow]") || line.contains("[+ Add Flow]") || line.contains("[+ New Flow]") {
                let target_idx = if self.has_add_flow_item() { 1 } else { 0 };
                return self.execute_by_index(target_idx, config);
            } else if line.contains("[⟳ Switch Flow]") || line.contains("[Switch Flow]") {
                if let Some(fname) = self.custom_flow_workflow.cycle_flow() {
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Switched to flow [{}]", fname)),
                    ];
                } else {
                    return vec![SidebarCommand::SetStatus("No other flows saved in flows/ directory".to_string())];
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

            // Add Flow input field click
            if self.active_section == AiCoderSection::AddFlow && (line.starts_with("> ") || line.contains("Enter card") || line.contains("Enter prompt for selected card...")) {
                self.is_editing_custom_flow = true;
                self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Flow (Type card prompt and press Enter)".to_string(),
                    ),
                ];
            }

            // Add Flow click on a saved flow
            if self.active_section == AiCoderSection::AddFlow {
                for flow in &self.custom_flow_workflow.saved_flows {
                    if line.contains(&flow.filename) {
                        let fname = flow.filename.clone();
                        self.custom_flow_workflow.switch_to_flow(&fname);
                        self.selected = 0;
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Loaded flow [{}]", fname)),
                        ];
                    }
                }
            }
        }

        // Fallback for direct row clicks (e.g. legacy row numbers or clicking inside body)
        if (3..=7).contains(&row) {
            let index = row - 3;
            return self.execute_by_index(index, config);
        }

        let total = self.total_lines_count(0);
        let max_selectable = total.saturating_sub(1).max(4);

        if row <= max_selectable {
            self.selected = row;
        }

        Vec::new()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.custom_flow_workflow.refresh_saved_flows();
        if !self.custom_flow_workflow.saved_flows.is_empty() {
            self.active_section = AiCoderSection::AddFlow;
            self.custom_flow_workflow.is_expanded = true;
            let cur_idx = self
                .custom_flow_workflow
                .current_flow_filename
                .as_deref()
                .and_then(|cur| {
                    self.custom_flow_workflow
                        .saved_flows
                        .iter()
                        .position(|f| f.filename == cur)
                });
            let target_idx = cur_idx.unwrap_or(0);
            if cur_idx.is_none() || self.custom_flow_workflow.canvas.cards.is_empty() {
                let fname = self.custom_flow_workflow.saved_flows[target_idx].filename.clone();
                self.custom_flow_workflow.switch_to_flow(&fname);
            }
            self.selected = 2 + target_idx;
        }
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if self.active_section == AiCoderSection::AddFlow {
            cmds.push(SidebarCommand::OpenCustomFlowCanvas);
        } else {
            cmds.push(SidebarCommand::CloseFlowCanvas);
        }
        cmds
    }

    fn on_deactivated(&mut self) -> Vec<SidebarCommand> {
        self.is_editing_ask = false;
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
