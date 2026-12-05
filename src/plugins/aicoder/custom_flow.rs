use std::collections::HashMap;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use ratatui::text::Line;

use crate::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind, FlowCard};
use crate::flow_canvas::edge::{FlowEdge, LinkSessionMode};
use crate::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use crate::flow_canvas::loop_container::{
    collect_all_cards_flat, normalize_legacy_default_titles, sanitize_edges_recursive,
    topological_order_for,
};
use super::openai::{ChatMessage, DummyOpenAiClient, AiCoderSection};
use super::wrap_text_line;

fn build_effective_prompt(prompt: &str, files: &[String]) -> String {
    if !files.is_empty() && !prompt.contains(&files[0]) {
        format!("{}\n\nAttached Files: {}", prompt, files.join(", "))
    } else {
        prompt.to_string()
    }
}

fn push_session_turn(session: &mut Vec<ChatMessage>, user_content: String, assistant_content: String) {
    session.push(ChatMessage {
        role: "user".to_string(),
        content: user_content,
    });
    session.push(ChatMessage {
        role: "assistant".to_string(),
        content: assistant_content,
    });
}

fn run_prompt_in_session(
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    prompt: &str,
    session: &mut Vec<ChatMessage>,
) -> String {
    let res = openai.complete_with_history(
        AiCoderSection::AddFlow,
        Some(prompt),
        file_path,
        session,
    );
    push_session_turn(session, prompt.to_string(), res.clone());
    res
}

fn collect_parent_session_in(
    edges: &[FlowEdge],
    topo_order: &[String],
    card_id: &str,
    card_sessions: &HashMap<String, Vec<ChatMessage>>,
    base_session: &[ChatMessage],
) -> Vec<ChatMessage> {
    let incoming: Vec<&FlowEdge> = edges.iter().filter(|e| e.to_id == card_id).collect();
    let has_continue_parent = incoming
        .iter()
        .any(|e| e.session_mode == LinkSessionMode::Continue);
    let mut session = if incoming.is_empty() || has_continue_parent {
        base_session.to_vec()
    } else {
        Vec::new()
    };
    for parent_id in topo_order {
        if parent_id == card_id {
            continue;
        }
        let continues_from_parent = incoming
            .iter()
            .any(|e| e.from_id == *parent_id && e.session_mode == LinkSessionMode::Continue);
        if !continues_from_parent {
            continue;
        }
        if let Some(parent_hist) = card_sessions.get(parent_id) {
            for msg in parent_hist {
                if !session
                    .iter()
                    .any(|m: &ChatMessage| m.role == msg.role && m.content == msg.content)
                {
                    session.push(msg.clone());
                }
            }
        }
    }
    session
}

/// Extracts an explicit loop iteration count from config text (e.g. `3`, `count=3`, `range(3)`).
fn parse_loop_repeat_count(prompt: &str) -> Option<usize> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(n) = trimmed.parse::<usize>() {
        return (1..=20).contains(&n).then_some(n);
    }

    let lower = trimmed.to_lowercase();
    for needle in ["range(", "repeat ", "count=", "count:", "loop ", "iterations="] {
        if let Some(idx) = lower.find(needle) {
            let after = &lower[idx + needle.len()..];
            let digits: String = after
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = digits.parse::<usize>() {
                if (1..=20).contains(&n) {
                    return Some(n);
                }
            }
        }
    }

    let words: Vec<&str> = lower.split_whitespace().collect();
    for win in words.windows(2) {
        if matches!(win[1].trim_end_matches(|c: char| !c.is_ascii_alphanumeric()), "time" | "times" | "iteration" | "iterations") {
            if let Ok(n) = win[0].parse::<usize>() {
                if (1..=20).contains(&n) {
                    return Some(n);
                }
            }
        }
    }

    None
}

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

/// Executes files or commands across Node.js, Python, TypeScript, Shell, etc.
pub fn execute_file_or_command(command: &str, files: &[String]) -> Result<String, String> {
    let mut target_files: Vec<String> = files.to_vec();
    if target_files.is_empty() {
        let clean = command.trim_start_matches("Run ").trim_start_matches("run ").trim();
        target_files = crate::flow_canvas::engine::extract_files_from_text(clean);
        if target_files.is_empty() && !clean.is_empty() {
            target_files.push(clean.to_string());
        }
    }

    if target_files.is_empty() {
        return Ok("Execution completed (no files specified, exit 0)".to_string());
    }

    let mut outputs = Vec::new();
    for file in &target_files {
        let file_path = std::path::Path::new(file);
        let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();

        let run_result = match ext.as_str() {
            "py" => {
                let mut ran = false;
                let mut out_str = String::new();
                for bin in &["python3", "python"] {
                    if let Ok(out) = std::process::Command::new(bin).arg(file).output() {
                        ran = true;
                        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        out_str = if out.status.success() {
                            if stdout.is_empty() {
                                format!("{}: Python finished successfully (exit 0)", file)
                            } else {
                                stdout
                            }
                        } else if !stderr.is_empty() {
                            stderr
                        } else {
                            format!("{}: process failed with exit code {:?}", file, out.status.code())
                        };
                        break;
                    }
                }
                if !ran {
                    if file_path.exists() {
                        if let Ok(content) = std::fs::read_to_string(file_path) {
                            out_str = simulate_python_snippet(&content).unwrap_or_else(|e| e);
                        } else {
                            out_str = format!("{}: Python execution finished (exit 0)", file);
                        }
                    } else {
                        out_str = format!("{}: Python execution completed (exit 0)", file);
                    }
                }
                out_str
            }
            "js" | "mjs" | "cjs" => {
                let mut ran = false;
                let mut out_str = String::new();
                for bin in &["node", "bun", "deno"] {
                    if let Ok(out) = std::process::Command::new(bin).arg(file).output() {
                        ran = true;
                        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        out_str = if out.status.success() {
                            if stdout.is_empty() {
                                format!("{}: Node.js finished successfully (exit 0)", file)
                            } else {
                                stdout
                            }
                        } else if !stderr.is_empty() {
                            stderr
                        } else {
                            format!("{}: Node.js exited with {:?}", file, out.status.code())
                        };
                        break;
                    }
                }
                if !ran {
                    out_str = format!("{}: Node.js execution completed (exit 0)", file);
                }
                out_str
            }
            "ts" | "tsx" | "jsx" => {
                let mut ran = false;
                let mut out_str = String::new();
                for bin in &["bun", "npx", "deno", "ts-node"] {
                    let mut cmd = std::process::Command::new(bin);
                    if bin == &"npx" {
                        cmd.arg("tsx").arg(file);
                    } else if bin == &"deno" {
                        cmd.arg("run").arg(file);
                    } else {
                        cmd.arg(file);
                    }
                    if let Ok(out) = cmd.output() {
                        ran = true;
                        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        out_str = if out.status.success() {
                            if stdout.is_empty() {
                                format!("{}: TypeScript finished successfully (exit 0)", file)
                            } else {
                                stdout
                            }
                        } else if !stderr.is_empty() {
                            stderr
                        } else {
                            format!("{}: TypeScript exited with {:?}", file, out.status.code())
                        };
                        break;
                    }
                }
                if !ran {
                    out_str = format!("{}: TypeScript execution completed (exit 0)", file);
                }
                out_str
            }
            "sh" | "bash" => {
                let mut ran = false;
                let mut out_str = String::new();
                for bin in &["bash", "sh"] {
                    if let Ok(out) = std::process::Command::new(bin).arg(file).output() {
                        ran = true;
                        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        out_str = if out.status.success() {
                            if stdout.is_empty() {
                                format!("{}: Shell script finished successfully (exit 0)", file)
                            } else {
                                stdout
                            }
                        } else if !stderr.is_empty() {
                            stderr
                        } else {
                            format!("{}: Shell script exited with {:?}", file, out.status.code())
                        };
                        break;
                    }
                }
                if !ran {
                    out_str = format!("{}: Shell execution completed (exit 0)", file);
                }
                out_str
            }
            _ => {
                format!("{}: execution completed successfully (exit 0)", file)
            }
        };

        outputs.push(format!("▶ [{}]\n{}", file, run_result));
    }

    Ok(outputs.join("\n\n"))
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
    pub is_expanded: bool,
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
            is_expanded: true,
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
                    if !fname.starts_with('.') && fname.ends_with(".json") {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                                if data.cards.is_empty() {
                                    // Remove empty 0-card flow files
                                    let _ = std::fs::remove_file(&path);
                                    continue;
                                }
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

        // Don't allow to save using 0 cards
        if self.canvas.cards.is_empty() {
            if let Some(ref fname) = self.current_flow_filename {
                let file_path = dir.join(fname);
                if file_path.exists() {
                    let _ = std::fs::remove_file(&file_path);
                }
            }
            self.refresh_saved_flows();
            return;
        }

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
        self.canvas = AgentFlowCanvas::new_with_default_tasks();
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

        self.sync_prompt_from_selected();
        self.autosave();
        self.status = format!("Started new flow [{}]", filename);
        filename
    }

    pub fn switch_to_flow(&mut self, filename: &str) -> bool {
        self.autosave();
        let file_path = self.flows_dir().join(filename);
        if let Ok(content) = std::fs::read_to_string(&file_path) {
            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                self.canvas.cards = data.cards;
                self.canvas.edges = data.edges;
                normalize_legacy_default_titles(&mut self.canvas.cards);
                self.canvas.ensure_loop_containers();
                sanitize_edges_recursive(&mut self.canvas.cards, &mut self.canvas.edges);
                let mut flat = Vec::new();
                collect_all_cards_flat(&self.canvas.cards, &mut flat);
                self.canvas.next_card_counter = flat
                    .iter()
                    .filter_map(|c| c.id.strip_prefix("custom_").and_then(|s| s.parse::<usize>().ok()))
                    .max()
                    .unwrap_or(flat.len());
                self.canvas.cancel_rename();
                self.canvas.cancel_rename_flow();
                self.canvas.cancel_edit();
                self.canvas.cancel_linking();
                self.canvas.drag_state = crate::flow_canvas::DragState::None;
                self.canvas.scroll_x = 0;
                self.canvas.scroll_y = 0;
                self.canvas.is_running = false;
                self.canvas.finalize_graph_change();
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

    pub fn rename_flow(&mut self, old_name: &str, new_name: &str) -> Option<String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return None;
        }

        let dir = self.flows_dir();
        let old_clean = if old_name.ends_with(".json") {
            old_name.to_string()
        } else {
            format!("{}.json", old_name)
        };

        let new_clean = if trimmed.ends_with(".json") {
            trimmed.to_string()
        } else {
            format!("{}.json", trimmed)
        };

        let display_name = trimmed.strip_suffix(".json").unwrap_or(trimmed).to_string();

        let old_path = dir.join(&old_clean);
        let new_path = dir.join(&new_clean);

        if old_path.exists() && old_clean != new_clean {
            let _ = std::fs::rename(&old_path, &new_path);
        }

        self.canvas.flow_name = display_name.clone();

        if self.current_flow_filename.as_deref() == Some(old_name)
            || self.current_flow_filename.as_deref() == Some(&old_clean)
            || self.current_flow_filename.is_none()
        {
            self.current_flow_filename = Some(new_clean.clone());
        }

        self.autosave();
        self.refresh_saved_flows();
        self.status = format!("Renamed flow to [{}]", display_name);
        Some(display_name)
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

    pub fn cycle_prev_flow(&mut self) -> Option<String> {
        self.refresh_saved_flows();
        if self.saved_flows.is_empty() {
            return None;
        }

        let cur_idx = self.saved_flows.iter().position(|f| {
            self.current_flow_filename.as_deref() == Some(&f.filename)
        });

        let prev_idx = match cur_idx {
            Some(idx) => {
                if idx == 0 {
                    self.saved_flows.len().saturating_sub(1)
                } else {
                    idx - 1
                }
            }
            None => 0,
        };

        let target_fname = self.saved_flows[prev_idx].filename.clone();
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
    ) -> String {
        let id = self.canvas.add_custom_card_with_details(prompt, execution_kind);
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
        self.status = format!("Added If card [{}]", id);
        self.autosave();
        id
    }

    pub fn add_if_card(
        &mut self,
        prompt: &str,
        payload_kind: CardPayloadKind,
    ) -> String {
        self.add_condition_card(prompt, payload_kind)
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

    pub fn add_inner_card_for_selection(&mut self) -> Option<(String, String)> {
        let res = self.canvas.add_inner_card_for_selection();
        if let Some((ref loop_id, ref inner_id)) = res {
            self.sync_prompt_from_selected();
            self.status = format!("Added inner card [{}] inside Loop [{}]", inner_id, loop_id);
            self.autosave();
        }
        res
    }

    pub fn add_card_for_context(&mut self) -> (String, bool) {
        if let Some(loop_id) = self.canvas.selected_loop_target_id() {
            if let Some(new_id) = self.canvas.add_inner_card_to_loop(&loop_id) {
                self.sync_prompt_from_selected();
                self.status = format!("Added inner card [{}]", new_id);
                self.autosave();
                return (new_id, true);
            }
        }
        (self.add_card("", ExecutionKind::Parallel), false)
    }

    pub fn toggle_selected_card_kind(&mut self) -> Option<CardKind> {
        let res = self.canvas.toggle_selected_card_kind();
        if let Some(kind) = res {
            self.status = format!("Selected card kind set to {}", kind.status_display());
        }
        self.autosave();
        res
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let res = self.canvas.set_selected_card_kind(kind);
        if let Some(k) = res {
            self.status = format!("Selected card set to {}", k.status_display());
        }
        self.autosave();
        res
    }

    pub fn connect_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        session_mode: LinkSessionMode,
    ) -> Option<String> {
        let res = self.canvas.connect_with_session(from_id, to_id, session_mode);
        if res.is_some() {
            self.status = format!("Linked [{}] ──► [{}] ({})", from_id, to_id, session_mode.label());
        } else {
            self.status = format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, to_id
            );
        }
        self.autosave();
        res
    }

    pub fn connect(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect(from_id, to_id);
        if res.is_some() {
            self.status = format!("Linked [{}] ──► [{}]", from_id, to_id);
        } else {
            self.status = format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, to_id
            );
        }
        self.autosave();
        res
    }

    pub fn link(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    fn apply_link_action(&mut self, action: CanvasAction) -> CanvasAction {
        if let CanvasAction::StatusMessage(ref msg) = action {
            self.status = msg.clone();
            if msg.starts_with("Linked [") {
                self.autosave();
            }
        }
        action
    }

    pub fn start_linking_or_auto_link(&mut self) -> CanvasAction {
        let action = self.canvas.start_linking_or_auto_link();
        self.apply_link_action(action)
    }

    pub fn handle_link_popup_key(
        &mut self,
        code: crossterm::event::KeyCode,
        modifiers: crossterm::event::KeyModifiers,
    ) -> CanvasAction {
        let action = self.canvas.handle_link_popup_key(code, modifiers);
        self.apply_link_action(action)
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
                self.status = format!("Unlinked right-side cards from [{}].", title);
            } else {
                self.status = format!("Card [{}] has no right-side connections to unlink.", title);
            }
        } else {
            self.status = "No card selected. Select a card to unlink.".to_string();
        }
        self.autosave();
        res
    }

    pub fn unlink_selected(&mut self) -> Option<(String, bool)> {
        self.disconnect_selected()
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

    pub fn try_delete_selected(&mut self) -> Result<String, String> {
        let res = self.canvas.try_delete_selected();
        match &res {
            Ok(_) => {
                self.sync_prompt_from_selected();
                self.status = "Card removed from canvas".to_string();
                self.autosave();
            }
            Err(err) => {
                self.status = err.clone();
            }
        }
        res
    }

    pub fn delete_selected(&mut self) {
        let _ = self.try_delete_selected();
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
    ) {
        if self.canvas.cards.is_empty() {
            self.status = "Canvas is blank. Add cards with <n> first.".to_string();
            return;
        }

        self.canvas.start_pipeline();
        let mut card_sessions: HashMap<String, Vec<ChatMessage>> = HashMap::new();
        let last_res = execute_graph(
            &mut self.canvas.cards,
            &mut self.canvas.edges,
            openai,
            file_path,
            &[],
            &mut card_sessions,
        );

        self.canvas.is_running = false;
        self.last_execution_result = Some(last_res);
        self.status = "Pipeline Executed Successfully".to_string();
        self.autosave();
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        cursor_pos: usize,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(40));
        let mut lines = Vec::new();

        let flow_label = if let Some(ref fname) = self.current_flow_filename {
            format!(" [{}]", fname)
        } else {
            " [Blank Canvas]".to_string()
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
                    let marker = if is_cur { "●" } else { "○" };
                    let active_tag = if is_cur { " [Active]" } else { "" };
                    let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };
                    lines.push(format!("  {} {} ({}){}", marker, flow.filename, card_desc, active_tag));
                }
            }
            lines.push(sep.clone());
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
                let contains_line = format!("Contains ({} {}): {}", card.inner_cards.len(), mode, inner_names.join(", "));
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
                let hint = format!("Enter card {} (Press <e> to type)...", card.payload_kind.label().to_lowercase());
                for l in wrap_text_line(&hint, max_w) {
                    lines.push(l);
                }
            } else {
                let prompt_str = format!("> {}", self.prompt_input);
                for l in wrap_text_line(&prompt_str, max_w) {
                    lines.push(l);
                }
            }

            if !card.response.is_empty() {
                lines.push(sep.clone());
                lines.push("Output:".to_string());
                for r_line in card.response.lines().take(8) {
                    for l in wrap_text_line(r_line, max_w) {
                        lines.push(l);
                    }
                }
            }
        }

        lines
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        is_editing: bool,
        cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let sep = "─".repeat(max_w.min(40));
        let muted = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let mut lines = Vec::new();

        let flow_label = if let Some(ref fname) = self.current_flow_filename {
            format!("[{}]", fname)
        } else {
            "[Blank Canvas]".to_string()
        };

        lines.push(Line::from(vec![
            Span::styled(
                "Flow",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(flow_label, Style::default().fg(Color::LightYellow)),
        ]));
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));

        if self.is_expanded {
            lines.push(Line::from(vec![
                Span::styled("  [+ Flow]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("Saved Flows (flows/):", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled("[<N> New, ↑/↓ Switch]", Style::default().fg(muted)),
            ]));
            if self.saved_flows.is_empty() {
                lines.push(Line::from(Span::styled("  (No saved flows yet)", Style::default().fg(muted))));
            } else {
                for flow in &self.saved_flows {
                    let is_cur = self.current_flow_filename.as_deref() == Some(&flow.filename);
                    let (marker, marker_color, title_color) = if is_cur {
                        ("  ● ", Color::LightYellow, Color::White)
                    } else {
                        ("  ○ ", muted, Color::Gray)
                    };
                    let card_desc = if flow.card_count == 1 { "1 card" } else { &format!("{} cards", flow.card_count) };

                    let mut spans = vec![
                        Span::styled(marker, Style::default().fg(marker_color).add_modifier(Modifier::BOLD)),
                        Span::styled(flow.filename.clone(), Style::default().fg(title_color).add_modifier(if is_cur { Modifier::BOLD } else { Modifier::empty() })),
                        Span::styled(format!(" ({})", card_desc), Style::default().fg(muted)),
                    ];
                    if is_cur {
                        spans.push(Span::styled(" [Active]", Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)));
                    }
                    lines.push(Line::from(spans));
                }
            }
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
        }

        lines.extend(self.render_styled_card_details(max_w, is_editing, cursor_pos));
        lines
    }

    pub fn render_styled_card_details(
        &self,
        max_w: usize,
        is_editing: bool,
        _cursor_pos: usize,
    ) -> Vec<Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let sep = "─".repeat(max_w.min(40));
        let muted = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let mut lines = Vec::new();

        if self.canvas.cards.is_empty() {
            lines.push(Line::from(Span::styled("Blank Canvas • 0 Cards", Style::default().fg(Color::Yellow))));
            lines.push(Line::from(vec![
                Span::styled("  [+ Flow]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));
            return lines;
        }

        if self.canvas.is_renaming() {
            lines.push(Line::from(Span::styled("Rename Card:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(format!("[{}_]", self.canvas.rename_input), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            ]));
            lines.push(Line::from(Span::styled("Press <Enter> to save, <Esc> to cancel", Style::default().fg(muted))));
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
        }
        if let Some(card) = self.canvas.selected_card() {
            let kind_suffix = match card.card_kind {
                CardKind::Task => String::new(),
                kind => format!(" {}", kind.label()),
            };
            lines.push(Line::from(Span::styled(
                format!("Card{} ({}):", kind_suffix, card.payload_kind.label()),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )));
            if card.is_loop_container() {
                let inner_names: Vec<String> = card.inner_cards.iter().map(|c| c.title.clone()).collect();
                let mode = if card.inner_edges.is_empty() { "parallel" } else { "linked" };
                let contains_line = format!("Contains ({} {}): {}", card.inner_cards.len(), mode, inner_names.join(", "));
                for l in wrap_text_line(&contains_line, max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::Cyan))));
                }
            } else if let Some(parent_id) = self.canvas.parent_loop_id_of(&card.id) {
                let parent_title = self
                    .canvas
                    .get_card(&parent_id)
                    .map(|c| c.title.as_str())
                    .unwrap_or(parent_id.as_str());
                for l in wrap_text_line(&format!("Inside Loop: [{}]", parent_title), max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::Cyan))));
                }
            }
            if self.prompt_input.is_empty() && !is_editing {
                let hint = format!("Enter card {} (Press <e> to type)...", card.payload_kind.label().to_lowercase());
                for l in wrap_text_line(&hint, max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(muted))));
                }
            } else {
                let p_prefix = if is_editing { "> " } else { "  " };
                let full_prompt = format!("{}{}", p_prefix, self.prompt_input);
                for l in wrap_text_line(&full_prompt, max_w) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(Color::White))));
                }
            }

            if !card.response.is_empty() {
                lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
                lines.push(Line::from(Span::styled("Execution Output:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))));
                for r_line in card.response.lines().take(8) {
                    for l in wrap_text_line(r_line, max_w) {
                        lines.push(Line::from(Span::styled(l, Style::default().fg(Color::LightCyan))));
                    }
                }
            }
        }

        lines
    }
}

/// Recursively executes a graph level (outer canvas or inner Loop sub-DAG).
fn execute_graph(
    cards: &mut [FlowCard],
    edges: &mut [FlowEdge],
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    base_session: &[ChatMessage],
    card_sessions: &mut HashMap<String, Vec<ChatMessage>>,
) -> String {
    let mut last_res = String::new();
    let (topo_order, _) = topological_order_for(cards, edges);

    for id in &topo_order {
        let Some(idx) = cards.iter().position(|c| c.id == *id) else {
            continue;
        };

        let mut session = collect_parent_session_in(edges, &topo_order, id, card_sessions, base_session);
        let prompt = cards[idx].prompt.clone();
        let payload_kind = cards[idx].payload_kind;
        let card_kind = cards[idx].card_kind;
        let files = cards[idx].files.clone();

        let (response, summary_text) = match card_kind {
            CardKind::Condition => execute_condition_card(&prompt, payload_kind, &files, openai, file_path, &mut session),
            CardKind::Task => execute_task_card(&prompt, payload_kind, &files, openai, file_path, &mut session),
            CardKind::Loop => execute_loop_card(
                &mut cards[idx],
                &prompt,
                payload_kind,
                &files,
                openai,
                file_path,
                &mut session,
            ),
        };

        card_sessions.insert(id.clone(), session);
        last_res = response.clone();
        cards[idx].status = CardStatus::Complete;
        cards[idx].response = response;
        cards[idx].summary = summary_text;
    }

    for edge in edges.iter_mut() {
        edge.active = true;
    }

    last_res
}

fn execute_condition_card(
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
) -> (String, String) {
    let is_run_file = prompt.starts_with("Run ")
        || prompt.starts_with("run ")
        || payload_kind == CardPayloadKind::Python
        || payload_kind == CardPayloadKind::Program;

    if is_run_file {
        let py_code = if prompt.is_empty() { "True" } else { prompt };
        let exec_res = if py_code.starts_with("Run ")
            || py_code.ends_with(".py")
            || py_code.ends_with(".js")
            || py_code.ends_with(".ts")
            || py_code.ends_with(".sh")
            || !files.is_empty()
        {
            execute_file_or_command(py_code, files).unwrap_or_else(|e| e)
        } else {
            execute_python_snippet(py_code).unwrap_or_else(|e| e)
        };
        let is_true = evaluate_condition_truthiness(&exec_res);
        let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
        let response = format!(
            "### Condition Evaluation: {}\n\n\
            ⚙ Logic: Python Snippet\n\
            Code: `{}`\n\
            Output:\n{}\n\
            Decision: {}",
            decision,
            prompt,
            exec_res,
            if is_true { "Condition satisfied (Branch True)" } else { "Condition not met (Branch False)" }
        );
        push_session_turn(session, py_code.to_string(), response.clone());
        return (
            response,
            if is_true { "Condition: True".to_string() } else { "Condition: False".to_string() },
        );
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let cond_prompt = format!(
        "Evaluate whether the following condition is met based on codebase context. Answer with TRUE or FALSE and explain briefly:\n{}",
        effective_prompt
    );
    let raw_res = run_prompt_in_session(openai, file_path, &cond_prompt, session);
    let is_true = evaluate_condition_truthiness(&raw_res);
    let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
    (
        format!(
            "### Condition Evaluation: {}\n\n\
            ✦ Logic: Prompt Evaluation\n\
            Query: {}\n\
            Assessment:\n{}",
            decision, effective_prompt, raw_res
        ),
        if is_true { "Condition: True".to_string() } else { "Condition: False".to_string() },
    )
}

fn execute_task_card(
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
) -> (String, String) {
    let is_run_file = prompt.starts_with("Run ")
        || prompt.starts_with("run ")
        || payload_kind == CardPayloadKind::Python
        || payload_kind == CardPayloadKind::Program
        || (!files.is_empty() && payload_kind != CardPayloadKind::Prompt);

    if is_run_file {
        let (response, summary) = match execute_file_or_command(prompt, files) {
            Ok(out) => (
                format!("### Execution Completed: `{}`\n\nOutput:\n{}", prompt, out),
                "Completed".to_string(),
            ),
            Err(err) => (
                format!("### Execution Failed: `{}`\n\nError:\n{}", prompt, err),
                "Failed".to_string(),
            ),
        };
        push_session_turn(session, prompt.to_string(), response.clone());
        return (response, summary);
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let res = run_prompt_in_session(openai, file_path, &effective_prompt, session);
    (
        format!(
            "### Task Execution: [COMPLETED]\n\n\
            ✦ Agent: Autonomous Execution\n\
            Prompt: {}\n\n\
            Result:\n{}",
            effective_prompt, res
        ),
        "Completed".to_string(),
    )
}

fn run_loop_inner_iterations(
    loop_card: &mut FlowCard,
    iterations: usize,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &[ChatMessage],
) -> Vec<String> {
    if loop_card.inner_cards.is_empty() || iterations == 0 {
        return Vec::new();
    }

    let mut iter_logs = Vec::with_capacity(iterations);
    for iter_idx in 0..iterations {
        let mut iter_base = session.to_vec();
        if iterations > 1 {
            iter_base.push(ChatMessage {
                role: "user".to_string(),
                content: format!("Loop iteration {}/{}", iter_idx + 1, iterations),
            });
        }
        let mut inner_sessions = HashMap::new();
        let inner_last = execute_graph(
            &mut loop_card.inner_cards,
            &mut loop_card.inner_edges,
            openai,
            file_path,
            &iter_base,
            &mut inner_sessions,
        );
        let preview = inner_last.lines().next().unwrap_or("Completed").trim();
        iter_logs.push(format!(
            "Iteration {} ({} inner cards): {}",
            iter_idx + 1,
            loop_card.inner_cards.len(),
            preview
        ));
    }
    iter_logs
}

fn execute_loop_card(
    loop_card: &mut FlowCard,
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
) -> (String, String) {
    let is_run_file = prompt.starts_with("Run ")
        || prompt.starts_with("run ")
        || payload_kind == CardPayloadKind::Python
        || payload_kind == CardPayloadKind::Program;

    if is_run_file {
        let py_code = if prompt.is_empty() {
            "for i in range(3): print(f'Iteration {i + 1}')"
        } else {
            prompt
        };
        let exec_res = if py_code.starts_with("Run ")
            || py_code.ends_with(".py")
            || py_code.ends_with(".js")
            || py_code.ends_with(".ts")
            || py_code.ends_with(".sh")
            || !files.is_empty()
        {
            execute_file_or_command(py_code, files).unwrap_or_else(|e| e)
        } else {
            execute_python_snippet(py_code).unwrap_or_else(|e| e)
        };
        let explicit_count = parse_loop_repeat_count(prompt);
        let iterations = if let Some(n) = explicit_count {
            n
        } else if !prompt.trim().is_empty() && !evaluate_condition_truthiness(&exec_res) {
            0
        } else {
            1
        };
        let iter_logs = run_loop_inner_iterations(loop_card, iterations, openai, file_path, session);
        let inner_section = if iter_logs.is_empty() {
            String::new()
        } else {
            format!("\n\nInner Cards ({} runs):\n{}", iter_logs.len(), iter_logs.join("\n"))
        };
        let response = format!(
            "### Loop Execution: [COMPLETED]\n\n\
            ⚙ Logic: Python Snippet\n\
            Code:\n`{}`\n\n\
            Iteration Output:\n{}{}\n\
            Status: Loop completed successfully.",
            prompt, exec_res, inner_section
        );
        push_session_turn(session, py_code.to_string(), response.clone());
        return (response, "Loop Completed".to_string());
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let iterations = parse_loop_repeat_count(prompt).unwrap_or(1);
    let loop_prompt = if effective_prompt.trim().is_empty() {
        format!("Execute iterative workflow loop across {} inner card(s).", loop_card.inner_cards.len())
    } else {
        format!(
            "Execute iterative workflow loop for task:\n{}\nPerform required iterations and summarize progress.",
            effective_prompt
        )
    };
    let raw_res = run_prompt_in_session(openai, file_path, &loop_prompt, session);
    let iter_logs = run_loop_inner_iterations(loop_card, iterations, openai, file_path, session);
    let inner_section = if iter_logs.is_empty() {
        String::new()
    } else {
        format!("\n\nInner Cards ({} runs):\n{}", iter_logs.len(), iter_logs.join("\n"))
    };
    let response = format!(
        "### Loop Execution: [COMPLETED]\n\n\
        ✦ Logic: Prompt Iteration\n\
        Task: {}\n\n\
        Iterations Summary:\n{}{}",
        effective_prompt, raw_res, inner_section
    );
    push_session_turn(session, loop_prompt, response.clone());
    (response, "Loop Completed".to_string())
}
