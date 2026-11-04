pub mod openai;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
pub use openai::{AiCoderSection, DummyOpenAiClient};

pub struct AiCoderPlugin {
    pub cwd: PathBuf,
    pub active_file: Option<PathBuf>,
    pub client: DummyOpenAiClient,
    pub selected: usize,               // 0: Summarize, 1: Explain, 2: UnitTests, 3: Agent
    pub active_section: AiCoderSection,
    pub agent_input: String,           // Custom writable field for Agent section
    pub is_editing_agent: bool,
    pub response: String,
    pub response_lines: Vec<String>,
    pub status: String,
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
            agent_input: String::new(),
            is_editing_agent: false,
            response: String::new(),
            response_lines: Vec::new(),
            status: "Ready".to_string(),
        }
    }

    pub fn set_response(&mut self, text: String) {
        self.response = text.clone();
        self.response_lines = text.lines().map(|s| s.to_string()).collect();
    }

    pub fn run_active_section(&mut self) -> Vec<SidebarCommand> {
        let target_file = self.active_file.as_deref().or_else(|| {
            // Fallback to looking for a source file in cwd
            None
        });

        match self.active_section {
            AiCoderSection::Summarize => {
                let resp = self.client.complete(
                    AiCoderSection::Summarize,
                    None,
                    target_file,
                );
                self.set_response(resp);
                self.status = "Summary Generated".to_string();
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Code summary generated".to_string(),
                )]
            }
            AiCoderSection::Explain => {
                let resp = self.client.complete(
                    AiCoderSection::Explain,
                    None,
                    target_file,
                );
                self.set_response(resp);
                self.status = "Code Explained".to_string();
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Code explanation generated".to_string(),
                )]
            }
            AiCoderSection::UnitTests => {
                let resp = self.client.complete(
                    AiCoderSection::UnitTests,
                    None,
                    target_file,
                );
                self.set_response(resp);
                self.status = "Unit Tests Generated".to_string();
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Missing unit tests generated".to_string(),
                )]
            }
            AiCoderSection::Agent => {
                let custom_prompt = if self.agent_input.trim().is_empty() {
                    None
                } else {
                    Some(self.agent_input.as_str())
                };
                let resp = self.client.complete(
                    AiCoderSection::Agent,
                    custom_prompt,
                    target_file,
                );
                self.set_response(resp);
                self.status = "Agent Task Completed".to_string();
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Agent execution completed".to_string(),
                )]
            }
        }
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
        let sep = "─".repeat(max_w.min(50).max(10));

        let mut lines = Vec::new();
        let header = format!("🤖 AI Coder ({})", self.client.model);
        for h_line in wrap_text_line(&header, max_w) {
            lines.push(h_line);
        }
        lines.push(format!("Status: [{}]", self.status));
        lines.push(sep.clone());

        let sections = [
            (0, "[1] Summarize"),
            (1, "[2] Explain"),
            (2, "[3] Add Missing Unit Tests"),
            (3, "[4] Agent"),
        ];

        for (idx, label) in sections {
            let marker = if self.selected == idx { "> " } else { "  " };
            lines.push(format!("{}{}", marker, label));
        }

        lines.push(sep.clone());

        // Agent section custom prompt field
        if self.selected == 3 || self.is_editing_agent || !self.agent_input.is_empty() {
            let edit_indicator = if self.is_editing_agent { "_" } else { "" };
            let raw_prompt = format!("Agent Prompt: {}{}", self.agent_input, edit_indicator);
            for p_line in wrap_text_line(&raw_prompt, max_w) {
                lines.push(p_line);
            }
            if self.is_editing_agent {
                lines.push("  (Press Enter to send, Esc to exit edit)".to_string());
            } else {
                lines.push("  (Press Enter on Agent or '4' to edit)".to_string());
            }
            lines.push(sep.clone());
        }

        // Active prompt info
        let prompt_desc = match self.active_section {
            AiCoderSection::Summarize => "Default Copilot /summarize prompt",
            AiCoderSection::Explain => "Default Copilot /explain prompt",
            AiCoderSection::UnitTests => "Default Copilot /tests prompt",
            AiCoderSection::Agent => "Autonomous Agent with custom prompt",
        };
        let active_mode_raw = format!("Active Mode: {}", prompt_desc);
        for m_line in wrap_text_line(&active_mode_raw, max_w) {
            lines.push(m_line);
        }

        if !self.response_lines.is_empty() {
            lines.push(sep);
            lines.push("Response:".to_string());
            for r_line in &self.response_lines {
                for wrapped in wrap_text_line(r_line, max_w) {
                    lines.push(wrapped);
                }
            }
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let max_w = if width > 2 { width as usize } else { 40 };
        let sep = "─".repeat(max_w.min(50).max(10));

        let mut lines = Vec::new();
        lines.push(Line::from(vec![
            Span::styled("🤖 AI Coder ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled(format!("({})", self.client.model), Style::default().fg(Color::DarkGray)),
        ]));
        lines.push(Line::from(vec![
            Span::raw("Status: "),
            Span::styled(self.status.clone(), Style::default().fg(Color::Green)),
        ]));
        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(Color::DarkGray),
        )));

        let sections = [
            (0, "[1] Summarize"),
            (1, "[2] Explain"),
            (2, "[3] Add Missing Unit Tests"),
            (3, "[4] Agent"),
        ];

        for (idx, label) in sections {
            let is_sel = self.selected == idx;
            let marker = if is_sel { "> " } else { "  " };
            let marker_style = if is_sel {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let text_style = if is_sel {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            lines.push(Line::from(vec![
                Span::styled(marker, marker_style),
                Span::styled(label, text_style),
            ]));
        }

        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(Color::DarkGray),
        )));

        // Agent section custom prompt field
        if self.selected == 3 || self.is_editing_agent || !self.agent_input.is_empty() {
            let edit_indicator = if self.is_editing_agent { "_" } else { "" };
            let prompt_style = if self.is_editing_agent {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Cyan)
            };

            let raw_prompt = format!("Agent Prompt: {}{}", self.agent_input, edit_indicator);
            for p_line in wrap_text_line(&raw_prompt, max_w) {
                lines.push(Line::from(Span::styled(p_line, prompt_style)));
            }

            if self.is_editing_agent {
                lines.push(Line::from(Span::styled(
                    "  (Type prompt, Enter to run, Esc to exit)",
                    Style::default().fg(Color::DarkGray),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    "  (Press Enter on Agent or '4' to edit)",
                    Style::default().fg(Color::DarkGray),
                )));
            }
            lines.push(Line::from(Span::styled(
                sep.clone(),
                Style::default().fg(Color::DarkGray),
            )));
        }

        let prompt_desc = match self.active_section {
            AiCoderSection::Summarize => "Default Copilot /summarize prompt",
            AiCoderSection::Explain => "Default Copilot /explain prompt",
            AiCoderSection::UnitTests => "Default Copilot /tests prompt",
            AiCoderSection::Agent => "Autonomous Agent with custom prompt",
        };
        let active_mode_raw = format!("Active Mode: {}", prompt_desc);
        for m_line in wrap_text_line(&active_mode_raw, max_w) {
            lines.push(Line::from(Span::styled(
                m_line,
                Style::default().fg(Color::Yellow),
            )));
        }

        if !self.response_lines.is_empty() {
            lines.push(Line::from(Span::styled(
                sep,
                Style::default().fg(Color::DarkGray),
            )));
            lines.push(Line::from(Span::styled(
                "Response:",
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            )));

            for r_line in &self.response_lines {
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

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index.min(3);
        match self.selected {
            0 => {
                self.active_section = AiCoderSection::Summarize;
                self.is_editing_agent = false;
                self.run_active_section()
            }
            1 => {
                self.active_section = AiCoderSection::Explain;
                self.is_editing_agent = false;
                self.run_active_section()
            }
            2 => {
                self.active_section = AiCoderSection::UnitTests;
                self.is_editing_agent = false;
                self.run_active_section()
            }
            3 => {
                self.active_section = AiCoderSection::Agent;
                if !self.is_editing_agent && self.agent_input.is_empty() {
                    self.is_editing_agent = true;
                    vec![SidebarCommand::SetStatus(
                        "AI Coder: Type agent instruction and press Enter".to_string(),
                    )]
                } else {
                    self.is_editing_agent = false;
                    self.run_active_section()
                }
            }
            _ => Vec::new(),
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.is_editing_agent {
            match code {
                KeyCode::Esc => {
                    self.is_editing_agent = false;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    self.is_editing_agent = false;
                    return self.run_active_section();
                }
                KeyCode::Backspace => {
                    self.agent_input.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.is_editing_agent = false;
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.agent_input.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if modifiers.is_empty() {
            let max_selectable = if self.response_lines.is_empty() {
                3
            } else {
                3 + self.response_lines.len()
            };

            match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.selected < max_selectable {
                        self.selected += 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    if self.selected <= 3 {
                        return self.execute_by_index(self.selected, config);
                    }
                    return vec![SidebarCommand::Noop];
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
                    self.selected = 3;
                    self.active_section = AiCoderSection::Agent;
                    self.is_editing_agent = true;
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Type agent instruction and press Enter".to_string(),
                    )];
                }
                _ => {}
            }
        }

        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        if (3..=6).contains(&row) {
            let index = row - 3;
            self.execute_by_index(index, config)
        } else {
            Vec::new()
        }
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus]
    }

    fn set_active_file(&mut self, path: Option<&Path>) {
        self.active_file = path.map(|p| p.to_path_buf());
    }
}
