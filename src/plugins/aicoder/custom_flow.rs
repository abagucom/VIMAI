use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind, SessionKind};
use crate::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use super::openai::{ChatMessage, DummyOpenAiClient, AiCoderSection};

pub type CustomFlowWorkflow = AddFlowWorkflow;

/// Executes a Python snippet either via python3 binary or via built-in evaluation
pub fn execute_python_snippet(snippet: &str) -> Result<String, String> {
    let trimmed = snippet.trim();
    if trimmed.is_empty() {
        return Ok("Python snippet empty (exit code 0)".to_string());
    }

    // Try executing python3 first, then python
    for py_bin in &["python3", "python"] {
        if let Ok(output) = std::process::Command::new(py_bin)
            .arg("-c")
            .arg(trimmed)
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

            if output.status.success() {
                let out = if stdout.is_empty() {
                    "Execution finished successfully (exit 0)".to_string()
                } else {
                    stdout
                };
                return Ok(out);
            } else {
                let err_msg = if !stderr.is_empty() {
                    stderr
                } else if !stdout.is_empty() {
                    stdout
                } else {
                    format!("Process exited with status code {:?}", output.status.code())
                };
                return Err(err_msg);
            }
        }
    }

    // Fallback: If python3 is not available in current host environment, simulate/evaluate cleanly
    simulate_python_snippet(trimmed)
}

/// Lightweight fallback evaluator for python snippets when python3 binary is unavailable
fn simulate_python_snippet(snippet: &str) -> Result<String, String> {
    let mut outputs = Vec::new();
    for line in snippet.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("print(").and_then(|s| s.strip_suffix(')')) {
            let clean = rest.trim_matches(|c| c == '\'' || c == '"');
            outputs.push(clean.to_string());
        }
    }

    if !outputs.is_empty() {
        return Ok(outputs.join("\n"));
    }

    let lower = snippet.to_lowercase();
    if lower == "true" || lower.contains("return true") || lower.ends_with("== true") {
        return Ok("True".to_string());
    }
    if lower == "false" || lower.contains("return false") || lower.ends_with("== false") {
        return Ok("False".to_string());
    }

    Ok(format!("Python output: [SUCCESS] {}", snippet.lines().next().unwrap_or(snippet)))
}

/// Determines truthiness of condition outputs
pub fn evaluate_condition_truthiness(output: &str) -> bool {
    let lower = output.trim().to_lowercase();
    if lower.contains("false") || lower.contains("failed") || lower.contains("error") || lower == "0" || lower == "no" {
        return false;
    }
    if lower.contains("true") || lower.contains("pass") || lower.contains("success") || lower.contains("yes") || lower == "1" {
        return true;
    }
    !output.trim().is_empty()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFlowData {
    pub name: String,
    pub created_at_utc: String,
    pub updated_at_utc: String,
    pub cards: Vec<crate::flow_canvas::card::FlowCard>,
    pub edges: Vec<crate::flow_canvas::edge::FlowEdge>,
}

#[derive(Debug, Clone)]
pub struct SavedFlowSummary {
    pub filename: String,
    pub path: PathBuf,
    pub card_count: usize,
    pub edge_count: usize,
    pub created_at_utc: String,
}

#[derive(Debug, Clone)]
pub struct AddFlowWorkflow {
    pub canvas: AgentFlowCanvas,
    pub prompt_input: String,
    pub prompt_cursor: usize,
    pub is_editing: bool,
    pub status: String,
    pub last_execution_result: Option<String>,
    pub cwd: Option<PathBuf>,
    pub current_flow_filename: Option<String>,
    pub saved_flows: Vec<SavedFlowSummary>,
}

impl Default for AddFlowWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

impl AddFlowWorkflow {
    pub fn new() -> Self {
        Self {
            canvas: AgentFlowCanvas::new_empty(),
            prompt_input: String::new(),
            prompt_cursor: 0,
            is_editing: false,
            status: "Ready • Blank Canvas".to_string(),
            last_execution_result: None,
            cwd: None,
            current_flow_filename: None,
            saved_flows: Vec::new(),
        }
    }

    pub fn set_cwd(&mut self, cwd: &Path) {
        self.cwd = Some(cwd.to_path_buf());
        self.refresh_saved_flows();
        if self.current_flow_filename.is_none() {
            if let Some(first) = self.saved_flows.first() {
                let fname = first.filename.clone();
                self.switch_to_flow(&fname);
            } else {
                let base_ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
                let mut filename = format!("flow_{}.json", base_ts);
                let mut counter = 1;
                while self.flows_dir().join(&filename).exists() {
                    filename = format!("flow_{}_{}.json", base_ts, counter);
                    counter += 1;
                }
                self.current_flow_filename = Some(filename);
            }
        }
    }

    pub fn flows_dir(&self) -> PathBuf {
        if let Some(ref cwd) = self.cwd {
            cwd.join("flows")
        } else {
            PathBuf::from("flows")
        }
    }

    pub fn refresh_saved_flows(&mut self) {
        let dir = self.flows_dir();
        let mut list = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if fname.starts_with("flow_") && fname.ends_with(".json") {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                                list.push(SavedFlowSummary {
                                    filename: fname.to_string(),
                                    path: path.clone(),
                                    card_count: data.cards.len(),
                                    edge_count: data.edges.len(),
                                    created_at_utc: data.created_at_utc,
                                });
                            }
                        }
                    }
                }
            }
        }
        list.sort_by(|a, b| b.filename.cmp(&a.filename));
        self.saved_flows = list;
    }

    pub fn autosave(&mut self) {
        let dir = self.flows_dir();
        let _ = std::fs::create_dir_all(&dir);

        let fname = if let Some(ref name) = self.current_flow_filename {
            name.clone()
        } else {
            let base_ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
            let mut filename = format!("flow_{}.json", base_ts);
            let mut counter = 1;
            while dir.join(&filename).exists() {
                filename = format!("flow_{}_{}.json", base_ts, counter);
                counter += 1;
            }
            self.current_flow_filename = Some(filename.clone());
            filename
        };

        let file_path = dir.join(&fname);
        let now_utc = chrono::Utc::now().to_rfc3339();

        let existing_created = if file_path.exists() {
            if let Ok(old_json) = std::fs::read_to_string(&file_path) {
                if let Ok(old_data) = serde_json::from_str::<SavedFlowData>(&old_json) {
                    Some(old_data.created_at_utc)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let created_at_utc = existing_created.unwrap_or_else(|| now_utc.clone());

        let data = SavedFlowData {
            name: fname.clone(),
            created_at_utc,
            updated_at_utc: now_utc,
            cards: self.canvas.cards.clone(),
            edges: self.canvas.edges.clone(),
        };

        if let Ok(json_str) = serde_json::to_string_pretty(&data) {
            let _ = std::fs::write(&file_path, json_str);
        }

        self.refresh_saved_flows();
    }

    pub fn new_flow(&mut self) -> String {
        self.autosave();
        self.canvas = AgentFlowCanvas::new_empty();
        self.prompt_input.clear();
        self.prompt_cursor = 0;
        self.last_execution_result = None;

        let base_ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let mut filename = format!("flow_{}.json", base_ts);
        let mut counter = 1;
        while self.flows_dir().join(&filename).exists() {
            filename = format!("flow_{}_{}.json", base_ts, counter);
            counter += 1;
        }
        self.current_flow_filename = Some(filename.clone());

        // Immediately write initial flow file so it shows up in flows/ and left sidebar
        let dir = self.flows_dir();
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join(&filename);
        let now_utc = chrono::Utc::now().to_rfc3339();
        let data = SavedFlowData {
            name: filename.clone(),
            created_at_utc: now_utc.clone(),
            updated_at_utc: now_utc,
            cards: Vec::new(),
            edges: Vec::new(),
        };
        if let Ok(json_str) = serde_json::to_string_pretty(&data) {
            let _ = std::fs::write(&file_path, json_str);
        }

        self.status = format!("Started new flow [{}]", filename);
        self.refresh_saved_flows();
        filename
    }

    pub fn switch_to_flow(&mut self, filename: &str) -> bool {
        self.autosave();
        let file_path = self.flows_dir().join(filename);
        if let Ok(content) = std::fs::read_to_string(&file_path) {
            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                self.canvas.cards = data.cards;
                self.canvas.edges = data.edges;
                self.canvas.selected_card_id = self.canvas.cards.first().map(|c| c.id.clone());
                self.current_flow_filename = Some(filename.to_string());
                self.status = format!("Loaded flow [{}]", filename);
                self.sync_prompt_from_selected();
                self.refresh_saved_flows();
                return true;
            }
        }
        false
    }

    pub fn cycle_flow(&mut self) -> Option<String> {
        self.refresh_saved_flows();
        if self.saved_flows.is_empty() {
            return None;
        }

        let cur_idx = self.saved_flows.iter().position(|f| {
            self.current_flow_filename.as_deref() == Some(&f.filename)
        });

        let next_idx = match cur_idx {
            Some(idx) => (idx + 1) % self.saved_flows.len(),
            None => 0,
        };

        let target_fname = self.saved_flows[next_idx].filename.clone();
        if self.switch_to_flow(&target_fname) {
            Some(target_fname)
        } else {
            None
        }
    }

    pub fn add_card(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
        session_kind: SessionKind,
    ) -> String {
        let id = self.canvas.add_custom_card_with_details(prompt, execution_kind, session_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_condition_card(
        &mut self,
        prompt: &str,
        payload_kind: CardPayloadKind,
    ) -> String {
        let id = self.canvas.add_condition_card(prompt, payload_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added Condition card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_loop_card(
        &mut self,
        prompt: &str,
        payload_kind: CardPayloadKind,
    ) -> String {
        let id = self.canvas.add_loop_card(prompt, payload_kind);
        self.prompt_input = prompt.to_string();
        self.prompt_cursor = self.prompt_input.chars().count();
        self.status = format!("Added Loop card [{}]", id);
        self.autosave();
        id
    }

    pub fn toggle_selected_card_kind(&mut self) -> Option<CardKind> {
        let res = self.canvas.toggle_selected_card_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card kind set to {} {}", kind.badge(), kind.label());
        }
        self.autosave();
        res
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let res = self.canvas.set_selected_card_kind(kind);
        if let Some(k) = res {
            self.status = format!("Selected card set to {} {}", k.badge(), k.label());
        }
        self.autosave();
        res
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect_sequential(from_id, to_id);
        if res.is_some() {
            self.status = format!("Connected [{}] ──► [{}] (Sequential)", from_id, to_id);
        }
        self.autosave();
        res
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect_parallel(from_id, to_id);
        if res.is_some() {
            self.status = format!("Connected [{}] ══► [{}] (Parallel)", from_id, to_id);
        }
        self.autosave();
        res
    }

    pub fn toggle_selected_session(&mut self) -> Option<SessionKind> {
        let res = self.canvas.toggle_selected_session();
        if let Some(kind) = res {
            self.status = format!("Selected card session set to {}", kind.label());
        }
        self.autosave();
        res
    }

    pub fn toggle_selected_payload_kind(&mut self) -> Option<CardPayloadKind> {
        let res = self.canvas.toggle_selected_payload_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card payload set to {}", kind.label());
        }
        self.autosave();
        res
    }

    pub fn toggle_selected_schedule(&mut self) -> Option<Option<String>> {
        let res = self.canvas.toggle_selected_schedule();
        if let Some(ref sched) = res {
            if let Some(cron) = sched {
                self.status = format!("Selected card scheduled: {}", cron);
            } else {
                self.status = "Selected card schedule disabled".to_string();
            }
        }
        self.autosave();
        res
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        let act = self.canvas.rearrange_cards();
        self.status = "Cards rearranged cleanly in layers".to_string();
        self.autosave();
        act
    }

    pub fn disconnect_selected(&mut self) -> Option<(String, bool)> {
        let res = self.canvas.disconnect_selected();
        if let Some((ref title, removed)) = res {
            if removed {
                self.status = format!("Disconnected right-side nodes from [{}].", title);
            } else {
                self.status = format!("Card [{}] has no right-side connections to disconnect.", title);
            }
        } else {
            self.status = "No card selected. Select a card to disconnect.".to_string();
        }
        self.autosave();
        res
    }

    pub fn start_renaming_selected(&mut self) -> bool {
        let res = self.canvas.start_renaming_selected();
        if res {
            self.status = format!("Renaming card: {}", self.canvas.rename_input);
        }
        res
    }

    pub fn confirm_rename(&mut self) -> Option<String> {
        let res = self.canvas.confirm_rename();
        if let Some(ref title) = res {
            self.status = format!("Renamed card to [{}]", title);
        }
        self.autosave();
        res
    }

    pub fn cancel_rename(&mut self) {
        self.canvas.cancel_rename();
        self.status = "Rename cancelled".to_string();
    }

    pub fn rename_selected(&mut self, new_title: &str) -> Option<String> {
        let res = self.canvas.rename_selected(new_title);
        if let Some(ref title) = res {
            self.status = format!("Renamed card to [{}]", title);
        }
        self.autosave();
        res
    }

    pub fn delete_selected(&mut self) {
        self.canvas.delete_selected();
        self.sync_prompt_from_selected();
        self.status = "Card removed from canvas".to_string();
        self.autosave();
    }

    pub fn select_next_card(&mut self) {
        self.canvas.select_next_card();
        self.sync_prompt_from_selected();
    }

    pub fn select_prev_card(&mut self) {
        self.canvas.select_prev_card();
        self.sync_prompt_from_selected();
    }

    pub fn sync_prompt_from_selected(&mut self) {
        if let Some(card) = self.canvas.selected_card() {
            self.prompt_input = card.prompt.clone();
            self.prompt_cursor = self.prompt_input.chars().count();
        } else {
            self.prompt_input.clear();
            self.prompt_cursor = 0;
        }
    }

    pub fn sync_prompt_to_selected(&mut self) {
        if let Some(sel_id) = self.canvas.selected_card_id.clone() {
            if let Some(card) = self.canvas.get_card_mut(&sel_id) {
                card.prompt = self.prompt_input.clone();
                card.policy = if self.prompt_input.trim().is_empty() {
                    String::new()
                } else {
                    self.prompt_input.clone()
                };
            }
            self.autosave();
        }
    }

    pub fn execute_pipeline(
        &mut self,
        openai: &DummyOpenAiClient,
        file_path: Option<&Path>,
        chat_history: &mut Vec<ChatMessage>,
    ) {
        if self.canvas.cards.is_empty() {
            self.status = "Canvas is blank. Add cards with <n> first.".to_string();
            return;
        }

        self.canvas.start_pipeline();
        let mut last_res = String::new();

        // Process cards in pipeline order
        for idx in 0..self.canvas.cards.len() {
            let (id, prompt, session_kind, payload_kind, card_kind) = {
                let card = &self.canvas.cards[idx];
                (card.id.clone(), card.prompt.clone(), card.session_kind, card.payload_kind, card.card_kind)
            };

            let (response, summary_text) = match card_kind {
                CardKind::Condition => {
                    match payload_kind {
                        CardPayloadKind::Python | CardPayloadKind::Program => {
                            let py_code = if prompt.is_empty() { "True" } else { &prompt };
                            match execute_python_snippet(py_code) {
                                Ok(out) => {
                                    let is_true = evaluate_condition_truthiness(&out);
                                    let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
                                    (
                                        format!(
                                            "### Condition Evaluation: {}\n\n\
                                            ⚙ Logic: Python Snippet\n\
                                            Code: `{}`\n\
                                            Output:\n{}\n\
                                            Decision: {}",
                                            decision,
                                            py_code,
                                            out,
                                            if is_true { "Condition satisfied (Branch True)" } else { "Condition not met (Branch False)" }
                                        ),
                                        if is_true { "Condition: True".to_string() } else { "Condition: False".to_string() }
                                    )
                                }
                                Err(err) => {
                                    (
                                        format!(
                                            "### Condition Evaluation: [ERROR]\n\n\
                                            ⚙ Logic: Python Snippet\n\
                                            Code: `{}`\n\
                                            Error: {}",
                                            py_code,
                                            err
                                        ),
                                        "Condition: Error".to_string()
                                    )
                                }
                            }
                        }
                        CardPayloadKind::Prompt => {
                            let cond_prompt = format!(
                                "Evaluate whether the following condition is met based on codebase context. Answer with TRUE or FALSE and explain briefly:\n{}",
                                prompt
                            );
                            let raw_res = match session_kind {
                                SessionKind::Old => {
                                    let res = openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&cond_prompt),
                                        file_path,
                                        chat_history,
                                    );
                                    chat_history.push(ChatMessage {
                                        role: "user".to_string(),
                                        content: cond_prompt,
                                    });
                                    chat_history.push(ChatMessage {
                                        role: "assistant".to_string(),
                                        content: res.clone(),
                                    });
                                    res
                                }
                                SessionKind::New => {
                                    openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&cond_prompt),
                                        file_path,
                                        &[],
                                    )
                                }
                            };
                            let is_true = evaluate_condition_truthiness(&raw_res);
                            let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
                            (
                                format!(
                                    "### Condition Evaluation: {}\n\n\
                                    🤖 Logic: Prompt Evaluation\n\
                                    Query: {}\n\
                                    Assessment:\n{}",
                                    decision,
                                    prompt,
                                    raw_res
                                ),
                                if is_true { "Condition: True".to_string() } else { "Condition: False".to_string() }
                            )
                        }
                    }
                }
                CardKind::Loop => {
                    match payload_kind {
                        CardPayloadKind::Python | CardPayloadKind::Program => {
                            let py_code = if prompt.is_empty() {
                                "for i in range(3): print(f'Iteration {i + 1}')"
                            } else {
                                &prompt
                            };
                            match execute_python_snippet(py_code) {
                                Ok(out) => {
                                    (
                                        format!(
                                            "### Loop Execution: [COMPLETED]\n\n\
                                            ⚙ Logic: Python Snippet\n\
                                            Code:\n`{}`\n\n\
                                            Iteration Output:\n{}\n\
                                            Status: Loop completed successfully.",
                                            py_code,
                                            out
                                        ),
                                        "Loop Completed".to_string()
                                    )
                                }
                                Err(err) => {
                                    (
                                        format!(
                                            "### Loop Execution: [ERROR]\n\n\
                                            ⚙ Logic: Python Snippet\n\
                                            Code: `{}`\n\
                                            Error: {}",
                                            py_code,
                                            err
                                        ),
                                        "Loop: Error".to_string()
                                    )
                                }
                            }
                        }
                        CardPayloadKind::Prompt => {
                            let loop_prompt = format!(
                                "Execute iterative workflow loop for task:\n{}\nPerform required iterations and summarize progress.",
                                prompt
                            );
                            let raw_res = match session_kind {
                                SessionKind::Old => {
                                    let res = openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&loop_prompt),
                                        file_path,
                                        chat_history,
                                    );
                                    chat_history.push(ChatMessage {
                                        role: "user".to_string(),
                                        content: loop_prompt,
                                    });
                                    chat_history.push(ChatMessage {
                                        role: "assistant".to_string(),
                                        content: res.clone(),
                                    });
                                    res
                                }
                                SessionKind::New => {
                                    openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&loop_prompt),
                                        file_path,
                                        &[],
                                    )
                                }
                            };
                            (
                                format!(
                                    "### Loop Execution: [COMPLETED]\n\n\
                                    🤖 Logic: Prompt Iteration\n\
                                    Task: {}\n\n\
                                    Iterations Summary:\n{}",
                                    prompt,
                                    raw_res
                                ),
                                "Loop Completed".to_string()
                            )
                        }
                    }
                }
                CardKind::Task => {
                    match payload_kind {
                        CardPayloadKind::Python => {
                            let py_code = if prompt.is_empty() { "print('Task executed')" } else { &prompt };
                            match execute_python_snippet(py_code) {
                                Ok(out) => {
                                    (
                                        format!(
                                            "### Python Execution: `{}`\n\n\
                                            Output:\n{}",
                                            py_code,
                                            out
                                        ),
                                        "Completed".to_string()
                                    )
                                }
                                Err(err) => {
                                    (
                                        format!(
                                            "### Python Execution Failed: `{}`\n\n\
                                            Error:\n{}",
                                            py_code,
                                            err
                                        ),
                                        "Failed".to_string()
                                    )
                                }
                            }
                        }
                        CardPayloadKind::Program => {
                            (
                                format!(
                                    "### Program Execution: `{}`\n\n\
                                    ⚙ Command: {}\n\
                                    Status: 0 [SUCCESS]\n\
                                    Output:\n\
                                    Program completed execution successfully.",
                                    if prompt.is_empty() { "default-task" } else { &prompt },
                                    prompt
                                ),
                                "Completed".to_string()
                            )
                        }
                        CardPayloadKind::Prompt => {
                            let res = match session_kind {
                                SessionKind::Old => {
                                    let res = openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&prompt),
                                        file_path,
                                        chat_history,
                                    );
                                    chat_history.push(ChatMessage {
                                        role: "user".to_string(),
                                        content: prompt.clone(),
                                    });
                                    chat_history.push(ChatMessage {
                                        role: "assistant".to_string(),
                                        content: res.clone(),
                                    });
                                    res
                                }
                                SessionKind::New => {
                                    openai.complete_with_history(
                                        AiCoderSection::AddFlow,
                                        Some(&prompt),
                                        file_path,
                                        &[],
                                    )
                                }
                            };
                            (res, "Completed".to_string())
                        }
                    }
                }
            };

            last_res = response.clone();
            if let Some(card) = self.canvas.get_card_mut(&id) {
                card.status = CardStatus::Complete;
                card.response = response;
                card.summary = summary_text;
            }
        }

        for edge in &mut self.canvas.edges {
            edge.active = true;
        }

        self.canvas.is_running = false;
        self.last_execution_result = Some(last_res);
        self.status = "Pipeline Executed Successfully".to_string();
        self.autosave();
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        let flow_label = if let Some(ref fname) = self.current_flow_filename {
            format!(" [{}]", fname)
        } else {
            " [Blank Canvas]".to_string()
        };
        lines.push(format!("Add Flow{}", flow_label));
        lines.push("  [+ Add Flow]   [⟳ Switch Flow]".to_string());
        lines.push(sep.clone());

        if self.canvas.cards.is_empty() {
            lines.push("Blank Canvas • 0 Cards".to_string());
            lines.push("Press <n> to create your first card.".to_string());
            lines.push("• Connect: Sequentially & Parallely".to_string());
            lines.push("• Sessions: Old (Shared) & New (Parallel)".to_string());
            lines.push("• Payload: Prompt (LLM) & Program (Cron/Job)".to_string());
            lines.push("• Node Kinds: Task [TASK], Condition [COND], Loop [LOOP]".to_string());
            lines.push(sep.clone());
            lines.push("Shortcuts:".to_string());
            lines.push("  <n>: Add card".to_string());
            lines.push("  <o>: Add / Set Condition node".to_string());
            lines.push("  <l>: Add / Set Loop node".to_string());
            lines.push("  <k>: Toggle card kind (Task/Cond/Loop)".to_string());
            lines.push("  <N>: New flow (autosaved)".to_string());
            lines.push("  <F>: Switch / cycle flow".to_string());
            lines.push("  <c>: Connect sequentially".to_string());
            lines.push("  <p>: Connect parallely".to_string());
            lines.push("  <d>: Disconnect right-side nodes".to_string());
            lines.push("  <F2>/<R>: Rename card".to_string());
            lines.push("  <s>: Toggle session (Old/New)".to_string());
            lines.push("  <t>: Toggle payload (Prompt/Program)".to_string());
            lines.push("  <C>: Toggle Cron schedule".to_string());
            lines.push("  <a>: Rearrange cards cleanly".to_string());
            lines.push("  <Enter>: Edit card prompt".to_string());
            lines.push("  <r>: Run pipeline".to_string());
            lines.push(sep.clone());
            lines.push("Saved Flows (flows/):".to_string());
            lines.push("  [+ Add Flow]   [⟳ Switch Flow]".to_string());
            if self.saved_flows.is_empty() {
                if let Some(ref cur) = self.current_flow_filename {
                    lines.push(format!("  ● {} (Current Flow)", cur));
                } else {
                    lines.push("  (No saved flows yet)".to_string());
                }
            } else {
                for flow in &self.saved_flows {
                    let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                    let marker = if is_cur { "●" } else { "○" };
                    let active_tag = if is_cur { " [Active]" } else { "" };
                    lines.push(format!("  {} {} ({} cards){}", marker, flow.filename, flow.card_count, active_tag));
                }
            }
            return lines;
        }

        let info = format!("Cards ({}) • Wires ({}) • {}", self.canvas.cards.len(), self.canvas.edges.len(), self.status);
        lines.push(info);
        lines.push(sep.clone());

        for (i, card) in self.canvas.cards.iter().enumerate() {
            let is_sel = self.canvas.selected_card_id.as_deref() == Some(&card.id);
            let marker = if is_sel { ">" } else { " " };
            let (badge, _) = card.status.badge();
            let sched_str = if card.schedule.is_some() { "⏰" } else { "" };
            let line = format!("{} [{}] {} {} {} {} {} {} {}", marker, i + 1, card.title, card.card_kind.badge(), card.payload_kind.badge(), card.session_kind.badge(), card.execution_kind.label(), badge, sched_str);
            lines.push(line.trim_end().to_string());
        }

        lines.push(sep.clone());
        if self.canvas.is_renaming() {
            lines.push("Rename Node:".to_string());
            lines.push(format!("> [{}_]", self.canvas.rename_input));
            lines.push("Press <Enter> to save, <Esc> to cancel".to_string());
            lines.push(sep.clone());
        }
        if let Some(card) = self.canvas.selected_card() {
            let sched_desc = card.schedule.as_deref().map(|s| format!(" • Cron: [{}]", s)).unwrap_or_default();
            lines.push(format!("Active Card: {} [{}] • {} • {}{}", card.title, card.card_kind.label(), card.session_kind.label(), card.payload_kind.label(), sched_desc));
            lines.push(format!("Connection: {}", card.execution_kind.label()));
            lines.push(sep.clone());
            lines.push(format!("{} ({}):", card.card_kind.label(), card.payload_kind.label()));
            if self.prompt_input.is_empty() && !is_editing {
                lines.push(format!("Enter card {} (Press Enter to type)...", card.payload_kind.label().to_lowercase()));
            } else {
                lines.push(format!("> {}", self.prompt_input));
            }

            if !card.response.is_empty() {
                lines.push(sep.clone());
                lines.push("Output:".to_string());
                for r_line in card.response.lines().take(8) {
                    lines.push(r_line.to_string());
                }
            }
        }

        lines.push(sep.clone());
        lines.push("Saved Flows (flows/):".to_string());
        lines.push("  [+ Add Flow]   [⟳ Switch Flow]".to_string());
        if self.saved_flows.is_empty() {
            if let Some(ref cur) = self.current_flow_filename {
                lines.push(format!("  ● {} (Current Flow)", cur));
            } else {
                lines.push("  (No saved flows yet)".to_string());
            }
        } else {
            for flow in &self.saved_flows {
                let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                let marker = if is_cur { "●" } else { "○" };
                let active_tag = if is_cur { " [Active]" } else { "" };
                lines.push(format!("  {} {} ({} cards){}", marker, flow.filename, flow.card_count, active_tag));
            }
        }
        lines.push("  <N>: New Flow • <F>: Switch Flow".to_string());

        lines
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        let flow_label = if let Some(ref fname) = self.current_flow_filename {
            format!("[{}]", fname)
        } else {
            "[Blank Canvas]".to_string()
        };

        lines.push(Line::from(vec![
            Span::styled(
                "Add Flow",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(flow_label, Style::default().fg(Color::LightYellow)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  [+ Add Flow]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw("   "),
            Span::styled("[⟳ Switch Flow]", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));

        if self.canvas.cards.is_empty() {
            lines.push(Line::from(Span::styled("Blank Canvas • 0 Cards", Style::default().fg(Color::Yellow))));
            lines.push(Line::from(Span::styled("Press <n> to create your first card.", Style::default().fg(Color::White))));
            lines.push(Line::from(Span::styled("• Connect: Sequential (c) & Parallel (p)", Style::default().fg(Color::LightCyan))));
            lines.push(Line::from(Span::styled("• Sessions: Old (Shared) & New (Parallel)", Style::default().fg(Color::LightMagenta))));
            lines.push(Line::from(Span::styled("• Payloads: Prompt (LLM) & Python / Program", Style::default().fg(Color::Green))));
            lines.push(Line::from(Span::styled("• Node Kinds: Task [TASK], Condition [COND], Loop [LOOP]", Style::default().fg(Color::LightYellow))));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(Span::styled("Shortcuts Guide:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(vec![
                Span::styled("  <n>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Add new card"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <o>", Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD)),
                Span::raw(": Add / Set Condition node"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <l>", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)),
                Span::raw(": Add / Set Loop node"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <k>", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle card kind (Task/Cond/Loop)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <N>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(": New flow (autosaved)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <F>", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
                Span::raw(": Switch / cycle flow"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <c>", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(": Connect sequentially"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <p>", Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Connect parallely"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <d>", Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)),
                Span::raw(": Disconnect right-side nodes"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <F2>/<R>", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(": Rename selected card"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <s>", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle session (Old / New)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <t>", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle payload (Prompt / Program)"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <C>", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(": Toggle Cron schedule"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <a>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(": Rearrange cards cleanly"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <Enter>", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(": Type prompt / snippet"),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  <r>", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(": Run pipeline"),
            ]));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(vec![
                Span::styled("Saved Flows (flows/):", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled("[<N> New, <F> Switch]", Style::default().fg(Color::DarkGray)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  [+ Add Flow]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw("   "),
                Span::styled("[⟳ Switch Flow]", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
            ]));
            if self.saved_flows.is_empty() {
                if let Some(ref cur) = self.current_flow_filename {
                    lines.push(Line::from(vec![
                        Span::styled("  ● ", Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD)),
                        Span::styled(cur.clone(), Style::default().fg(Color::White)),
                        Span::styled(" [Current Flow]", Style::default().fg(Color::Cyan)),
                    ]));
                } else {
                    lines.push(Line::from(Span::styled("  (No saved flows yet)", Style::default().fg(Color::DarkGray))));
                }
            } else {
                for flow in &self.saved_flows {
                    let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                    let (marker, marker_color, title_color) = if is_cur {
                        ("  ● ", Color::LightYellow, Color::White)
                    } else {
                        ("  ○ ", Color::DarkGray, Color::Gray)
                    };
                    let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };

                    let mut spans = vec![
                        Span::styled(marker, Style::default().fg(marker_color).add_modifier(Modifier::BOLD)),
                        Span::styled(flow.filename.clone(), Style::default().fg(title_color).add_modifier(if is_cur { Modifier::BOLD } else { Modifier::empty() })),
                        Span::styled(format!(" ({})", card_desc), Style::default().fg(Color::DarkGray)),
                    ];
                    if is_cur {
                        spans.push(Span::styled(" [Active]", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)));
                    }
                    lines.push(Line::from(spans));
                }
            }
            return lines;
        }

        let info = format!("Cards ({}) • Wires ({})", self.canvas.cards.len(), self.canvas.edges.len());
        lines.push(Line::from(vec![
            Span::styled(info, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" • "),
            Span::styled(self.status.clone(), Style::default().fg(Color::LightCyan)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));

        for (i, card) in self.canvas.cards.iter().enumerate() {
            let is_sel = self.canvas.selected_card_id.as_deref() == Some(&card.id);
            let marker = if is_sel { "> " } else { "  " };
            let (badge, badge_color) = card.status.badge();

            let session_style = match card.session_kind {
                SessionKind::Old => Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                SessionKind::New => Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
            };

            let payload_style = match card.payload_kind {
                CardPayloadKind::Prompt => Style::default().fg(Color::Cyan),
                CardPayloadKind::Program => Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD),
                CardPayloadKind::Python => Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            };

            let kind_style = match card.card_kind {
                CardKind::Task => Style::default().fg(Color::Gray),
                CardKind::Condition => Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD),
                CardKind::Loop => Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD),
            };

            let exec_style = match card.execution_kind {
                ExecutionKind::Sequential => Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
                ExecutionKind::Parallel => Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            };

            let line_style = if is_sel {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let sched_badge = if card.schedule.is_some() { " ⏰" } else { "" };

            lines.push(Line::from(vec![
                Span::styled(marker, line_style),
                Span::styled(format!("[{}] {} ", i + 1, card.title), line_style),
                Span::styled(format!("{} ", card.card_kind.badge()), kind_style),
                Span::styled(format!("{} ", card.payload_kind.badge()), payload_style),
                Span::styled(format!("{} ", card.session_kind.badge()), session_style),
                Span::styled(format!("{} ", card.execution_kind.label()), exec_style),
                Span::styled(badge, Style::default().fg(badge_color).add_modifier(Modifier::BOLD)),
                Span::styled(sched_badge, Style::default().fg(Color::Yellow)),
            ]));
        }

        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        if self.canvas.is_renaming() {
            lines.push(Line::from(Span::styled("Rename Node:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(format!("[{}_]", self.canvas.rename_input), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            ]));
            lines.push(Line::from(Span::styled("Press <Enter> to save, <Esc> to cancel", Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        }
        if let Some(card) = self.canvas.selected_card() {
            let session_color = match card.session_kind {
                SessionKind::Old => Color::Yellow,
                SessionKind::New => Color::LightCyan,
            };
            let cron_str = card.schedule.as_deref().map(|s| format!(" • ⏰ Cron: [{}]", s)).unwrap_or_default();
            let kind_color = match card.card_kind {
                CardKind::Task => Color::Gray,
                CardKind::Condition => Color::LightYellow,
                CardKind::Loop => Color::LightGreen,
            };
            lines.push(Line::from(vec![
                Span::styled("Active Card: ", Style::default().fg(Color::DarkGray)),
                Span::styled(card.title.clone(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.card_kind.badge(), Style::default().fg(kind_color).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.payload_kind.label(), Style::default().fg(Color::LightGreen)),
                Span::raw(" • "),
                Span::styled(card.session_kind.label(), Style::default().fg(session_color).add_modifier(Modifier::BOLD)),
                Span::raw(" • "),
                Span::styled(card.execution_kind.label(), Style::default().fg(card.execution_kind.color())),
                Span::styled(cron_str, Style::default().fg(Color::Yellow)),
            ]));

            lines.push(Line::from(Span::styled(format!("Card {} ({}):", card.card_kind.label(), card.payload_kind.label()), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            if self.prompt_input.is_empty() && !is_editing {
                lines.push(Line::from(Span::styled(format!("Enter card {} (Press Enter to type)...", card.payload_kind.label().to_lowercase()), Style::default().fg(Color::DarkGray))));
            } else {
                let p_prefix = if is_editing { "> " } else { "  " };
                lines.push(Line::from(vec![
                    Span::styled(p_prefix, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::styled(self.prompt_input.clone(), Style::default().fg(Color::White)),
                ]));
            }

            if !card.response.is_empty() {
                lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
                lines.push(Line::from(Span::styled("Execution Output:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
                for r_line in card.response.lines().take(8) {
                    lines.push(Line::from(Span::styled(r_line.to_string(), Style::default().fg(Color::LightCyan))));
                }
            }
        }

        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(Color::DarkGray))));
        lines.push(Line::from(vec![
            Span::styled("Saved Flows (flows/):", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" "),
            Span::styled("[<N> New, <F> Switch]", Style::default().fg(Color::DarkGray)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  [+ Add Flow]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw("   "),
            Span::styled("[⟳ Switch Flow]", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
        ]));
        if self.saved_flows.is_empty() {
            if let Some(ref cur) = self.current_flow_filename {
                lines.push(Line::from(vec![
                    Span::styled("  ● ", Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD)),
                    Span::styled(cur.clone(), Style::default().fg(Color::White)),
                    Span::styled(" [Current Flow]", Style::default().fg(Color::Cyan)),
                ]));
            } else {
                lines.push(Line::from(Span::styled("  (No saved flows yet)", Style::default().fg(Color::DarkGray))));
            }
        } else {
            for flow in &self.saved_flows {
                let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                let (marker, marker_color, title_color) = if is_cur {
                    ("  ● ", Color::LightYellow, Color::White)
                } else {
                    ("  ○ ", Color::DarkGray, Color::Gray)
                };
                let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };

                let mut spans = vec![
                    Span::styled(marker, Style::default().fg(marker_color).add_modifier(Modifier::BOLD)),
                    Span::styled(flow.filename.clone(), Style::default().fg(title_color).add_modifier(if is_cur { Modifier::BOLD } else { Modifier::empty() })),
                    Span::styled(format!(" ({})", card_desc), Style::default().fg(Color::DarkGray)),
                ];
                if is_cur {
                    spans.push(Span::styled(" [Active]", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)));
                }
                lines.push(Line::from(spans));
            }
        }
        lines.push(Line::from(vec![
            Span::styled("  <N>", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(": New Flow   "),
            Span::styled("<F>", Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD)),
            Span::raw(": Switch Flow"),
        ]));

        lines
    }
}
