pub mod add_feature;
pub mod agent;
pub mod openai;
pub mod prompts;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
pub use add_feature::{
    AddFeatureSessionData, AddFeatureStage, AddFeatureTurn, AddFeatureViewMode, AddFeatureWorkflow,
    ProcessIsland,
};
pub use agent::{AgentEvent, AgentSession, AgentStatus};
pub use openai::{AiCoderSection, DummyOpenAiClient};
pub use prompts::PromptBook;

pub struct AiCoderPlugin {
    pub cwd: PathBuf,
    pub active_file: Option<PathBuf>,
    pub client: DummyOpenAiClient,
    pub selected: usize,               // 0: Agent, 1: Summarize, 2: Explain, 3: UnitTests, 4: Ask, 5: AddFeature
    pub active_section: AiCoderSection,
    pub agent_input: String,           // Custom writable field for Agent section
    pub is_editing_agent: bool,
    pub ask_input: String,             // Custom writable question field for Ask section
    pub is_editing_ask: bool,
    pub add_feature_input: String,     // Custom writable field for Add Feature section
    pub is_editing_add_feature: bool,
    pub add_feature_workflow: AddFeatureWorkflow,
    pub response: String,
    pub response_lines: Vec<String>,
    pub status: String,

    // Multiple parallel agents
    pub agents: Vec<AgentSession>,
    pub active_agent_idx: usize,
    pub next_agent_id: usize,
    pub event_tx: std::sync::mpsc::Sender<AgentEvent>,
    pub event_rx: std::sync::mpsc::Receiver<AgentEvent>,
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
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        let default_agent = AgentSession::new(1, "", None);

        Self {
            cwd: cwd.to_path_buf(),
            active_file: None,
            client,
            selected: 0,
            active_section: AiCoderSection::Agent,
            agent_input: String::new(),
            is_editing_agent: false,
            ask_input: String::new(),
            is_editing_ask: false,
            add_feature_input: String::new(),
            is_editing_add_feature: false,
            add_feature_workflow: AddFeatureWorkflow::new(),
            response: String::new(),
            response_lines: Vec::new(),
            status: "Ready".to_string(),
            agents: vec![default_agent],
            active_agent_idx: 0,
            next_agent_id: 2,
            event_tx,
            event_rx,
            last_render_width: std::sync::atomic::AtomicU16::new(40),
        }
    }

    /// Returns the total number of lines rendered for the current view and width
    pub fn total_lines_count(&self, width: u16) -> usize {
        let w = if width > 2 {
            width
        } else {
            self.last_render_width.load(std::sync::atomic::Ordering::Relaxed).max(20)
        };
        self.render_lines(w).len()
    }

    /// Automatically scroll to the latest message and input field at the bottom
    pub fn scroll_to_bottom(&mut self) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(4);
        self.selected = max_selectable;
    }

    pub fn set_response(&mut self, text: String) {
        self.response = text.clone();
        self.response_lines = text.lines().map(|s| s.to_string()).collect();
        if let Some(agent) = self.agents.get_mut(self.active_agent_idx) {
            agent.set_response(text);
        }
    }

    pub fn active_agent(&self) -> Option<&AgentSession> {
        self.agents.get(self.active_agent_idx)
    }

    pub fn active_agent_mut(&mut self) -> Option<&mut AgentSession> {
        self.agents.get_mut(self.active_agent_idx)
    }

    pub fn running_agent_count(&self) -> usize {
        self.agents.iter().filter(|a| a.status.is_running()).count()
    }

    pub fn completed_agent_count(&self) -> usize {
        self.agents.iter().filter(|a| a.status.is_completed()).count()
    }

    pub fn spawn_agent(&mut self, prompt: Option<&str>) -> usize {
        if self.is_editing_agent && !self.agent_input.is_empty() {
            if let Some(agent) = self.agents.get_mut(self.active_agent_idx) {
                agent.prompt = self.agent_input.clone();
            }
        }

        let id = self.next_agent_id;
        self.next_agent_id += 1;
        let mut session = AgentSession::new(id, prompt.unwrap_or(""), self.active_file.clone());
        if let Some(p) = prompt {
            session.prompt = p.to_string();
        }
        self.agents.push(session);
        self.active_agent_idx = self.agents.len() - 1;
        self.agent_input = self.agents[self.active_agent_idx].prompt.clone();
        self.response = self.agents[self.active_agent_idx].response.clone();
        self.response_lines = self.agents[self.active_agent_idx].response_lines.clone();
        self.is_editing_agent = true;
        self.status = format!("Agent #{} Ready", id);
        id
    }

    pub fn select_agent(&mut self, index: usize) {
        if index < self.agents.len() {
            if self.is_editing_agent && !self.agent_input.is_empty() {
                if let Some(current) = self.agents.get_mut(self.active_agent_idx) {
                    current.prompt = self.agent_input.clone();
                }
            }
            self.active_agent_idx = index;
            self.agent_input = self.agents[index].prompt.clone();
            self.response = self.agents[index].response.clone();
            self.response_lines = self.agents[index].response_lines.clone();
            self.status = self.agents[index].status.label();
        }
    }

    pub fn next_agent(&mut self) {
        if !self.agents.is_empty() {
            let next = (self.active_agent_idx + 1) % self.agents.len();
            self.select_agent(next);
        }
    }

    pub fn prev_agent(&mut self) {
        if !self.agents.is_empty() {
            let prev = if self.active_agent_idx == 0 {
                self.agents.len() - 1
            } else {
                self.active_agent_idx - 1
            };
            self.select_agent(prev);
        }
    }

    pub fn delete_agent(&mut self, agent_id: usize) {
        if let Some(pos) = self.agents.iter().position(|a| a.id == agent_id) {
            self.agents.remove(pos);
            if self.agents.is_empty() {
                let id = self.next_agent_id;
                self.next_agent_id += 1;
                self.agents.push(AgentSession::new(id, "", self.active_file.clone()));
                self.active_agent_idx = 0;
            } else if self.active_agent_idx >= self.agents.len() {
                self.active_agent_idx = self.agents.len() - 1;
            }
            self.agent_input = self.agents[self.active_agent_idx].prompt.clone();
            self.response = self.agents[self.active_agent_idx].response.clone();
            self.response_lines = self.agents[self.active_agent_idx].response_lines.clone();
            self.status = self.agents[self.active_agent_idx].status.label();
        }
    }

    pub fn cancel_agent(&mut self, agent_id: usize) -> Vec<SidebarCommand> {
        if let Some(agent) = self.agents.iter_mut().find(|a| a.id == agent_id) {
            if agent.status.is_running() {
                agent.status = AgentStatus::Cancelled;
                if let Some(active) = self.agents.get(self.active_agent_idx) {
                    if active.id == agent_id {
                        self.status = format!("Agent #{} Cancelled", agent_id);
                    }
                }
                return vec![SidebarCommand::SetStatus(format!(
                    "AI Coder: Agent #{} cancelled",
                    agent_id
                ))];
            }
        }
        Vec::new()
    }

    pub fn enqueue_agent_request(&mut self, agent_id: usize, request: &str) -> Vec<SidebarCommand> {
        let request = request.trim().to_string();
        if request.is_empty() {
            return vec![SidebarCommand::Noop];
        }

        let agent_idx = match self.agents.iter().position(|a| a.id == agent_id) {
            Some(idx) => idx,
            None => return vec![SidebarCommand::Noop],
        };

        let is_running = self.agents[agent_idx].status.is_running();
        if is_running {
            self.agents[agent_idx].enqueue(&request);
            let queue_len = self.agents[agent_idx].queue.len();
            self.agent_input.clear();
            self.status = format!("Agent #{} Request Queued ({})", agent_id, queue_len);
            self.scroll_to_bottom();
            vec![SidebarCommand::SetStatus(format!(
                "AI Coder: Added request to Agent #{} queue ({} pending)",
                agent_id, queue_len
            ))]
        } else {
            // Run immediately
            self.agents[agent_idx].prompt = request.clone();
            self.agents[agent_idx].current_request = Some(request);
            self.agent_input.clear();
            let cmds = self.run_agent_sync(agent_id);
            self.scroll_to_bottom();
            cmds
        }
    }

    pub fn steer_agent_request(&mut self, agent_id: usize, directive: &str) -> Vec<SidebarCommand> {
        let directive = directive.trim().to_string();
        if directive.is_empty() {
            return vec![SidebarCommand::Noop];
        }

        let agent_idx = match self.agents.iter().position(|a| a.id == agent_id) {
            Some(idx) => idx,
            None => return vec![SidebarCommand::Noop],
        };

        let agent = &mut self.agents[agent_idx];
        agent.steer(&directive);
        self.agent_input.clear();

        if agent.status.is_running() {
            self.status = format!("Agent #{} Steered: {}", agent_id, directive);
            self.scroll_to_bottom();
            vec![SidebarCommand::SetStatus(format!(
                "AI Coder: Steered active Agent #{} with directive",
                agent_id
            ))]
        } else {
            // Run immediately with steering directive
            agent.prompt = directive.clone();
            let cmds = self.run_agent_sync(agent_id);
            self.scroll_to_bottom();
            cmds
        }
    }

    pub fn run_agent_sync(&mut self, agent_id: usize) -> Vec<SidebarCommand> {
        let agent_idx = match self.agents.iter().position(|a| a.id == agent_id) {
            Some(idx) => idx,
            None => return Vec::new(),
        };

        if self.active_agent_idx == agent_idx && !self.agent_input.trim().is_empty() {
            self.agents[agent_idx].prompt = self.agent_input.clone();
            self.agent_input.clear();
        }

        let prompt = self.agents[agent_idx].prompt.clone();
        let target_file = self.agents[agent_idx]
            .target_file
            .clone()
            .or_else(|| self.active_file.clone());

        let resp = self.client.complete(
            AiCoderSection::Agent,
            if prompt.trim().is_empty() { None } else { Some(&prompt) },
            target_file.as_deref(),
        );

        let agent = &mut self.agents[agent_idx];
        let next_queued = agent.finish_turn(resp.clone());

        if self.active_agent_idx == agent_idx {
            self.set_response(resp);
            self.status = "Agent Task Completed".to_string();
            self.scroll_to_bottom();
        }

        if let Some(next_req) = next_queued {
            if let Some(agent) = self.agents.iter_mut().find(|a| a.id == agent_id) {
                agent.prompt = next_req;
            }
            let _ = self.run_agent_sync(agent_id);
        }

        vec![SidebarCommand::SetStatus(format!(
            "AI Coder: Agent #{} execution completed",
            agent_id
        ))]
    }

    pub fn run_agent_parallel(&mut self, agent_id: usize) -> Vec<SidebarCommand> {
        let agent_idx = match self.agents.iter().position(|a| a.id == agent_id) {
            Some(idx) => idx,
            None => return Vec::new(),
        };

        if self.active_agent_idx == agent_idx && !self.agent_input.trim().is_empty() {
            self.agents[agent_idx].prompt = self.agent_input.clone();
            self.agent_input.clear();
        }

        let agent = &mut self.agents[agent_idx];
        agent.status = AgentStatus::Running {
            progress: "Starting parallel agent...".to_string(),
        };
        agent.response.clear();
        agent.response_lines.clear();

        if self.active_agent_idx == agent_idx {
            self.status = format!("Agent #{} Running ⚡", agent_id);
            self.response.clear();
            self.response_lines.clear();
        }

        let client = self.client.clone();
        let prompt = agent.prompt.clone();
        let target_file = agent.target_file.clone().or_else(|| self.active_file.clone());
        let tx = self.event_tx.clone();

        std::thread::spawn(move || {
            let _ = tx.send(AgentEvent::Progress {
                id: agent_id,
                progress: "Analyzing codebase & dependencies...".to_string(),
            });
            std::thread::sleep(std::time::Duration::from_millis(30));

            let _ = tx.send(AgentEvent::Progress {
                id: agent_id,
                progress: "Formulating autonomous plan...".to_string(),
            });
            std::thread::sleep(std::time::Duration::from_millis(30));

            let resp = client.complete(
                AiCoderSection::Agent,
                if prompt.trim().is_empty() { None } else { Some(&prompt) },
                target_file.as_deref(),
            );

            let _ = tx.send(AgentEvent::Completed {
                id: agent_id,
                response: resp,
            });
        });

        vec![SidebarCommand::SetStatus(format!(
            "AI Coder: Parallel Agent #{} started in background",
            agent_id
        ))]
    }

    pub fn run_all_parallel(&mut self) -> Vec<SidebarCommand> {
        let ids: Vec<usize> = self
            .agents
            .iter()
            .filter(|a| !a.status.is_running())
            .map(|a| a.id)
            .collect();
        let mut cmds = Vec::new();
        for id in ids {
            cmds.extend(self.run_agent_parallel(id));
        }
        cmds
    }

    pub fn handle_agent_event(&mut self, event: AgentEvent) {
        let active_id = self.agents.get(self.active_agent_idx).map(|a| a.id);
        match event {
            AgentEvent::Progress { id, progress } => {
                if let Some(agent) = self.agents.iter_mut().find(|a| a.id == id) {
                    if !matches!(agent.status, AgentStatus::Cancelled) {
                        agent.status = AgentStatus::Running { progress };
                        if active_id == Some(id) {
                            self.status = agent.status.label();
                        }
                    }
                }
            }
            AgentEvent::Completed { id, response } => {
                let lines: Vec<String> = response.lines().map(|s| s.to_string()).collect();
                let mut next_queued = None;
                if let Some(agent) = self.agents.iter_mut().find(|a| a.id == id) {
                    if !matches!(agent.status, AgentStatus::Cancelled) {
                        next_queued = agent.finish_turn(response.clone());
                        if active_id == Some(id) {
                            self.response = response;
                            self.response_lines = lines;
                            self.status = "Agent Task Completed".to_string();
                            self.scroll_to_bottom();
                        }
                    }
                }
                // If there is another queued request for this agent, run it!
                if let Some(next_prompt) = next_queued {
                    if let Some(agent) = self.agents.iter_mut().find(|a| a.id == id) {
                        agent.prompt = next_prompt;
                    }
                    let _ = self.run_agent_parallel(id);
                }
            }
            AgentEvent::Failed { id, error } => {
                if let Some(agent) = self.agents.iter_mut().find(|a| a.id == id) {
                    if !matches!(agent.status, AgentStatus::Cancelled) {
                        agent.status = AgentStatus::Failed { error: error.clone() };
                        if active_id == Some(id) {
                            self.status = format!("Agent Failed: {}", error);
                        }
                    }
                }
            }
        }
    }

    pub fn run_active_section(&mut self) -> Vec<SidebarCommand> {
        let target_file = self.active_file.as_deref().or_else(|| {
            None
        });

        match self.active_section {
            AiCoderSection::Agent => {
                let active_id = self.agents.get(self.active_agent_idx).map(|a| a.id).unwrap_or(1);
                self.run_agent_sync(active_id)
            }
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
            AiCoderSection::Ask => {
                let trimmed = self.ask_input.trim_end();
                if trimmed.is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Question cannot be empty. Please enter a question.".to_string(),
                    )];
                }
                let resp = self.client.complete(
                    AiCoderSection::Ask,
                    Some(trimmed),
                    target_file,
                );
                self.set_response(resp);
                self.status = "Answer Generated".to_string();
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Copilot answered question".to_string(),
                )]
            }
            AiCoderSection::AddFeature => {
                let trimmed = self.add_feature_input.trim_end();
                if trimmed.is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Prompt cannot be empty. Please enter a feature request.".to_string(),
                    )];
                }
                let prompt = trimmed.to_string();
                self.add_feature_workflow.execute_pipeline(
                    &prompt,
                    &self.client,
                    target_file,
                );
                self.status = "Add Feature Pipeline Completed ✅".to_string();
                let all_responses: Vec<String> = self
                    .add_feature_workflow
                    .sessions
                    .iter()
                    .flat_map(|s| s.turns.iter().map(|t| t.response.clone()))
                    .collect();
                self.set_response(all_responses.join("\n\n"));
                self.selected = 0;
                vec![SidebarCommand::SetStatus(
                    "AI Coder: Add Feature 3-session pipeline completed. Press Tab / 1-3 to switch sessions.".to_string(),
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
        let sep = "─".repeat(max_w.min(50).max(10));

        let mut lines = Vec::new();
        let header = format!("🤖 AI Coder ({})", self.client.model);
        for h_line in wrap_text_line(&header, max_w) {
            lines.push(h_line);
        }
        lines.push(format!("Status: [{}]", self.status));
        lines.push(sep.clone());

        let agent_label = {
            let running = self.running_agent_count();
            if running > 0 {
                format!("[1] Agent ({} running ⚡)", running)
            } else if self.agents.len() > 1 {
                format!("[1] Agent ({} parallel)", self.agents.len())
            } else {
                "[1] Agent".to_string()
            }
        };

        let sections = [
            (0, agent_label),
            (1, "[2] Summarize".to_string()),
            (2, "[3] Explain".to_string()),
            (3, "[4] Add Missing Unit Tests".to_string()),
            (4, "[5] Ask".to_string()),
            (5, "[6] Add Feature".to_string()),
        ];

        for (idx, label) in &sections {
            let is_sel = self.selected == *idx;
            let marker = if is_sel { "> " } else { "  " };
            lines.push(format!("{}{}", marker, label));
        }

        lines.push(sep.clone());

        if self.active_section == AiCoderSection::Agent {
            if let Some(cur) = self.agents.get(self.active_agent_idx) {
                // Sessions bar
                let mut sess_str = "Sessions: ".to_string();
                for (idx, agent) in self.agents.iter().enumerate() {
                    let marker = if idx == self.active_agent_idx { "> " } else { "" };
                    sess_str.push_str(&format!("[{}A{}{}] ", marker, agent.id, agent.status.badge()));
                }
                sess_str.push_str("[+ New]");
                for s_line in wrap_text_line(&sess_str, max_w) {
                    lines.push(s_line);
                }
                lines.push("  (Tab: next | n: new | p: run all | c: cancel | d: del)".to_string());

                if !cur.queue.is_empty() {
                    let q_str = format!("Queue ({}): {}", cur.queue.len(), cur.queue.join(" | "));
                    for q_line in wrap_text_line(&q_str, max_w) {
                        lines.push(q_line);
                    }
                }

                // Prompt input field at the top
                let edit_indicator = if self.is_editing_agent { "_" } else { "" };
                let raw_prompt = format!("💬 Prompt: {}{}", self.agent_input, edit_indicator);
                for p_line in wrap_text_line(&raw_prompt, max_w) {
                    lines.push(p_line);
                }
                if self.is_editing_agent {
                    lines.push("  (Enter: Send/Queue | Alt+Enter: Steer | Esc: Exit)".to_string());
                } else {
                    lines.push("  (Enter/i: Edit | Alt+Enter: Steer | p: Parallel)".to_string());
                }

                // Chat Messages (WhatsApp / VS Code Copilot style)
                for turn in &cur.turns {
                    lines.push(sep.clone());
                    let user_header = if turn.steered {
                        "👤 You [Steered]:".to_string()
                    } else {
                        "👤 You:".to_string()
                    };
                    lines.push(user_header);
                    for p_line in wrap_text_line(&turn.prompt, max_w) {
                        lines.push(format!("  {}", p_line));
                    }
                    lines.push(String::new());
                    lines.push("🤖 Copilot:".to_string());
                    let cleaned = clean_chat_response(&turn.response);
                    for r_line in cleaned.lines() {
                        for wrapped in wrap_text_line(r_line, max_w) {
                            lines.push(wrapped);
                        }
                    }
                }

                if let AgentStatus::Running { ref progress } = cur.status {
                    lines.push(sep.clone());
                    lines.push("👤 You:".to_string());
                    for p_line in wrap_text_line(&cur.prompt, max_w) {
                        lines.push(format!("  {}", p_line));
                    }
                    lines.push(String::new());
                    lines.push("🤖 Copilot:".to_string());
                    lines.push(format!("  ⚡ Thinking... ({})", progress));
                } else if cur.turns.is_empty() && !self.response_lines.is_empty() {
                    lines.push(sep.clone());
                    lines.push("🤖 Copilot:".to_string());
                    let cleaned = clean_chat_response(&self.response);
                    for r_line in cleaned.lines() {
                        for wrapped in wrap_text_line(r_line, max_w) {
                            lines.push(wrapped);
                        }
                    }
                }

                // If chat turns exist, also render prompt box at the bottom
                if !cur.turns.is_empty() || cur.status.is_running() {
                    lines.push(sep.clone());
                    let raw_prompt_bot = format!("💬 Ask Copilot: {}{}", self.agent_input, edit_indicator);
                    for p_line in wrap_text_line(&raw_prompt_bot, max_w) {
                        lines.push(p_line);
                    }
                    if self.is_editing_agent {
                        lines.push("  (Enter: Send/Queue | Alt+Enter: Steer | Esc: Exit)".to_string());
                    } else {
                        lines.push("  (Enter/i: Edit | Alt+Enter: Steer | p: Parallel)".to_string());
                    }
                }
            }
        } else if self.active_section == AiCoderSection::Ask {
            let prompt_desc = "Ask Copilot (Q&A)";
            let active_mode_raw = format!("Active Mode: {}", prompt_desc);
            for m_line in wrap_text_line(&active_mode_raw, max_w) {
                lines.push(m_line);
            }
            if let Some(ref file) = self.active_file {
                let file_label = format!("Target: {}", file.file_name().unwrap_or_default().to_string_lossy());
                lines.push(file_label);
            }
            let q_indicator = if self.is_editing_ask { "_" } else { "" };
            let raw_q = format!("💬 Question: {}{}", self.ask_input, q_indicator);
            for q_line in wrap_text_line(&raw_q, max_w) {
                lines.push(q_line);
            }
            if self.is_editing_ask {
                lines.push("  (Enter: Ask Copilot | Esc: Exit)".to_string());
            } else {
                lines.push("  (Enter/i: Edit Question | 1-5: Switch Mode)".to_string());
            }

            if !self.response_lines.is_empty() {
                lines.push(sep.clone());
                lines.push("🤖 Copilot:".to_string());
                let cleaned = clean_chat_response(&self.response);
                for r_line in cleaned.lines() {
                    for wrapped in wrap_text_line(r_line, max_w) {
                        lines.push(wrapped);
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
            );
            lines.extend(af_lines);
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::Agent => "",
                AiCoderSection::AddFeature => "Add Feature",
            };
            let active_mode_raw = format!("Active Mode: {}", prompt_desc);
            for m_line in wrap_text_line(&active_mode_raw, max_w) {
                lines.push(m_line);
            }

            if !self.response_lines.is_empty() {
                lines.push(sep.clone());
                lines.push("Response:".to_string());
                for r_line in &self.response_lines {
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

        let agent_label = {
            let running = self.running_agent_count();
            if running > 0 {
                format!("[1] Agent ({} running ⚡)", running)
            } else if self.agents.len() > 1 {
                format!("[1] Agent ({} parallel)", self.agents.len())
            } else {
                "[1] Agent".to_string()
            }
        };

        let sections = [
            (0, agent_label),
            (1, "[2] Summarize".to_string()),
            (2, "[3] Explain".to_string()),
            (3, "[4] Add Missing Unit Tests".to_string()),
            (4, "[5] Ask".to_string()),
            (5, "[6] Add Feature".to_string()),
        ];

        for (idx, label) in &sections {
            let is_sel = self.selected == *idx;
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
                Span::styled(label.clone(), text_style),
            ]));
        }

        lines.push(Line::from(Span::styled(
            sep.clone(),
            Style::default().fg(Color::DarkGray),
        )));

        if self.active_section == AiCoderSection::Agent {
            if let Some(cur) = self.agents.get(self.active_agent_idx) {
                // Sessions bar
                let mut sess_spans = vec![
                    Span::styled("Sessions: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                ];
                for (idx, agent) in self.agents.iter().enumerate() {
                    let is_active = idx == self.active_agent_idx;
                    let badge_fg = match &agent.status {
                        AgentStatus::Running { .. } => Color::Yellow,
                        AgentStatus::Completed => Color::Green,
                        AgentStatus::Failed { .. } => Color::Red,
                        AgentStatus::Cancelled => Color::DarkGray,
                        AgentStatus::Idle => Color::White,
                    };
                    let tag = if is_active {
                        format!("[> A{}{}] ", agent.id, agent.status.badge())
                    } else {
                        format!("[A{}{}] ", agent.id, agent.status.badge())
                    };
                    let mut style = Style::default().fg(badge_fg);
                    if is_active {
                        style = style.add_modifier(Modifier::BOLD);
                    }
                    sess_spans.push(Span::styled(tag, style));
                }
                sess_spans.push(Span::styled(
                    "[+ New]",
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::UNDERLINED),
                ));
                lines.push(Line::from(sess_spans));

                lines.push(Line::from(Span::styled(
                    "  (Tab: next | n: new | p: run all | c: cancel | d: del)",
                    Style::default().fg(Color::DarkGray),
                )));

                if !cur.queue.is_empty() {
                    let q_str = format!("Queue ({}): {}", cur.queue.len(), cur.queue.join(" | "));
                    for q_line in wrap_text_line(&q_str, max_w) {
                        lines.push(Line::from(Span::styled(q_line, Style::default().fg(Color::Yellow))));
                    }
                }

                // Prompt input field at the top
                let edit_indicator = if self.is_editing_agent { "_" } else { "" };
                let prompt_style = if self.is_editing_agent {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Cyan)
                };
                let raw_prompt = format!("💬 Prompt: {}{}", self.agent_input, edit_indicator);
                for p_line in wrap_text_line(&raw_prompt, max_w) {
                    lines.push(Line::from(Span::styled(p_line, prompt_style)));
                }
                if self.is_editing_agent {
                    lines.push(Line::from(Span::styled(
                        "  (Enter: Send/Queue | Alt+Enter: Steer | Esc: Exit)",
                        Style::default().fg(Color::DarkGray),
                    )));
                } else {
                    lines.push(Line::from(Span::styled(
                        "  (Enter/i: Edit | Alt+Enter: Steer | p: Parallel)",
                        Style::default().fg(Color::DarkGray),
                    )));
                }

                // Chat Messages (WhatsApp / VS Code Copilot style)
                for turn in &cur.turns {
                    lines.push(Line::from(Span::styled(
                        sep.clone(),
                        Style::default().fg(Color::DarkGray),
                    )));
                    let user_header = if turn.steered {
                        "👤 You [Steered]:"
                    } else {
                        "👤 You:"
                    };
                    lines.push(Line::from(Span::styled(
                        user_header,
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    )));
                    for p_line in wrap_text_line(&turn.prompt, max_w) {
                        lines.push(Line::from(vec![
                            Span::raw("  "),
                            Span::styled(p_line, Style::default().fg(Color::White)),
                        ]));
                    }

                    lines.push(Line::from(Span::raw("")));
                    lines.push(Line::from(Span::styled(
                        "🤖 Copilot:",
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    )));

                    let cleaned = clean_chat_response(&turn.response);
                    for r_line in cleaned.lines() {
                        let style = if r_line.starts_with("```") {
                            Style::default().fg(Color::DarkGray)
                        } else if r_line.starts_with("//") {
                            Style::default().fg(Color::LightGreen)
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

                if let AgentStatus::Running { ref progress } = cur.status {
                    lines.push(Line::from(Span::styled(
                        sep.clone(),
                        Style::default().fg(Color::DarkGray),
                    )));
                    lines.push(Line::from(Span::styled(
                        "👤 You:",
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    )));
                    for p_line in wrap_text_line(&cur.prompt, max_w) {
                        lines.push(Line::from(vec![
                            Span::raw("  "),
                            Span::styled(p_line, Style::default().fg(Color::White)),
                        ]));
                    }
                    lines.push(Line::from(Span::raw("")));
                    lines.push(Line::from(Span::styled(
                        "🤖 Copilot:",
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    )));
                    lines.push(Line::from(vec![
                        Span::styled("  ⚡ Thinking... ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                        Span::styled(progress.clone(), Style::default().fg(Color::DarkGray)),
                    ]));
                } else if cur.turns.is_empty() && !self.response_lines.is_empty() {
                    lines.push(Line::from(Span::styled(
                        sep.clone(),
                        Style::default().fg(Color::DarkGray),
                    )));
                    lines.push(Line::from(Span::styled(
                        "🤖 Copilot:",
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    )));
                    let cleaned = clean_chat_response(&self.response);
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

                // If chat turns exist, also render prompt box at the bottom
                if !cur.turns.is_empty() || cur.status.is_running() {
                    lines.push(Line::from(Span::styled(
                        sep.clone(),
                        Style::default().fg(Color::DarkGray),
                    )));

                    let raw_prompt_bot = format!("💬 Ask Copilot: {}{}", self.agent_input, edit_indicator);
                    for p_line in wrap_text_line(&raw_prompt_bot, max_w) {
                        lines.push(Line::from(Span::styled(p_line, prompt_style)));
                    }

                    if self.is_editing_agent {
                        lines.push(Line::from(Span::styled(
                            "  (Enter: Send/Queue | Alt+Enter: Steer | Esc: Exit)",
                            Style::default().fg(Color::DarkGray),
                        )));
                    } else {
                        lines.push(Line::from(Span::styled(
                            "  (Enter/i: Edit | Alt+Enter: Steer | p: Parallel)",
                            Style::default().fg(Color::DarkGray),
                        )));
                    }
                }
            }
        } else if self.active_section == AiCoderSection::Ask {
            let prompt_desc = "Ask Copilot (Q&A)";
            let active_mode_raw = format!("Active Mode: {}", prompt_desc);
            for m_line in wrap_text_line(&active_mode_raw, max_w) {
                lines.push(Line::from(Span::styled(
                    m_line,
                    Style::default().fg(Color::Yellow),
                )));
            }
            if let Some(ref file) = self.active_file {
                let file_label = format!("Target: {}", file.file_name().unwrap_or_default().to_string_lossy());
                lines.push(Line::from(Span::styled(
                    file_label,
                    Style::default().fg(Color::DarkGray),
                )));
            }
            let q_indicator = if self.is_editing_ask { "_" } else { "" };
            let raw_q = format!("💬 Question: {}{}", self.ask_input, q_indicator);
            for q_line in wrap_text_line(&raw_q, max_w) {
                lines.push(Line::from(Span::styled(
                    q_line,
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                )));
            }
            if self.is_editing_ask {
                lines.push(Line::from(Span::styled(
                    "  (Enter: Ask Copilot | Esc: Exit)",
                    Style::default().fg(Color::DarkGray),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    "  (Enter/i: Edit Question | 1-5: Switch Mode)",
                    Style::default().fg(Color::DarkGray),
                )));
            }

            if !self.response_lines.is_empty() {
                lines.push(Line::from(Span::styled(
                    sep,
                    Style::default().fg(Color::DarkGray),
                )));
                lines.push(Line::from(Span::styled(
                    "🤖 Copilot:".to_string(),
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )));
                let cleaned = clean_chat_response(&self.response);
                for r_line in cleaned.lines() {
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
        } else if self.active_section == AiCoderSection::AddFeature {
            let target_name = self.active_file.as_ref().map(|f| f.file_name().unwrap_or_default().to_string_lossy());
            let target_str = target_name.as_deref();
            let af_lines = self.add_feature_workflow.render_styled_lines(
                max_w,
                &self.add_feature_input,
                self.is_editing_add_feature,
                target_str,
            );
            lines.extend(af_lines);
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::Agent => "",
                AiCoderSection::AddFeature => "Add Feature",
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
                    "Response:".to_string(),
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
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        Some(self.selected.min(max_selectable))
    }

    fn set_selected_index(&mut self, index: usize) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        self.selected = index.min(max_selectable);
    }

    fn scroll_by(&mut self, delta: i32) {
        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
        if delta < 0 {
            self.selected = self.selected.saturating_sub((-delta) as usize);
        } else {
            self.selected = (self.selected + delta as usize).min(max_selectable);
        }
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index.min(5);
        match self.selected {
            0 => {
                self.active_section = AiCoderSection::Agent;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                if !self.is_editing_agent && self.agent_input.is_empty() {
                    self.is_editing_agent = true;
                    self.scroll_to_bottom();
                    vec![SidebarCommand::SetStatus(
                        "AI Coder: Type agent instruction (Enter: Send/Queue, Alt+Enter: Steer)".to_string(),
                    )]
                } else {
                    self.is_editing_agent = true;
                    let active_id = self.agents.get(self.active_agent_idx).map(|a| a.id).unwrap_or(1);
                    if !self.agent_input.trim().is_empty() {
                        let req = self.agent_input.clone();
                        let cmds = self.enqueue_agent_request(active_id, &req);
                        self.scroll_to_bottom();
                        cmds
                    } else {
                        let cmds = self.run_active_section();
                        self.scroll_to_bottom();
                        cmds
                    }
                }
            }
            1 => {
                self.active_section = AiCoderSection::Summarize;
                self.is_editing_agent = false;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.run_active_section()
            }
            2 => {
                self.active_section = AiCoderSection::Explain;
                self.is_editing_agent = false;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.run_active_section()
            }
            3 => {
                self.active_section = AiCoderSection::UnitTests;
                self.is_editing_agent = false;
                self.is_editing_ask = false;
                self.is_editing_add_feature = false;
                self.run_active_section()
            }
            4 => {
                self.active_section = AiCoderSection::Ask;
                self.is_editing_agent = false;
                self.is_editing_add_feature = false;
                self.is_editing_ask = true;
                if self.ask_input.trim_end().is_empty() {
                    vec![SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    )]
                } else {
                    self.run_active_section()
                }
            }
            5 => {
                self.active_section = AiCoderSection::AddFeature;
                self.is_editing_agent = false;
                self.is_editing_ask = false;
                self.is_editing_add_feature = true;
                if self.add_feature_input.trim_end().is_empty() {
                    vec![SidebarCommand::SetStatus(
                        "AI Coder: Add Feature (Type prompt and press Enter to run pipeline)".to_string(),
                    )]
                } else {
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
        // Steer with Alt+Enter in any mode if on Agent section
        if code == KeyCode::Enter && modifiers.contains(KeyModifiers::ALT) {
            let active_id = self.agents.get(self.active_agent_idx).map(|a| a.id).unwrap_or(1);
            let directive = self.agent_input.clone();
            self.is_editing_agent = true;
            return self.steer_agent_request(active_id, &directive);
        }

        if self.is_editing_agent {
            match code {
                KeyCode::Esc => {
                    self.is_editing_agent = false;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    let active_id = self.agents.get(self.active_agent_idx).map(|a| a.id).unwrap_or(1);
                    if !self.agent_input.trim().is_empty() {
                        let req = self.agent_input.clone();
                        let cmds = self.enqueue_agent_request(active_id, &req);
                        self.is_editing_agent = true;
                        return cmds;
                    } else {
                        return self.run_active_section();
                    }
                }
                KeyCode::Tab => {
                    self.next_agent();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab => {
                    self.prev_agent();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.agent_input.pop();
                    if let Some(agent) = self.agents.get_mut(self.active_agent_idx) {
                        agent.prompt = self.agent_input.clone();
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.is_editing_agent = false;
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.is_editing_agent = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(4);
                    if self.selected < max_selectable {
                        self.selected += 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    self.is_editing_agent = false;
                    self.selected = self.selected.saturating_sub(10);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    self.is_editing_agent = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(4);
                    self.selected = (self.selected + 10).min(max_selectable);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.agent_input.push(c);
                    if let Some(agent) = self.agents.get_mut(self.active_agent_idx) {
                        agent.prompt = self.agent_input.clone();
                    }
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if self.is_editing_ask {
            match code {
                KeyCode::Esc => {
                    self.is_editing_ask = false;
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
                    self.ask_input.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.is_editing_ask = false;
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.is_editing_ask = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    if self.selected < max_selectable {
                        self.selected += 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    self.is_editing_ask = false;
                    self.selected = self.selected.saturating_sub(10);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    self.is_editing_ask = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    self.selected = (self.selected + 10).min(max_selectable);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.ask_input.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if self.is_editing_add_feature {
            match code {
                KeyCode::Esc => {
                    self.is_editing_add_feature = false;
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
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab => {
                    self.add_feature_workflow.prev_tab();
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.add_feature_input.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Up => {
                    self.is_editing_add_feature = false;
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.is_editing_add_feature = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    if self.selected < max_selectable {
                        self.selected += 1;
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => {
                    self.is_editing_add_feature = false;
                    self.selected = self.selected.saturating_sub(10);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    self.is_editing_add_feature = false;
                    let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);
                    self.selected = (self.selected + 10).min(max_selectable);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.add_feature_input.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(5);

        // Control navigation: Ctrl+d, Ctrl+u, Ctrl+f, Ctrl+b
        if modifiers.contains(KeyModifiers::CONTROL) {
            match code {
                KeyCode::Char('d') | KeyCode::Char('f') => {
                    self.selected = (self.selected + 10).min(max_selectable);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('u') | KeyCode::Char('b') => {
                    self.selected = self.selected.saturating_sub(10);
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        }

        // Shift navigation: Shift+G or Char('G') jumps to bottom
        if modifiers.contains(KeyModifiers::SHIFT) {
            match code {
                KeyCode::Char('G') | KeyCode::Char('g') => {
                    self.selected = max_selectable;
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        }

        if modifiers.is_empty() {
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
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(10);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageDown => {
                    self.selected = (self.selected + 10).min(max_selectable);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::End | KeyCode::Char('G') => {
                    self.selected = max_selectable;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    if self.selected <= 5 {
                        return self.execute_by_index(self.selected, config);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::Agent => {
                    self.selected = 0;
                    self.active_section = AiCoderSection::Agent;
                    self.is_editing_agent = true;
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Type prompt (Enter: Send/Queue, Alt+Enter: Steer, Esc: Exit)".to_string(),
                    )];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::Ask => {
                    self.selected = 4;
                    self.active_section = AiCoderSection::Ask;
                    self.is_editing_ask = true;
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    )];
                }
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::AddFeature => {
                    self.selected = 5;
                    self.active_section = AiCoderSection::AddFeature;
                    self.is_editing_add_feature = true;
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Add Feature (Type prompt and press Enter to run pipeline)".to_string(),
                    )];
                }
                KeyCode::Char('1') => {
                    self.selected = 0;
                    self.active_section = AiCoderSection::Agent;
                    self.is_editing_agent = true;
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Type prompt (Enter: Send/Queue, Alt+Enter: Steer, Esc: Exit)".to_string(),
                    )];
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
                KeyCode::Tab if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.next_tab();
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::BackTab if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.prev_tab();
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if self.active_section == AiCoderSection::AddFeature && ('1'..='3').contains(&c) => {
                    let tab = (c as usize) - ('0' as usize);
                    self.add_feature_workflow.set_tab(tab);
                    self.selected = 0;
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('v') if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.toggle_view_mode();
                    return vec![SidebarCommand::SetStatus(format!(
                        "AI Coder: Switched view to {:?}",
                        self.add_feature_workflow.view_mode
                    ))];
                }
                KeyCode::Left | KeyCode::Char('h') if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.prev_island();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right | KeyCode::Char('l') if self.active_section == AiCoderSection::AddFeature => {
                    self.add_feature_workflow.next_island();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Tab if self.active_section == AiCoderSection::Agent => {
                    self.next_agent();
                    return vec![SidebarCommand::SetStatus(format!(
                        "Switched to Agent #{}",
                        self.agents[self.active_agent_idx].id
                    ))];
                }
                KeyCode::BackTab if self.active_section == AiCoderSection::Agent => {
                    self.prev_agent();
                    return vec![SidebarCommand::SetStatus(format!(
                        "Switched to Agent #{}",
                        self.agents[self.active_agent_idx].id
                    ))];
                }
                KeyCode::Char('n') if self.active_section == AiCoderSection::Agent => {
                    let id = self.spawn_agent(None);
                    return vec![SidebarCommand::SetStatus(format!(
                        "AI Coder: Spawned parallel Agent #{}",
                        id
                    ))];
                }
                KeyCode::Char('p') if self.active_section == AiCoderSection::Agent => {
                    return self.run_all_parallel();
                }
                KeyCode::Char('c') if self.active_section == AiCoderSection::Agent => {
                    let id = self.agents[self.active_agent_idx].id;
                    return self.cancel_agent(id);
                }
                KeyCode::Char('d') if self.active_section == AiCoderSection::Agent => {
                    let id = self.agents[self.active_agent_idx].id;
                    self.delete_agent(id);
                    return vec![SidebarCommand::SetStatus(format!(
                        "AI Coder: Deleted Agent #{}",
                        id
                    ))];
                }
                KeyCode::Char('r') if self.active_section == AiCoderSection::Agent => {
                    let id = self.agents[self.active_agent_idx].id;
                    return self.run_agent_parallel(id);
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
        // Agent session tabs row click: [+ New] or [A1], [A2]
        if self.active_section == AiCoderSection::Agent && (row == 8 || row == 9 || row == 10) && col >= 10 {
            let new_button_start = 10 + self.agents.len() * 8;
            if col >= new_button_start && col <= new_button_start + 8 {
                let id = self.spawn_agent(None);
                return vec![SidebarCommand::SetStatus(format!(
                    "AI Coder: Spawned parallel Agent #{}",
                    id
                ))];
            }

            let tab_idx = (col - 10) / 8;
            if tab_idx < self.agents.len() {
                self.select_agent(tab_idx);
                return vec![SidebarCommand::SetStatus(format!(
                    "Switched to Agent #{}",
                    self.agents[self.active_agent_idx].id
                ))];
            }
        }

        // Section menu item click
        if (3..=8).contains(&row) {
            let index = row - 3;
            return self.execute_by_index(index, config);
        }

        if self.active_section == AiCoderSection::Ask && (9..=13).contains(&row) {
            self.is_editing_ask = true;
            self.selected = 4;
            return vec![SidebarCommand::SetStatus(
                "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
            )];
        }

        if self.active_section == AiCoderSection::AddFeature && (9..=11).contains(&row) && col >= 10 {
            let tab_idx = if col < 27 {
                1
            } else if col < 41 {
                2
            } else {
                3
            };
            self.add_feature_workflow.set_tab(tab_idx);
            self.selected = 0;
            return vec![SidebarCommand::Noop];
        }

        if self.active_section == AiCoderSection::AddFeature && (12..=16).contains(&row) {
            self.is_editing_add_feature = true;
            self.selected = 5;
            return vec![SidebarCommand::SetStatus(
                "AI Coder: Add Feature (Type prompt and press Enter to run pipeline)".to_string(),
            )];
        }

        if self.active_section == AiCoderSection::AddFeature && (18..=60).contains(&row) {
            let island_idx = ((row - 18) / 8).min(3);
            self.add_feature_workflow.set_island(island_idx);
            return vec![SidebarCommand::Noop];
        }

        let total = self.total_lines_count(0);
        let max_selectable = total.saturating_sub(1).max(5);

        if self.active_section == AiCoderSection::Agent {
            // Clicking either the top prompt box (under sessions) or bottom prompt box enters edit mode
            if (10..=13).contains(&row) {
                self.is_editing_agent = true;
                self.selected = 0;
                return vec![SidebarCommand::SetStatus(
                    "AI Coder: Type prompt (Enter: Send/Queue, Alt+Enter: Steer, Esc: Exit)".to_string(),
                )];
            }
            if row >= total.saturating_sub(3) {
                self.is_editing_agent = true;
                self.scroll_to_bottom();
                return vec![SidebarCommand::SetStatus(
                    "AI Coder: Type prompt (Enter: Send/Queue, Alt+Enter: Steer, Esc: Exit)".to_string(),
                )];
            }
        }

        if row <= max_selectable {
            self.selected = row;
        }

        Vec::new()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus]
    }

    fn set_active_file(&mut self, path: Option<&Path>) {
        self.active_file = path.map(|p| p.to_path_buf());
        if let Some(agent) = self.agents.get_mut(self.active_agent_idx) {
            if agent.target_file.is_none() {
                agent.target_file = self.active_file.clone();
            }
        }
    }

    fn poll_events(&mut self) -> bool {
        let mut had_events = false;
        while let Ok(event) = self.event_rx.try_recv() {
            self.handle_agent_event(event);
            had_events = true;
        }
        had_events
    }
}
