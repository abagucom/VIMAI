use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStatus {
    Idle,
    Running { progress: String },
    Completed,
    Failed { error: String },
    Cancelled,
}

impl AgentStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, AgentStatus::Running { .. })
    }

    pub fn is_completed(&self) -> bool {
        matches!(self, AgentStatus::Completed)
    }

    pub fn label(&self) -> String {
        match self {
            AgentStatus::Idle => "Idle".to_string(),
            AgentStatus::Running { progress } => format!("Running ⚡ ({})", progress),
            AgentStatus::Completed => "Completed ✅".to_string(),
            AgentStatus::Failed { error } => format!("Failed ❌ ({})", error),
            AgentStatus::Cancelled => "Cancelled ⏹️".to_string(),
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            AgentStatus::Idle => "○",
            AgentStatus::Running { .. } => "⚡",
            AgentStatus::Completed => "✅",
            AgentStatus::Failed { .. } => "❌",
            AgentStatus::Cancelled => "⏹",
        }
    }
}

/// Represents a single completed or active conversation turn for an agent
#[derive(Debug, Clone)]
pub struct AgentTurn {
    pub prompt: String,
    pub response: String,
    pub steered: bool,
}

#[derive(Debug, Clone)]
pub struct AgentSession {
    pub id: usize,
    pub name: String,
    pub prompt: String,
    pub status: AgentStatus,
    pub target_file: Option<PathBuf>,
    pub response: String,
    pub response_lines: Vec<String>,
    pub turns: Vec<AgentTurn>,
    pub queue: Vec<String>,
    pub current_request: Option<String>,
    pub was_steered: bool,
}

impl AgentSession {
    pub fn new(id: usize, prompt: &str, target_file: Option<PathBuf>) -> Self {
        Self {
            id,
            name: format!("Agent #{}", id),
            prompt: prompt.to_string(),
            status: AgentStatus::Idle,
            target_file,
            response: String::new(),
            response_lines: Vec::new(),
            turns: Vec::new(),
            queue: Vec::new(),
            current_request: None,
            was_steered: false,
        }
    }

    pub fn set_response(&mut self, text: String) {
        self.response = text.clone();
        self.response_lines = text.lines().map(|s| s.to_string()).collect();
    }

    /// Enqueues a request to be executed sequentially after the current task finishes
    pub fn enqueue(&mut self, request: &str) {
        if !request.trim().is_empty() {
            self.queue.push(request.to_string());
        }
    }

    /// Steers the agent by injecting an immediate priority guidance directive
    pub fn steer(&mut self, directive: &str) {
        self.was_steered = true;
        if let Some(ref mut cur) = self.current_request {
            *cur = format!("{} [Steering Directive: {}]", cur, directive);
        } else {
            self.current_request = Some(directive.to_string());
        }
    }

    /// Record a completed turn and pop the next queued request if any
    pub fn finish_turn(&mut self, response: String) -> Option<String> {
        let req = self.current_request.take().unwrap_or_else(|| self.prompt.clone());
        self.prompt = req.clone();
        self.turns.push(AgentTurn {
            prompt: req,
            response: response.clone(),
            steered: self.was_steered,
        });
        self.was_steered = false;
        self.set_response(response);

        if !self.queue.is_empty() {
            let next = self.queue.remove(0);
            self.current_request = Some(next.clone());
            self.status = AgentStatus::Running {
                progress: format!("Executing queued task ({} left)...", self.queue.len()),
            };
            Some(next)
        } else {
            self.status = AgentStatus::Completed;
            None
        }
    }
}

#[derive(Debug)]
pub enum AgentEvent {
    Progress {
        id: usize,
        progress: String,
    },
    Completed {
        id: usize,
        response: String,
    },
    Failed {
        id: usize,
        error: String,
    },
}
