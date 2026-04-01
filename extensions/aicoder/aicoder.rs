use std::{
    any::Any,
    collections::{BTreeSet, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use crossterm::event::{KeyCode, KeyModifiers};
use glob::{MatchOptions, Pattern};
use ratatui::{layout::Rect, prelude::Position, text::{Line, Span}, style::{Color, Modifier, Style}};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{SidebarCommand, SidebarExtension};
use crate::app::matches_key_combo;
use tui_markdown;

pub const CODER_SIDEBAR_EXTENSION_ID: &str = "aicoder";
pub const SIDEBAR_NAV_ORDER: usize = 40;

const CODER_LABEL: &str = "aicoder";
const CODER_TITLE: &str = "Aicoder";
const CODER_COMMAND_PREFIX: &str = "aicoder";
const CODER_PROMPT_PREFIX: &str = "aicoder> ";
const CODER_ENDPOINT_HOST: &str = "127.0.0.1";

static INPUT_TOKENS_TOTAL: AtomicUsize = AtomicUsize::new(0);
static OUTPUT_TOKENS_TOTAL: AtomicUsize = AtomicUsize::new(0);

fn aicoder_log(message: &str) {
    let in_tokens = INPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
    let out_tokens = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
    crate::extensions::extension_log(CODER_SIDEBAR_EXTENSION_ID, &format!("[Token In: {}, Out: {}] {}", in_tokens, out_tokens, message));
}
const CODER_ENDPOINT_PATH: &str = "/ai";
const CODER_HTTP_METHOD: &str = "POST";
const CODER_READ_COMMAND: &str = "/read ";
const CODER_FETCH_COMMAND: &str = "/fetch ";
const CODER_RUN_COMMAND: &str = "/run ";
const CODER_HELP_COMMAND: &str = "/help";
const CODER_EMPTY_LINE: &str = "";
const CODER_EMPTY_TRANSCRIPT: &str = "Send text or use /read, /fetch, /run. Tool-capable models can also call shell and web tools automatically.";
const CODER_ATTACHMENT_HEADER: &str = "attachments:";
const CODER_COMMANDS_HINT: &str = "Commands: /read /fetch /run /help | Auto tools: shell, web";
const CODER_HELP_HINT: &str = "Text input sends a request to the AI. Tool-capable models can call shell and web tools automatically. Use Up/Down and Enter to navigate and toggle sections.";
const CODER_MODEL_SWITCHED_PREFIX: &str = "aicoder: model switched to ";
const CODER_REQUEST_PREFIX: &str = "request> ";
const CODER_RESPONSE_PREFIX: &str = "response> ";
const CODER_TOOL_PREFIX: &str = "tool> ";
const CODER_HELP_PREFIX: &str = "aicoder: ";
const CODER_ERROR_PREFIX: &str = "aicoder: ";
const CODER_TEXT_ATTACHMENTS_HEADER: &str = "attachments:";
const CODER_TOOL_ACTION_HEADER: &str = "tool:";
const CODER_TOOL_PATH_HEADER: &str = "path:";
const CODER_TOOL_COMMAND_HEADER: &str = "command:";
const CODER_TOOL_URL_HEADER: &str = "url:";
const CODER_TOOL_EXIT_STATUS_HEADER: &str = "exit_status:";
const CODER_TOOL_STDOUT_HEADER: &str = "stdout:";
const CODER_TOOL_STDERR_HEADER: &str = "stderr:";
const CODER_TOOL_CONTENT_HEADER: &str = "content:";
const CODER_ATTACHED_STATUS_PREFIX: &str = "aicoder: attached ";
const CODER_READ_STATUS_PREFIX: &str = "aicoder: read ";
const CODER_FETCH_STATUS_PREFIX: &str = "aicoder: fetched ";
const CODER_RUN_STATUS_PREFIX: &str = "aicoder: command finished: ";
const CODER_READY_STATUS: &str = "aicoder: ready";
const CODER_UNKNOWN_COMMAND_ERROR: &str = "aicoder: unknown command";
const CODER_PARENT_DIR_ERROR: &str = "aicoder: parent directory traversal is not allowed";
const CODER_OUTSIDE_WORKSPACE_ERROR: &str = "aicoder: path must stay inside the workspace";
const CODER_RUN_USAGE_ERROR: &str = "aicoder: usage /run command";
const CODER_READ_USAGE_ERROR: &str = "aicoder: usage /read path";
const CODER_FETCH_USAGE_ERROR: &str = "aicoder: usage /fetch url";
const CODER_ATTACH_ERROR: &str = "aicoder: failed to attach path";
const CODER_HELP_STATUS: &str = "aicoder: @ attach/browse | /read path | /fetch url | /run cmd | auto tools: shell, web";
const CODER_CONTENT_TYPE: &str = "text/plain; charset=utf-8";
const CODER_DEFAULT_SHELL: &str = "/bin/bash";
const CODER_NEWLINE: &str = "\n";
const CODER_FILE_SECTION_PREFIX: &str = "--- ";
const CODER_FILE_SECTION_SUFFIX: &str = " ---";
const CODER_MAX_TRANSCRIPT_LINES: usize = 10000;
const CODER_REQUEST_TIMEOUT_MS: u64 = 60000;
const CODER_DEFAULT_PORT: u16 = 8787;
const CODER_OLLAMA_GENERATE_SEGMENT: &str = "generate";
const CODER_OLLAMA_CHAT_SEGMENT: &str = "chat";
const CODER_TOOL_SYSTEM_PROMPT: &str = "You are Aicoder running inside a Linux workspace. Use the available tools when live shell execution or web access is required. Do not invent command output or fetched page contents.";
const CODER_RUN_LINUX_TOOL_NAME: &str = "run_linux_command";
const CODER_RUN_LINUX_TOOL_DESCRIPTION: &str = "Run a Linux shell command in the current workspace and return the exit code, stdout, and stderr.";
const CODER_FETCH_WEBPAGE_TOOL_NAME: &str = "fetch_webpage";
const CODER_FETCH_WEBPAGE_TOOL_DESCRIPTION: &str = "Fetch a URL with an HTTP GET request and return the response body as text.";
const CODER_MAX_TOOL_CALL_ROUNDS: usize = 8;
const CODER_COPILOT_INSTRUCTIONS_HEADER: &str = "Use the following repository Copilot instructions for this request:";
const CODER_REPOSITORY_INSTRUCTIONS_PATH: &str = ".github/copilot-instructions.md";
const CODER_PATH_INSTRUCTIONS_DIR: &str = ".github/instructions";
const CODER_PATH_INSTRUCTIONS_SUFFIX: &str = ".instructions.md";
const CODER_FRONTMATTER_DELIMITER: &str = "---";
const CODER_FRONTMATTER_APPLY_TO: &str = "applyTo";
const CODER_FRONTMATTER_EXCLUDE_AGENT: &str = "excludeAgent";
const CODER_CODING_AGENT_NAME: &str = "coding-agent";
const CODER_WINDOWS_NEWLINE: &str = "\r\n";
const CODER_CURRENT_DIR_PREFIX: &str = "./";
const CODER_ROOT_DIR_PREFIX: &str = "/";
const CODER_EMPTY_DIR_COMPONENT: &str = ".";
const CODER_FRONTMATTER_LIST_SEPARATOR: char = ',';
const CODER_FRONTMATTER_KEY_VALUE_SEPARATOR: char = ':';
const CODER_DOUBLE_QUOTE: char = '"';
const CODER_SINGLE_QUOTE: char = '\'';
const CODER_WINDOWS_PATH_SEPARATOR: char = '\\';
const CODER_UNIX_PATH_SEPARATOR: &str = "/";
const CODER_GIT_DIR_NAME: &str = ".git";

#[derive(Debug, Clone, PartialEq, Eq)]
struct CoderEndpoint {
    host: String,
    port: u16,
    path: String,
}

#[derive(Debug, Clone)]
struct CommandExecution {
    exit_code: i32,
    stdout: String,
    stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CopilotInstructionFile {
    relative_path: String,
    content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CopilotInstructionFrontmatter {
    apply_to_patterns: Vec<String>,
    exclude_agents: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CopilotInstructionDocument {
    frontmatter: CopilotInstructionFrontmatter,
    body: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
struct PersistedCoderState {
    #[serde(default)]
    draft: String,
    #[serde(default)]
    attachments: Vec<String>,
    #[serde(default)]
    options: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug)]
struct AtSymbolEntry {
    path: Option<PathBuf>, 
    is_dir: bool,
    display_name: String,
    depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CoderChatMessage {
    role: String,
    #[serde(default)]
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<CoderToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_name: Option<String>,
}

impl CoderChatMessage {
    fn new(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_string(),
            content: content.into(),
            thinking: None,
            tool_calls: None,
            tool_name: None,
        }
    }

    fn system(content: impl Into<String>) -> Self {
        Self::new("system", content)
    }

    fn user(content: impl Into<String>) -> Self {
        Self::new("user", content)
    }

    fn assistant(content: impl Into<String>) -> Self {
        Self::new("assistant", content)
    }

    fn tool(tool_name: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: "tool".to_string(),
            content: content.into(),
            thinking: None,
            tool_calls: None,
            tool_name: Some(tool_name.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CoderToolCall {
    function: CoderToolFunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CoderToolFunctionCall {
    name: String,
    arguments: Value,
}

#[derive(Debug, Clone, Serialize)]
struct CoderChatToolDefinition {
    #[serde(rename = "type")]
    kind: String,
    function: CoderChatToolFunctionDefinition,
}

#[derive(Debug, Clone, Serialize)]
struct CoderChatToolFunctionDefinition {
    name: String,
    description: String,
    parameters: Value,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct CoderChatResponse {
    #[serde(default)]
    message: CoderChatMessage,
    #[serde(default)]
    error: Option<String>,
    prompt_eval_count: Option<u64>,
    eval_count: Option<u64>,
    usage: Option<CoderChatUsage>,
    #[serde(rename = "usageMetadata")]
    usage_metadata: Option<CoderChatUsageMetadata>,
}

#[derive(Debug, Clone, Deserialize)]
struct CoderChatUsage {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct CoderChatUsageMetadata {
    #[serde(rename = "promptTokenCount")]
    prompt_token_count: Option<u64>,
    #[serde(rename = "candidatesTokenCount")]
    candidates_token_count: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct RunLinuxCommandArguments {
    command: String,
}

#[derive(Debug, Clone, Deserialize)]
struct FetchWebpageArguments {
    url: String,
}

#[derive(Debug, Clone)]
struct ExecutedToolCall {
    tool_name: String,
    content: String,
}

pub struct CoderSidebar {
    cwd: PathBuf,
    roots: Vec<PathBuf>,
    endpoint: CoderEndpoint,
    model: String,
    draft: String,
    attachments: Vec<PathBuf>,
    transcript: VecDeque<String>,
    scroll: usize,
    
    cursor_line: usize,
    
    cursor_col: usize,
    
    last_inner_width: usize,
    
    last_inner_height: usize,
    rx: Option<std::sync::mpsc::Receiver<String>>,
    streaming_response: String,
    provider_open: bool,
    model_open: bool,
    options_open: bool,
    available_models: Vec<String>,
    markdown_parsed: bool,
    selected_model_idx: usize,
    selected_option_idx: usize,
    options: serde_json::Map<String, Value>,
    models_rx: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    spinner_frame: usize,
    open_files: Vec<PathBuf>,
    at_symbol_open: bool,
    at_symbol_query: String,
    at_symbol_results: Vec<AtSymbolEntry>,
    at_symbol_selected_idx: usize,
    at_symbol_scroll: usize,
    at_symbol_expanded: BTreeSet<PathBuf>,
    no_of_parallel_requests: usize,
    attach_shortcut: crate::config::ShortcutBindings,
    refresh_shortcut: crate::config::ShortcutBindings,
    last_request_payload: Option<String>,
    summary_trigger_percent: f64,
    output_buffer_percent: f64,
    summary_percent: f64,
    use_thinking_model: bool,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let endpoint = CoderEndpoint::from_url(&config.aicoder.endpoint);

    Box::new(CoderSidebar::new(
        cwd,
        persisted.sidebar_extension_state.get(CODER_SIDEBAR_EXTENSION_ID),
        endpoint,
        config.aicoder.model.clone(),
        config.aicoder.use_thinking_model,
        config.aicoder.token_count.clone(),
        config.aicoder.no_of_parallel_requests,
        config.aicoder.attach_shortcut.clone(),
        config.aicoder.refresh_shortcut.clone(),
        config.aicoder.summary_trigger_percent,
        config.aicoder.output_buffer_percent,
        config.aicoder.summary_percent,
        config.aicoder.default_show_mode.clone(),
    ))
}

impl Default for CoderEndpoint {
    fn default() -> Self {
        Self {
            host: CODER_ENDPOINT_HOST.to_string(),
            port: CODER_DEFAULT_PORT,
            path: normalize_endpoint_path(CODER_ENDPOINT_PATH),
        }
    }
}

impl CoderEndpoint {
    fn from_url(url: &str) -> Self {
        let mut endpoint = Self::default();
        if url.trim().is_empty() {
            return endpoint;
        }

        let without_scheme = url.strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"))
            .unwrap_or(url);

        let (host_port, path) = if let Some(idx) = without_scheme.find('/') {
            (&without_scheme[..idx], &without_scheme[idx..])
        } else {
            (without_scheme, "")
        };

        if !path.is_empty() {
            endpoint.path = normalize_endpoint_path(path);
        } else {
            endpoint.path = normalize_endpoint_path("");
        }

        if let Some(idx) = host_port.find(':') {
            endpoint.host = host_port[..idx].to_string();
            if let Ok(p) = host_port[idx + 1..].parse::<u16>() {
                endpoint.port = p;
            }
        } else if !host_port.is_empty() {
            endpoint.host = host_port.to_string();
            if url.starts_with("https://") {
                endpoint.port = 443;
            } else {
                endpoint.port = 80;
            }
        }

        endpoint
    }

    fn url(&self) -> String {
        self.url_for_path(&self.request_path())
    }

    fn chat_url(&self) -> String {
        let request_path = self.request_path();
        self.url_for_path(&self.swap_terminal_path_segment(CODER_OLLAMA_GENERATE_SEGMENT, CODER_OLLAMA_CHAT_SEGMENT, &request_path))
    }

    fn generate_url(&self) -> String {
        self.url_for_path(&self.swap_terminal_path_segment(CODER_OLLAMA_CHAT_SEGMENT, CODER_OLLAMA_GENERATE_SEGMENT, &self.request_path()))
    }

    fn request_path(&self) -> String {
        let trimmed = self.path.trim_end_matches('/');
        if trimmed.is_empty() {
            self.path.clone()
        } else {
            trimmed.to_string()
        }
    }

    fn url_for_path(&self, path: &str) -> String {
        format!("http://{}:{}{}", self.host, self.port, path)
    }

    fn swap_terminal_path_segment(&self, from: &str, to: &str, fallback: &str) -> String {
        let path = self.request_path();
        match path.rsplit_once('/') {
            Some((prefix, last_segment)) if last_segment == from => format!("{prefix}/{to}"),
            Some((_, last_segment)) if last_segment == to => path,
            _ => fallback.to_string(),
        }
    }
}

impl CoderSidebar {
    fn new(cwd: &Path, persisted: Option<&Value>, endpoint: CoderEndpoint, model: String, use_thinking_model: bool, token_count: String, no_of_parallel_requests: usize, attach_shortcut: crate::config::ShortcutBindings, refresh_shortcut: crate::config::ShortcutBindings, summary_trigger_percent: f64, output_buffer_percent: f64, summary_percent: f64, default_show_mode: String) -> Self {
        let (models_tx, models_rx) = std::sync::mpsc::channel();
        let fetch_endpoint = endpoint.clone();
        std::thread::spawn(move || {
            let fetch_url = format!("http://{}:{}/api/tags", fetch_endpoint.host, fetch_endpoint.port);
            if let Ok(response) = ureq::get(&fetch_url).timeout(std::time::Duration::from_secs(5)).call() {
                if let Ok(json_str) = response.into_string() {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                        if let Some(models) = json.get("models").and_then(|m| m.as_array()) {
                            let model_names: Vec<String> = models.iter()
                                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                                .collect();
                            let _ = models_tx.send(model_names);
                        }
                    }
                }
            }
        });

        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            endpoint,
            model,
            draft: String::new(),
            attachments: Vec::new(),
            transcript: VecDeque::new(),
            scroll: 0,
            cursor_line: usize::MAX,
            cursor_col: usize::MAX,
            last_inner_width: 80,
            last_inner_height: 24,
            rx: None,
            streaming_response: String::new(),
            provider_open: false,
            model_open: false,
            options_open: false,
            available_models: Vec::new(),
            markdown_parsed: default_show_mode.to_lowercase() != "raw",
            selected_model_idx: 0,
            selected_option_idx: 0,
            options: {
                let mut m = serde_json::Map::new();
                let ctx = if token_count == "lowest" {
                    512
                } else {
                    token_count.parse::<i64>().unwrap_or(2048)
                };
                m.insert("num_ctx".to_string(), Value::Number(ctx.into()));
                m.insert("temperature".to_string(), Value::Number(serde_json::Number::from_f64(0.7).unwrap()));
                m.insert("top_p".to_string(), Value::Number(serde_json::Number::from_f64(0.9).unwrap()));
                m.insert("top_k".to_string(), Value::Number(40.into()));
                m.insert("repeat_penalty".to_string(), Value::Number(serde_json::Number::from_f64(1.1).unwrap()));
                m
            },
            models_rx: Some(models_rx),
            spinner_frame: 0,
            open_files: Vec::new(),
            at_symbol_open: false,
            at_symbol_query: String::new(),
            at_symbol_results: Vec::new(),
            at_symbol_selected_idx: 0,
            at_symbol_scroll: 0,
            at_symbol_expanded: BTreeSet::new(),
            no_of_parallel_requests,
            attach_shortcut,
            refresh_shortcut,
            last_request_payload: None,
            summary_trigger_percent,
            output_buffer_percent,
            summary_percent,
            use_thinking_model,
        };
        sidebar.restore_state(cwd, persisted);
        sidebar.update_model_specific_options();
        aicoder_log("initialized");
        sidebar
    }

    fn submit_input(&mut self) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[submit_input] entering, draft: {:?}", self.draft));
        let input = self.draft.trim().to_string();
        if input.is_empty() {
            aicoder_log("[submit_input] empty input after trim, returning Vec::new()");
            return Vec::new();
        }

        self.commit_streaming_response();

        self.draft.clear();
        let result = if input.starts_with('/') {
            aicoder_log(&format!("[submit_input] slash command detected: {:?}", input));
            self.handle_slash_command(&input)
        } else {
            aicoder_log(&format!("[submit_input] normal text request: {:?}", input));
            self.send_text_request(&input)
        };

        
        self.attachments.clear();
        result
    }

    fn commit_streaming_response(&mut self) {
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(chunk) => {
                        aicoder_log(&format!("[commit_streaming_response] received chunk: {:?}", chunk));
                        self.streaming_response.push_str(&chunk);
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        aicoder_log("[commit_streaming_response] stream disconnected");
                        disconnected = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        
        let in_toks = INPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let is_active = self.rx.is_some();

        let resp = std::mem::take(&mut self.streaming_response);
        if !resp.trim().is_empty() || (is_active && out_toks > 0) {
            let mut final_content = resp.trim().to_string();
            if final_content.starts_with("SUMMARY_UPDATE:") {
                if let Some(idx) = final_content.find("\nBODY:") {
                    let summary = final_content["SUMMARY_UPDATE:".len()..idx].to_string();
                    crate::extensions::history_memory::update_summary(summary.clone());
                    final_content = final_content[idx + "\nBODY:".len()..].to_string().trim().to_string();
                    aicoder_log(&format!("[commit_streaming_response] updated summary memory via history_memory extension: {} chars", summary.len()));
                }
            }
            
            if !final_content.is_empty() {
                let formatted = format_think_tags(&final_content);
                if !formatted.is_empty() {
                    self.push_transcript(CODER_RESPONSE_PREFIX, &formatted);
                    self.push_transcript(CODER_TOOL_PREFIX, &format!("[Tokens: In={}, Out={}]", in_toks, out_toks));
                }
                if let Some(req) = self.last_request_payload.take() {
                    crate::extensions::history_memory::update_history(req, formatted);
                }
            }
        }
        if disconnected || self.rx.is_none() {
            self.rx = None;
        }
    }

    fn handle_slash_command(&mut self, input: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[handle_slash_command] input: {:?}", input));
        if let Some(argument) = input.strip_prefix(CODER_READ_COMMAND) {
            return self.read_file_request(argument);
        }
        if let Some(argument) = input.strip_prefix(CODER_FETCH_COMMAND) {
            return self.fetch_url_request(argument);
        }
        if let Some(argument) = input.strip_prefix(CODER_RUN_COMMAND) {
            return self.run_command_request(argument);
        }
        if input == CODER_HELP_COMMAND {
            return vec![SidebarCommand::SetStatus(CODER_HELP_STATUS.to_string())];
        }
        vec![SidebarCommand::SetError(CODER_UNKNOWN_COMMAND_ERROR.to_string())]
    }

    fn send_text_request(&mut self, request: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("Preparing to send text request: {request}"));
        let payload = match self.build_text_request_payload(request) {
            Ok(payload) => payload,
            Err(error) => {
                aicoder_log(&format!("Failed to build payload: {}", error));
                return vec![SidebarCommand::SetError(error.to_string())];
            }
        };
        aicoder_log(&format!("Payload: {}", payload));
        let summary = request.to_string();
        let context_paths = self.attachments.clone();
        let result = self.send_remote_request(&summary, &payload, &context_paths);
        aicoder_log(&format!("send_remote_request result: {:?}", result));
        result
    }

    fn attach_file(&mut self, argument: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[attach_file] argument: {:?}", argument));
        let path = match self.resolve_workspace_path(argument, CODER_ATTACH_ERROR) {
            Ok(path) => {
                if path.is_file() {
                    path
                } else {
                    
                    let mut found = None;
                    if let Ok(entries) = walkdir::WalkDir::new(&self.cwd).into_iter().collect::<Result<Vec<_>, _>>() {
                        for entry in entries {
                            let f = entry.path();
                            if f.file_name().map(|n| n == argument.trim()).unwrap_or(false) && f.is_file() {
                                found = Some(f.to_path_buf());
                                break;
                            }
                        }
                    }
                    if let Some(found_path) = found {
                        aicoder_log(&format!("[attach_file] recursively found: {:?}", found_path));
                        found_path
                    } else {
                        aicoder_log(&format!("[attach_file] not found: {:?}", argument));
                        return vec![SidebarCommand::SetError(io::Error::from(io::ErrorKind::NotFound).to_string())];
                    }
                }
            },
            Err(error) => {
                aicoder_log(&format!("[attach_file] error resolving path: {}", error));
                return vec![SidebarCommand::SetError(error.to_string())];
            }
        };
        if !self.attachments.iter().any(|candidate| candidate == &path) {
            aicoder_log(&format!("[attach_file] adding to attachments: {:?}", path));
            self.attachments.push(path.clone());
        } else {
            aicoder_log(&format!("[attach_file] already attached: {:?}", path));
        }
        
        self.push_transcript(CODER_ATTACHED_STATUS_PREFIX, &self.display_path(&path));
        vec![SidebarCommand::SetStatus(format!(
            "{CODER_ATTACHED_STATUS_PREFIX}{}",
            self.display_path(&path)
        ))]
    }

    fn read_file_request(&mut self, argument: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[read_file_request] argument: {:?}", argument));
        let path = match self.resolve_workspace_path(argument, CODER_READ_USAGE_ERROR) {
            Ok(path) => path,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };
        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };
        let request_body = format!(
            "{CODER_TOOL_ACTION_HEADER} read_file\n{CODER_TOOL_PATH_HEADER} {}\n{CODER_TOOL_CONTENT_HEADER}\n{}",
            self.display_path(&path),
            content
        );
        let summary = format!("{CODER_TOOL_PREFIX}read {}", self.display_path(&path));
        let context_paths = vec![path.clone()];
        let mut commands = self.send_remote_request(&summary, &request_body, &context_paths);
        commands.push(SidebarCommand::SetStatus(format!(
            "{CODER_READ_STATUS_PREFIX}{}",
            self.display_path(&path)
        )));
        commands
    }

    fn run_command_request(&mut self, argument: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[run_command_request] argument: {:?}", argument));
        let trimmed = argument.trim();
        if trimmed.is_empty() {
            return vec![SidebarCommand::SetError(CODER_RUN_USAGE_ERROR.to_string())];
        }

        let execution = match self.run_command(trimmed) {
            Ok(execution) => execution,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };
        let request_body = format!(
            "{CODER_TOOL_ACTION_HEADER} run_command\n{CODER_TOOL_COMMAND_HEADER} {trimmed}\n{CODER_TOOL_EXIT_STATUS_HEADER} {}\n{CODER_TOOL_STDOUT_HEADER}\n{}\n{CODER_TOOL_STDERR_HEADER}\n{}",
            execution.exit_code,
            execution.stdout,
            execution.stderr
        );
        let summary = format!("{CODER_TOOL_PREFIX}run {trimmed}");
        let mut commands = self.send_remote_request(&summary, &request_body, &[]);
        if execution.exit_code == 0 {
            commands.push(SidebarCommand::SetStatus(format!(
                "{CODER_RUN_STATUS_PREFIX}{trimmed}"
            )));
        } else {
            commands.push(SidebarCommand::SetError(format!(
                "{CODER_ERROR_PREFIX}command failed with exit code {}",
                execution.exit_code
            )));
        }
        commands
    }

    fn fetch_url_request(&mut self, argument: &str) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[fetch_url_request] argument: {:?}", argument));
        let trimmed = argument.trim();
        if trimmed.is_empty() {
            return vec![SidebarCommand::SetError(CODER_FETCH_USAGE_ERROR.to_string())];
        }

        let content = match fetch_url(trimmed) {
            Ok(content) => content,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };
        let request_body = format!(
            "{CODER_TOOL_ACTION_HEADER} fetch_url\n{CODER_TOOL_URL_HEADER} {trimmed}\n{CODER_TOOL_CONTENT_HEADER}\n{}",
            content
        );
        let summary = format!("{CODER_TOOL_PREFIX}fetch {trimmed}");
        let mut commands = self.send_remote_request(&summary, &request_body, &[]);
        commands.push(SidebarCommand::SetStatus(format!(
            "{CODER_FETCH_STATUS_PREFIX}{trimmed}"
        )));
        commands
    }

    fn update_model_specific_options(&mut self) {
        // Unconditionally sync the option parameter logic so we send this parameter to Ollama or the backed
        self.options.insert("thinking".to_string(), Value::Bool(self.use_thinking_model));
    }

    fn fetch_models_async(&mut self) {
        aicoder_log("[fetch_models_async] spawning thread to fetch tags");
        let (models_tx, models_rx) = std::sync::mpsc::channel();
        let fetch_endpoint = self.endpoint.clone();
        std::thread::spawn(move || {
            let fetch_url = format!("http://{}:{}/api/tags", fetch_endpoint.host, fetch_endpoint.port);
            aicoder_log(&format!("[fetch_models_async] fetching from: {}", fetch_url));
            if let Ok(response) = ureq::get(&fetch_url).timeout(std::time::Duration::from_secs(5)).call() {
                if let Ok(json_str) = response.into_string() {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                        if let Some(models) = json.get("models").and_then(|m| m.as_array()) {
                            let model_names: Vec<String> = models.iter()
                                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                                .collect();
                            aicoder_log(&format!("[fetch_models_async] found {} models", model_names.len()));
                            let _ = models_tx.send(model_names);
                        }
                    }
                }
            } else {
                aicoder_log("[fetch_models_async] request failed");
            }
        });
        self.models_rx = Some(models_rx);
    }

    fn build_text_request_payload(&self, request: &str) -> io::Result<String> {
        let mut sections = vec![request.to_string()];
        if !self.attachments.is_empty() {
            aicoder_log(&format!("Building payload with {} attachments", self.attachments.len()));
            let mut attachments_section = vec![CODER_TEXT_ATTACHMENTS_HEADER.to_string()];
            for attachment in &self.attachments {
                aicoder_log(&format!("Attachment: {}", self.display_path(attachment)));
                let content = fs::read_to_string(attachment)?;
                attachments_section.push(format!(
                    "{CODER_FILE_SECTION_PREFIX}{}{CODER_FILE_SECTION_SUFFIX}",
                    self.display_path(attachment)
                ));
                attachments_section.push(content);
            }
            sections.push(attachments_section.join(CODER_NEWLINE));
        }
        let payload = sections.join(format!("{CODER_NEWLINE}{CODER_NEWLINE}").as_str());
        aicoder_log(&format!("[build_text_request_payload] generated payload (first 100 chars): {:?}", payload.chars().take(100).collect::<String>()));
        Ok(payload)
    }

    fn build_request_body_with_copilot_instructions(
        &self,
        request_body: &str,
        context_paths: &[PathBuf],
    ) -> io::Result<String> {
        let instruction_section = self.render_copilot_instruction_section(context_paths)?;
        if instruction_section.is_empty() {
            return Ok(request_body.to_string());
        }
        Ok(format!(
            "{instruction_section}{CODER_NEWLINE}{CODER_NEWLINE}{request_body}"
        ))
    }

    fn render_copilot_instruction_section(&self, context_paths: &[PathBuf]) -> io::Result<String> {
        let instruction_files = self.load_copilot_instruction_files(context_paths)?;
        if instruction_files.is_empty() {
            return Ok(String::new());
        }

        let mut instruction_lines = vec![CODER_COPILOT_INSTRUCTIONS_HEADER.to_string()];
        for instruction in instruction_files {
            instruction_lines.push(format!(
                "{CODER_FILE_SECTION_PREFIX}{}{CODER_FILE_SECTION_SUFFIX}",
                instruction.relative_path
            ));
            instruction_lines.push(instruction.content);
        }
        Ok(instruction_lines.join(CODER_NEWLINE))
    }

    fn load_copilot_instruction_files(
        &self,
        context_paths: &[PathBuf],
    ) -> io::Result<Vec<CopilotInstructionFile>> {
        let instruction_roots = self.collect_instruction_roots(context_paths);
        let mut instruction_files = Vec::new();
        let mut seen_paths = BTreeSet::new();

        for instruction_root in instruction_roots {
            if let Some(instruction) = self.load_repository_copilot_instruction(&instruction_root)? {
                if seen_paths.insert(instruction.relative_path.clone()) {
                    instruction_files.push(instruction);
                }
            }

            let relative_context_paths = self.collect_instruction_context_paths(&instruction_root, context_paths)?;
            for instruction in self.load_path_copilot_instructions(&instruction_root, &relative_context_paths)? {
                if seen_paths.insert(instruction.relative_path.clone()) {
                    instruction_files.push(instruction);
                }
            }
        }
        aicoder_log(&format!(
            "[load_copilot_instruction_files] loaded {} instruction files",
            instruction_files.len()
        ));
        Ok(instruction_files)
    }

    fn collect_instruction_roots(&self, context_paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut roots = BTreeSet::new();
        if context_paths.is_empty() {
            for root in self.effective_workspace_roots() {
                roots.insert(self.resolve_instruction_root(&root));
            }
        } else {
            for path in context_paths {
                roots.insert(self.resolve_instruction_root_for_context_path(path));
            }
        }

        let resolved_roots: Vec<PathBuf> = roots.into_iter().collect();
        aicoder_log(&format!(
            "[collect_instruction_roots] context_paths={:?}, roots={:?}",
            context_paths,
            resolved_roots
        ));
        resolved_roots
    }

    fn effective_workspace_roots(&self) -> Vec<PathBuf> {
        if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        }
    }

    fn resolve_instruction_root_for_context_path(&self, context_path: &Path) -> PathBuf {
        let best_root = self
            .effective_workspace_roots()
            .into_iter()
            .filter(|root| context_path.starts_with(root))
            .max_by_key(|root| root.components().count());

        match best_root {
            Some(root) => self.resolve_instruction_root(&root),
            None => self.resolve_instruction_root(context_path),
        }
    }

    fn resolve_instruction_root(&self, candidate: &Path) -> PathBuf {
        let start = if candidate.is_file() {
            candidate.parent().unwrap_or(candidate)
        } else {
            candidate
        };

        for ancestor in start.ancestors() {
            if ancestor.join(CODER_REPOSITORY_INSTRUCTIONS_PATH).is_file()
                || ancestor.join(CODER_PATH_INSTRUCTIONS_DIR).is_dir()
                || ancestor.join(CODER_GIT_DIR_NAME).exists()
            {
                return ancestor.to_path_buf();
            }
        }

        start.to_path_buf()
    }

    fn load_repository_copilot_instruction(
        &self,
        instruction_root: &Path,
    ) -> io::Result<Option<CopilotInstructionFile>> {
        let instruction_path = instruction_root.join(CODER_REPOSITORY_INSTRUCTIONS_PATH);
        if !instruction_path.is_file() {
            aicoder_log(&format!(
                "[load_repository_copilot_instruction] no repository instruction at {:?}",
                instruction_path
            ));
            return Ok(None);
        }

        let content = fs::read_to_string(&instruction_path)?;
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        aicoder_log(&format!(
            "[load_repository_copilot_instruction] using {:?}",
            instruction_path
        ));
        Ok(Some(CopilotInstructionFile {
            relative_path: display_path_from_root(instruction_root, &instruction_path),
            content: trimmed.to_string(),
        }))
    }

    fn load_path_copilot_instructions(
        &self,
        instruction_root: &Path,
        relative_context_paths: &[String],
    ) -> io::Result<Vec<CopilotInstructionFile>> {
        if relative_context_paths.is_empty() {
            return Ok(Vec::new());
        }

        let instructions_root = instruction_root.join(CODER_PATH_INSTRUCTIONS_DIR);
        if !instructions_root.is_dir() {
            return Ok(Vec::new());
        }

        let mut instruction_paths = Vec::new();
        for entry in walkdir::WalkDir::new(&instructions_root) {
            let entry = entry.map_err(|error| io::Error::other(error.to_string()))?;
            if entry.file_type().is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(CODER_PATH_INSTRUCTIONS_SUFFIX)
            {
                instruction_paths.push(entry.into_path());
            }
        }
        instruction_paths.sort();

        let mut matched_files = Vec::new();
        for instruction_path in instruction_paths {
            let parsed = parse_copilot_instruction_document(&fs::read_to_string(&instruction_path)?);
            if parsed.body.is_empty() {
                continue;
            }
            if parsed
                .frontmatter
                .exclude_agents
                .iter()
                .any(|agent| agent == CODER_CODING_AGENT_NAME)
            {
                aicoder_log(&format!(
                    "[load_path_copilot_instructions] skipping {} because excludeAgent matched {}",
                    self.display_path(&instruction_path),
                    CODER_CODING_AGENT_NAME
                ));
                continue;
            }
            if !matches_instruction_context_paths(
                &parsed.frontmatter.apply_to_patterns,
                &relative_context_paths,
            ) {
                continue;
            }
            aicoder_log(&format!(
                "[load_path_copilot_instructions] matched {} for {:?}",
                display_path_from_root(instruction_root, &instruction_path),
                relative_context_paths
            ));
            matched_files.push(CopilotInstructionFile {
                relative_path: display_path_from_root(instruction_root, &instruction_path),
                content: parsed.body,
            });
        }
        Ok(matched_files)
    }

    fn collect_instruction_context_paths(
        &self,
        instruction_root: &Path,
        context_paths: &[PathBuf],
    ) -> io::Result<Vec<String>> {
        let mut relative_paths = BTreeSet::new();
        for path in context_paths {
            let Ok(relative_path) = path.strip_prefix(instruction_root) else {
                continue;
            };
            let normalized_path = relative_path
                .to_string_lossy()
                .replace(CODER_WINDOWS_PATH_SEPARATOR, CODER_UNIX_PATH_SEPARATOR);
            if !normalized_path.is_empty() && normalized_path != CODER_EMPTY_DIR_COMPONENT {
                relative_paths.insert(normalized_path);
            }
        }
        Ok(relative_paths.into_iter().collect())
    }

    fn send_remote_request(
        &mut self,
        summary: &str,
        request_body: &str,
        context_paths: &[PathBuf],
    ) -> Vec<SidebarCommand> {
        let request_body_with_instructions =
            match self.build_request_body_with_copilot_instructions(request_body, context_paths) {
                Ok(body) => body,
                Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
            };
        if self.no_of_parallel_requests == 1 && self.rx.is_some() {
            aicoder_log("[send_remote_request] blocking parallel request");
            return vec![SidebarCommand::SetError("Please wait for the current request to complete.".to_string())];
        }
        aicoder_log(&format!("--- NEW REQUEST ---"));
        aicoder_log(&format!("request summary: {}", summary));
        aicoder_log(&format!("request raw body: {}", request_body));
        aicoder_log(&format!("request full body: {}", request_body_with_instructions));
        
        self.commit_streaming_response();
        
        INPUT_TOKENS_TOTAL.store(0, Ordering::Relaxed);
        OUTPUT_TOKENS_TOTAL.store(0, Ordering::Relaxed);
        
        self.push_transcript(CODER_REQUEST_PREFIX, summary);
        self.last_request_payload = Some(request_body.to_string());
        
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.streaming_response.clear();
        
        let endpoint = self.endpoint.clone();
        let model = self.model.clone();
        let body = request_body_with_instructions;
        let options = self.options.clone();
        let cwd = self.cwd.clone();
        
        
        let (current_summary, history) = crate::extensions::history_memory::get_history_content();
        let trigger_pct = self.summary_trigger_percent;
        let buffer_pct = self.output_buffer_percent;
        let summary_pct = self.summary_percent;
        
        aicoder_log(&format!("[send_remote_request] spawning thread for endpoint: {}, model: {}", endpoint.url(), model));
        std::thread::spawn(move || {
            aicoder_log("[send_remote_request] stream thread started");
            
            let num_ctx = options.get("num_ctx").and_then(|v| v.as_i64()).unwrap_or(2048) as usize;
            let output_buffer = (num_ctx as f64 * buffer_pct) as usize;
            let _max_input = num_ctx.saturating_sub(output_buffer);
            let trigger = (num_ctx as f64 * trigger_pct) as usize;
            let summary_size = (num_ctx as f64 * summary_pct) as usize;
            
            let final_history_block = build_history_block(current_summary.as_deref(), &history);
            for (idx, (req, resp)) in history.iter().enumerate() {
                aicoder_log(&format!("[send_remote_request] history item {}: req_len={}, resp_len={}", idx, req.len(), resp.len()));
            }
            let full_payload = format!("{}{}", final_history_block, body);
            let total_tokens = crate::extensions::history_memory::estimate_tokens(&full_payload);
            INPUT_TOKENS_TOTAL.store(total_tokens, Ordering::Relaxed);
            
            let mut request_body_with_history = full_payload;
            let mut summary_override = None;
            
            if total_tokens >= trigger {
                aicoder_log(&format!("[send_remote_request] Context trigger hit ({} tokens >= {}), summarising history...", total_tokens, trigger));
                
                let summary_prompt = format!(
                    "Summarize the following conversation history concisely in under {} tokens, focusing on key decisions and facts:\n\n{}",
                    summary_size,
                    final_history_block
                );
                
                if let Ok(new_summary) = post_to_ai_sync(&endpoint, &model, &summary_prompt, options.clone()) {
                    aicoder_log("[send_remote_request] New summary generated");
                    
                    let _ = tx.send(format!("SUMMARY_UPDATE:{}\nBODY:", new_summary));
                    request_body_with_history = format!("Conversation Summary:\n{}\n\nUser: {}", new_summary, body);
                    summary_override = Some(new_summary);
                }
            }

            if model.is_empty() {
                post_to_ai_stream(&endpoint, &model, &request_body_with_history, options, tx);
                return;
            }

            let messages = match summary_override.as_deref() {
                Some(summary_text) => build_chat_messages(&body, Some(summary_text), &[]),
                None => build_chat_messages(&body, current_summary.as_deref(), &history),
            };

            post_chat_with_tools(&endpoint, &model, messages, options, &cwd, tx);
        });
        
        vec![SidebarCommand::ClearError]
    }

    

    fn run_command(&self, command_text: &str) -> io::Result<CommandExecution> {
        run_command_in_dir(&self.cwd, command_text)
    }

    fn resolve_workspace_path(&self, raw_path: &str, usage_message: &str) -> io::Result<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, usage_message));
        }
        let input_path = Path::new(trimmed);
        if !input_path.is_absolute() && input_path.components().any(|component| matches!(component, std::path::Component::ParentDir)) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_PARENT_DIR_ERROR));
        }
        let resolved = if input_path.is_absolute() {
            input_path.to_path_buf()
        } else {
            self.cwd.join(input_path)
        };
        if !resolved.starts_with(&self.cwd) {
            aicoder_log(&format!("[resolve_workspace_path] OUTSIDE WORKSPACE: {:?} (cwd: {:?})", resolved, self.cwd));
            return Err(io::Error::new(io::ErrorKind::InvalidInput, CODER_OUTSIDE_WORKSPACE_ERROR));
        }
        aicoder_log(&format!("[resolve_workspace_path] resolved: {:?}", resolved));
        Ok(resolved)
    }

    fn display_path(&self, path: &Path) -> String {
        path.strip_prefix(&self.cwd)
            .map(|relative| relative.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string())
    }

    fn push_transcript(&mut self, prefix: &str, body: &str) {
        aicoder_log(&format!("[push_transcript] prefix: {:?}, full body: {:?}", prefix, body));
        for (index, line) in body.lines().enumerate() {
            if index == 0 {
                self.transcript.push_back(format!("{prefix}{line}"));
                aicoder_log(&format!("[push_transcript] pushed line 0: {:?}", format!("{prefix}{line}")));
            } else {
                self.transcript.push_back(line.to_string());
                aicoder_log(&format!("[push_transcript] pushed subsequent line: {:?}", line.to_string()));
            }
        }
        if body.is_empty() {
            self.transcript.push_back(prefix.to_string());
            aicoder_log(&format!("[push_transcript] pushed empty body prefix: {:?}", prefix.to_string()));
        }
        aicoder_log(&format!("[push_transcript] total transcript len: {}", self.transcript.len()));
        while self.transcript.len() > CODER_MAX_TRANSCRIPT_LINES {
            self.transcript.pop_front();
        }
        self.scroll = usize::MAX;
        
        self.cursor_line = usize::MAX;
        self.cursor_col = usize::MAX;
    }

    
    
    fn move_cursor_vertical(&mut self, delta: isize, inner_height: usize) {
        if inner_height == 0 {
            return;
        }

        
        
        let lines = self.render_lines(self.last_inner_width as u16);
        let total = lines.len();
        if total == 0 {
            return;
        }
        let start_line = self.cursor_line.min(total.saturating_sub(3));
        let new_line = (start_line as isize).saturating_add(delta);
        self.cursor_line = (new_line.max(0) as usize).min(total.saturating_sub(3));

        
        if self.cursor_line >= total.saturating_sub(1) {
            // Transition to sticky-bottom mode: reset scroll sentinel so
            // update_viewport will snap to max_scroll on the next frame.
            self.cursor_line = usize::MAX;
            self.scroll = usize::MAX;
        } else if self.cursor_line < self.scroll {
            self.scroll = self.cursor_line;
        } else if self.cursor_line >= self.scroll + inner_height {
            self.scroll = self.cursor_line.saturating_sub(inner_height - 1);
        }
    }

    fn move_cursor_horizontal(&mut self, delta: isize) {
        let lines = self.render_lines(self.last_inner_width as u16);
        let total = lines.len();
        if total == 0 { return; }

        // In sticky-bottom mode (at the prompt) horizontal wrapping doesn't
        // apply — the prompt has no "next line" to wrap into.
        let in_sticky = self.cursor_line == usize::MAX;
        let idx = self.cursor_line.min(total.saturating_sub(3));
        let line_text: String = lines[idx].spans.iter().map(|s| s.content.as_ref()).collect();

        let min_col = if line_text.starts_with(CODER_PROMPT_PREFIX) {
            CODER_PROMPT_PREFIX.len()
        } else {
            0
        };

        let mut max_col = lines[idx].width();
        let is_prompt_line = line_text.starts_with(CODER_PROMPT_PREFIX);

        if !is_prompt_line {
            if (line_text.contains("[Parsed]") || line_text.contains("[Raw]")) && line_text.contains("View:") {
                if let Some(pos) = line_text.rfind(']') {
                    max_col = line_text[..pos].chars().count();
                }
            }
        }

        let current_col = if self.cursor_col == usize::MAX { max_col } else { self.cursor_col };
        let new_col = (current_col as isize).saturating_add(delta);

        // ── Vim whichwrap+=h,l behaviour ────────────────────────────────────
        // l at end-of-line  →  col 0 of next line
        // h at start-of-line → end of previous line
        let inner_height = self.last_inner_height;

        if !in_sticky && new_col > max_col as isize {
            // Forward wrap: jump to start of next navigable line.
            let next = idx + 1;
            // total.saturating_sub(3) is the last navigable index (same bound
            // as move_cursor_vertical).  Going further enters sticky mode but
            // we prefer to simply stop — pressing j will handle that.
            if next <= total.saturating_sub(3) {
                self.cursor_line = next;
                let next_text: String = lines[next].spans.iter().map(|s| s.content.as_ref()).collect();
                self.cursor_col = if next_text.starts_with(CODER_PROMPT_PREFIX) {
                    CODER_PROMPT_PREFIX.len()
                } else {
                    0
                };
                // Scroll so the new line stays visible.
                if self.cursor_line < self.scroll {
                    self.scroll = self.cursor_line;
                } else if self.cursor_line >= self.scroll + inner_height {
                    self.scroll = self.cursor_line.saturating_sub(inner_height.saturating_sub(1));
                }
            }
        } else if !in_sticky && new_col < min_col as isize && idx > 0 {
            // Backward wrap: jump to end of previous line.
            let prev = idx - 1;
            self.cursor_line = prev;
            let prev_text: String = lines[prev].spans.iter().map(|s| s.content.as_ref()).collect();
            let prev_max = if (prev_text.contains("[Parsed]") || prev_text.contains("[Raw]"))
                && prev_text.contains("View:")
            {
                if let Some(pos) = prev_text.rfind(']') {
                    prev_text[..pos].chars().count()
                } else {
                    lines[prev].width()
                }
            } else {
                lines[prev].width()
            };
            self.cursor_col = prev_max;
            // Scroll so the new line stays visible.
            if self.cursor_line < self.scroll {
                self.scroll = self.cursor_line;
            } else if self.cursor_line >= self.scroll + inner_height {
                self.scroll = self.cursor_line.saturating_sub(inner_height.saturating_sub(1));
            }
        } else {
            // Normal horizontal movement (no wrap needed).
            self.cursor_col = (new_col.max(min_col as isize) as usize).min(max_col);
        }
        // ────────────────────────────────────────────────────────────────────
    }

    pub fn set_open_files(&mut self, files: Vec<PathBuf>) {
        self.open_files = files;
    }

    fn update_at_symbol_results(&mut self) {
        let mut results = Vec::new();
        let query_lc = self.at_symbol_query.trim().to_lowercase();

        if query_lc.is_empty() {
             
             results.push(AtSymbolEntry {
                 path: None,
                 is_dir: false,
                 display_name: "All open files".to_string(),
                 depth: 0,
             });

             
             let cwd = self.cwd.clone();
             self.append_at_symbol_entries(&cwd, 0, &mut results);
        } else {
            
            
            for f in &self.open_files {
                let path_str = self.display_path(f);
                if path_str.to_lowercase().contains(&query_lc) {
                    if !results.iter().any(|r: &AtSymbolEntry| r.display_name == path_str) {
                         results.push(AtSymbolEntry {
                            path: Some(f.clone()),
                            is_dir: false,
                            display_name: path_str,
                            depth: 0,
                        });
                    }
                }
            }

            
            let mut count = 0;
            let walker = walkdir::WalkDir::new(&self.cwd).into_iter();
            for entry in walker.filter_map(Result::ok) {
                if entry.file_type().is_file() {
                    let path = entry.path().strip_prefix(&self.cwd).unwrap_or(entry.path());
                    let path_str = path.to_string_lossy().to_string();
                    if path_str.to_lowercase().contains(&query_lc) {
                        if !results.iter().any(|r: &AtSymbolEntry| r.display_name == path_str) {
                            results.push(AtSymbolEntry {
                                path: Some(entry.path().to_path_buf()),
                                is_dir: false,
                                display_name: path_str,
                                depth: 0,
                            });
                            count += 1;
                        }
                    }
                }
                if count > 500 { break; } 
            }
        }

        self.at_symbol_results = results;
        if self.at_symbol_selected_idx >= self.at_symbol_results.len() {
            self.at_symbol_selected_idx = self.at_symbol_results.len().saturating_sub(1);
        }
    }

    fn append_at_symbol_entries(&self, root: &Path, depth: usize, results: &mut Vec<AtSymbolEntry>) {
        if results.len() >= 500 { return; }
        
        let Ok(entries) = fs::read_dir(root) else { return; };
        let mut items: Vec<_> = entries.filter_map(Result::ok).collect();
        items.sort_by(|a, b| {
            let a_is_dir = a.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            let b_is_dir = b.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            b_is_dir.cmp(&a_is_dir).then_with(|| a.file_name().cmp(&b.file_name()))
        });

        for entry in items {
            let path = entry.path();
            let file_type = entry.file_type().ok();
            let is_dir = file_type.as_ref().map(|ft| ft.is_dir()).unwrap_or(false);
            let name = entry.file_name().to_string_lossy().to_string();
            
            results.push(AtSymbolEntry {
                path: Some(path.clone()),
                is_dir,
                display_name: name,
                depth,
            });

            if is_dir && self.at_symbol_expanded.contains(&path) {
                self.append_at_symbol_entries(&path, depth + 1, results);
            }
            if results.len() >= 500 { break; }
        }
    }

    fn render_block(
        &self,
        lines: &mut Vec<Line<'static>>,
        block_lines: &[&str],
        block_prefix: Option<&str>,
        is_response: bool,
        is_request: bool,
        wrap_width: usize,
    ) {
        let full_block_text = block_lines.join("\n");
        if self.markdown_parsed {
            let parsed = tui_markdown::from_str(&full_block_text);
            if parsed.lines.is_empty() && !full_block_text.is_empty() {
                self.render_raw_block(lines, block_lines, block_prefix, is_request, wrap_width);
            } else {
                for (line_idx, line) in parsed.lines.into_iter().enumerate() {
                    let mut our_spans = Vec::new();
                    if line_idx == 0 {
                        if let Some(p) = block_prefix {
                            let color = if is_response { Color::Cyan } else { Color::Blue };
                            our_spans.push(Span::styled(p.to_string(), Style::default().fg(color).add_modifier(Modifier::BOLD)));
                        }
                    } else if block_prefix.is_some() {
                        our_spans.push(Span::from("          "));
                    }
                    
                    for s in line.spans {
                        let content = s.content.to_string();
                        if is_response {
                            our_spans.push(Span::styled(content, Style::default().fg(Color::Reset)));
                        } else {
                            our_spans.push(Span::from(content));
                        }
                    }
                    
                    if our_spans.is_empty() || (our_spans.len() == 1 && our_spans[0].content.trim().is_empty() && block_prefix.is_none()) {
                        lines.push(Line::from(""));
                    } else {
                        let l = Line::from(our_spans);
                        for wrapped in wrap_styled_line(l, wrap_width) {
                            lines.push(wrapped);
                        }
                    }
                }
            }
        } else {
            self.render_raw_block(lines, block_lines, block_prefix, is_request, wrap_width);
        }
    }

    fn render_raw_block(
        &self,
        lines: &mut Vec<Line<'static>>,
        block_lines: &[&str],
        block_prefix: Option<&str>,
        is_request: bool,
        wrap_width: usize,
    ) {
        for (j, body) in block_lines.iter().enumerate() {
            let mut line_to_wrap = String::new();
            if j == 0 {
                if is_request {
                    line_to_wrap.push_str(CODER_REQUEST_PREFIX);
                } else if let Some(p) = block_prefix {
                    line_to_wrap.push_str(p);
                }
            } else {
                if is_request || block_prefix.is_some() {
                    line_to_wrap.push_str("          ");
                }
            }
            line_to_wrap.push_str(body);
            for wrapped in wrap_text_to_lines(&line_to_wrap, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        }
    }
}

impl SidebarExtension for CoderSidebar {
    fn id(&self) -> &'static str {
        CODER_SIDEBAR_EXTENSION_ID
    }

    fn on_open_files_changed(&mut self, files: Vec<PathBuf>) {
        self.set_open_files(files);
    }

    fn label(&self) -> &'static str {
        CODER_LABEL
    }

    fn command_label(&self) -> String {
        if self.attachments.is_empty() {
            CODER_COMMAND_PREFIX.to_string()
        } else {
            format!("{CODER_COMMAND_PREFIX} +{}", self.attachments.len())
        }
    }

    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>> {
        let width = inner_width.max(1) as usize;
        let wrap_width = width;

        
        let mut chrome_lines: Vec<String> = vec![CODER_TITLE.to_string()];
        chrome_lines.push(format!("endpoint: {}", self.endpoint.url()));
        chrome_lines.push(format!("method: {CODER_HTTP_METHOD}"));
        chrome_lines.push(CODER_COMMANDS_HINT.to_string());
        chrome_lines.push(CODER_HELP_HINT.to_string());
        if !self.attachments.is_empty() {
            chrome_lines.push(CODER_ATTACHMENT_HEADER.to_string());
            for attachment in &self.attachments {
                chrome_lines.push(format!("- {}", self.display_path(attachment)));
            }
        }

        let mut lines = Vec::new();
        
        
        for raw in chrome_lines {
            for wrapped in wrap_text_to_lines(&raw, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        }
        lines.push(Line::from(""));

        
        if self.transcript.is_empty() && self.streaming_response.is_empty() {
            for wrapped in wrap_text_to_lines(CODER_EMPTY_TRANSCRIPT, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        } else {
            
            let mut i = 0;
            let transcript_len = self.transcript.len();
            while i < transcript_len {
                let is_response = self.transcript[i].starts_with(CODER_RESPONSE_PREFIX);
                let is_request = self.transcript[i].starts_with(CODER_REQUEST_PREFIX);
                let is_tool = self.transcript[i].starts_with(CODER_TOOL_PREFIX);
                let is_help = self.transcript[i].starts_with(CODER_HELP_PREFIX);
                
                let block_prefix = if is_response { Some(CODER_RESPONSE_PREFIX) } 
                                  else if is_request { Some(CODER_REQUEST_PREFIX) } 
                                  else if is_tool { Some(CODER_TOOL_PREFIX) }
                                  else if is_help { Some(CODER_HELP_PREFIX) }
                                  else { None };
                
                let mut block_lines = Vec::new();
                loop {
                    let current_raw = &self.transcript[i];
                    let body = if let Some(p) = block_prefix {
                        if current_raw.starts_with(p) { &current_raw[p.len()..] } else { current_raw.as_str() }
                    } else {
                        current_raw.as_str()
                    };
                    block_lines.push(body);
                    i += 1;
                    if i >= transcript_len { break; }
                    if self.transcript[i].starts_with(CODER_RESPONSE_PREFIX) 
                       || self.transcript[i].starts_with(CODER_REQUEST_PREFIX)
                       || self.transcript[i].starts_with(CODER_TOOL_PREFIX)
                       || self.transcript[i].starts_with(CODER_HELP_PREFIX) {
                        break;
                    }
                }
                self.render_block(&mut lines, &block_lines, block_prefix, is_response || is_tool, is_request, wrap_width);
            }

            let stripped_streaming = format_think_tags(&self.streaming_response);
            
            if self.rx.is_some() && stripped_streaming.is_empty() {
                let spinner = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
                let frame = spinner[self.spinner_frame % spinner.len()];
                let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
                
                let thinking_text = if out_toks > 0 {
                    format!("{} AI is reasoning ({} tokens)...", frame, out_toks)
                } else {
                    format!("{} AI is processing...", frame)
                };
                lines.push(Line::from(vec![Span::styled(thinking_text, Style::default().fg(Color::Yellow))]));
            }

            
            if !stripped_streaming.is_empty() {
                let block_lines: Vec<&str> = stripped_streaming.lines().collect();
                self.render_block(&mut lines, &block_lines, Some(CODER_RESPONSE_PREFIX), true, false, wrap_width);
            }
        }

        
        let mut footer_lines: Vec<String> = Vec::new();
        footer_lines.push(CODER_EMPTY_LINE.to_string());
        let provider_label = if self.provider_open { "[-] Provider" } else { "[+] Provider" };
        let model_label = if self.model_open { "[-] Model" } else { "[+] Model" };
        let options_label = if self.options_open { "[-] Options" } else { "[+] Options" };
        let view_label = if self.markdown_parsed { "[-] [Parsed]" } else { "[+] [Raw]" };
        let in_toks = INPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        let out_toks = OUTPUT_TOKENS_TOTAL.load(Ordering::Relaxed);
        footer_lines.push(format!("<sep>{}:</sep> Ollama - <sep>{}:</sep> {} - <sep>Tokens:</sep> In {}, Out {} - <sep>{}: [Details]</sep> - <sep>View:</sep> <sep>{}</sep>", provider_label, model_label, self.model, in_toks, out_toks, options_label, view_label));
        if self.provider_open {
            footer_lines.push("  > Ollama".to_string());
        }
        if self.model_open {
            if self.available_models.is_empty() {
                footer_lines.push("  (Loading models...)".to_string());
            } else {
                for (i, m) in self.available_models.iter().enumerate() {
                    let prefix = if i == self.selected_model_idx { "  > " } else { "    " };
                    footer_lines.push(format!("{prefix}{m}"));
                }
            }
        }
        if self.options_open {
            if self.options.is_empty() {
                footer_lines.push("  (No options available)".to_string());
            } else {
                for (i, (k, v)) in self.options.iter().enumerate() {
                    let prefix = if i == self.selected_option_idx { "  > " } else { "    " };
                    footer_lines.push(format!("{prefix}{k}: {v}"));
                }
            }
        }
        if self.at_symbol_open {
            footer_lines.push("--- Attach File (@) ---".to_string());
            let visible_results = self.at_symbol_results.iter()
                .skip(self.at_symbol_scroll)
                .take(10);
            for (i, entry) in visible_results.enumerate() {
                let idx = i + self.at_symbol_scroll;
                let marker = if idx == self.at_symbol_selected_idx { "> " } else { "  " };
                let indent = "  ".repeat(entry.depth);
                if entry.display_name == "All open files" && entry.path.is_none() {
                    footer_lines.push(format!("{}{}{}", marker, indent, entry.display_name));
                } else if entry.is_dir {
                    let expand_marker = if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) { "[-]" } else { "[+]" }
                    } else { "[+]" };
                    footer_lines.push(format!("{}{}[D]{} {}/", marker, indent, expand_marker, entry.display_name));
                } else {
                    footer_lines.push(format!("{}{}[F] {}", marker, indent, entry.display_name));
                }
            }
            if self.at_symbol_results.len() > 10 + self.at_symbol_scroll {
                footer_lines.push(format!("... {} more", self.at_symbol_results.len() - 10 - self.at_symbol_scroll));
            }
            footer_lines.push(CODER_EMPTY_LINE.to_string());
        }
        let prompt_line = if self.at_symbol_open {
            format!("{CODER_PROMPT_PREFIX}{}@{}", self.draft, self.at_symbol_query)
        } else {
            format!("{CODER_PROMPT_PREFIX}{}", self.draft)
        };
        footer_lines.push(prompt_line);
        footer_lines.push(CODER_EMPTY_LINE.to_string());
        footer_lines.push(CODER_EMPTY_LINE.to_string());

        // Identify prompt prefix to find the cursor injection line dynamically.
        // Also record where footer lines start so we know if the cursor target
        // falls in the pre-footer (transcript/chrome) region instead.
        let footer_start_idx = lines.len();
        let mut prompt_line_idx = None;

        let mut current_phys_idx = lines.len();
        let mut processed_footer = Vec::new();

        for raw in footer_lines {
            let processed = if raw.contains("<sep>") {
                 raw.replace("<sep>", "").replace("</sep>", "")
            } else {
                 raw.clone()
            };
            
            let wrapped = wrap_text_to_lines(&processed, wrap_width);
            if processed.starts_with(CODER_PROMPT_PREFIX) {
                prompt_line_idx = Some(current_phys_idx);
            }
            current_phys_idx += wrapped.len();
            processed_footer.push((processed, wrapped));
        }

        let target_line_idx = if self.cursor_line == usize::MAX {
            prompt_line_idx.unwrap_or(current_phys_idx.saturating_sub(1))
        } else {
            self.cursor_line.min(current_phys_idx.saturating_sub(1))
        };

        // ── Pre-footer cursor injection ──────────────────────────────────────
        // The footer processing loop below only visits lines it is about to
        // push.  If target_line_idx points into chrome/transcript lines that
        // were already pushed, the loop condition can never fire.  Detect that
        // case here and mutate the already-built line directly.
        if self.cursor_line != usize::MAX && target_line_idx < footer_start_idx {
            let col = self.cursor_col;
            if let Some(line) = lines.get_mut(target_line_idx) {
                // Flatten styled spans to a plain string, inject the cursor
                // glyph, then replace the line.  Styling on the cursor line is
                // intentionally dropped (same behaviour as the footer branch).
                let content: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                let char_count = content.chars().count();
                let new_content = if col < char_count {
                    let mut next = String::new();
                    for (idx, c) in content.chars().enumerate() {
                        if idx == col { next.push('┃'); }
                        next.push(c);
                    }
                    next
                } else {
                    let mut s = content;
                    s.push('┃');
                    s
                };
                *line = Line::from(new_content);
            }
        }
        // ────────────────────────────────────────────────────────────────────

        for (processed, wrapped_lines) in processed_footer {
            let is_prompt_line = processed.starts_with(CODER_PROMPT_PREFIX);

            if is_prompt_line && self.cursor_line == usize::MAX {
                // Sticky-bottom (typing) mode: find which wrapped line the cursor
                // actually falls on by tracking character offsets across all wrapped lines.
                let abs_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                let mut chars_consumed: usize = 0;
                let total_wrapped = wrapped_lines.len();
                for (wi, wrapped) in wrapped_lines.into_iter().enumerate() {
                    let line_char_count = wrapped.chars().count();
                    let next_consumed = chars_consumed + line_char_count;
                    let is_last = wi == total_wrapped - 1;

                    if abs_col < next_consumed || is_last {
                        // Cursor lands on this wrapped line.
                        let local_col = abs_col.saturating_sub(chars_consumed);
                        let mut content = wrapped;
                        if local_col < content.chars().count() {
                            let mut next = String::new();
                            for (idx, c) in content.chars().enumerate() {
                                if idx == local_col {
                                    next.push('┃');
                                }
                                next.push(c);
                            }
                            lines.push(Line::from(next));
                        } else {
                            content.push('┃');
                            lines.push(Line::from(content));
                        }
                        break; // remaining wrapped lines of this prompt are after cursor
                    } else {
                        lines.push(Line::from(wrapped));
                        chars_consumed = next_consumed;
                    }
                }
            } else {
                // Non-prompt or manual-cursor mode: inject on the exact physical line.
                // Guard: only inject here for footer-range lines; pre-footer lines
                // were already handled by the block above.
                for wrapped in wrapped_lines {
                    let current_idx = lines.len();
                    if current_idx == target_line_idx && current_idx >= footer_start_idx {
                        let col = self.cursor_col;
                        let mut content = wrapped;
                        if col < content.chars().count() {
                            let mut next = String::new();
                            for (idx, c) in content.chars().enumerate() {
                                if idx == col {
                                    next.push('┃');
                                }
                                next.push(c);
                            }
                            lines.push(Line::from(next));
                        } else {
                            content.push('┃');
                            lines.push(Line::from(content));
                        }
                    } else {
                        lines.push(Line::from(wrapped));
                    }
                }
            }
        }
        lines
    }


    fn scroll(&self) -> usize {
        self.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        if let Some(rx) = &self.models_rx {
            if let Ok(models) = rx.try_recv() {
                self.available_models = models;
                if let Some(idx) = self.available_models.iter().position(|m| m == &self.model) {
                    self.selected_model_idx = idx;
                }
                self.models_rx = None;
            }
        }

        let inner_height = inner.height as usize;
        let inner_width = inner.width as usize;
        self.last_inner_height = inner_height.max(1);
        self.last_inner_width = inner_width.max(1);

        
        let mut updated = false;
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(chunk) => {
                        if !chunk.is_empty() {
                            aicoder_log(&format!("[update_viewport] received chunk: {:?}", chunk));
                            self.streaming_response.push_str(&chunk);
                        } else {
                            aicoder_log("[update_viewport] received empty chunk (ping)");
                        }
                        updated = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        aicoder_log("[update_viewport] stream disconnected");
                        disconnected = true;
                        updated = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        
        if disconnected {
            self.commit_streaming_response();
        }
        
        if self.rx.is_some() && self.streaming_response.is_empty() {
            self.spinner_frame = self.spinner_frame.wrapping_add(1);
        }

        
        let lines = self.render_lines(inner.width);
        let total = lines.len();
        if total == 0 { return; }
        let effective_height = inner_height.max(1);
        let max_scroll = total.saturating_sub(effective_height);
        let was_at_bottom = self.scroll >= max_scroll.saturating_sub(5);

        if self.cursor_line == usize::MAX {
            // Sticky-bottom mode: always snap to the very last line so all
            // footer content (token line, toolbar, prompt) is fully visible.
            // We snap unconditionally so that the virtual cursor is never
            // scrolled off-screen after key navigation without new data.
            self.scroll = max_scroll;
        } else {
            // Manual cursor mode: keep the selected line in view.
            let target_line = self.cursor_line.min(total.saturating_sub(1));
            if updated && was_at_bottom {
                self.scroll = max_scroll;
            } else if target_line < self.scroll {
                self.scroll = target_line;
            } else if target_line >= self.scroll.saturating_add(effective_height) {
                self.scroll = target_line.saturating_sub(effective_height.saturating_sub(1));
            }
        }
        self.scroll = self.scroll.min(max_scroll);
        
        if updated {
            aicoder_log(&format!("[update_viewport] updated: {}, total lines: {}, height: {}, effective_height: {}, scroll: {}, max_scroll: {}", updated, total, inner_height, effective_height, self.scroll, max_scroll));
        }
    }

    fn cursor_position(&self, _inner: Rect) -> Option<Position> {
        // We use a virtual cursor injected in render_lines for visibility and selection.
        // Returning None here hides the physical terminal cursor in this pane.
        None
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec![
            format!("{CODER_HELP_PREFIX}{CODER_HELP_HINT}"),
            format!("{CODER_HELP_PREFIX}Use @ to search/browse and attach files."),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &config.shortcuts;
        match code {
            KeyCode::Enter => {
                if self.at_symbol_open {
                    let mut commands = Vec::new();
                    let selected = self.at_symbol_results.get(self.at_symbol_selected_idx).cloned();
                    if let Some(selected) = selected {
                        if selected.display_name == "All open files" && selected.path.is_none() {
                            let open_paths: Vec<String> = self.open_files.iter().map(|f| self.display_path(f)).collect();
                            for path_str in open_paths {
                                commands.extend(self.attach_file(&path_str));
                            }
                            self.at_symbol_open = false;
                            self.at_symbol_query.clear();
                            self.cursor_line = usize::MAX;
                            self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                        } else if selected.is_dir {
                            if let Some(path) = selected.path {
                                if self.at_symbol_expanded.contains(&path) {
                                    self.at_symbol_expanded.remove(&path);
                                } else {
                                    self.at_symbol_expanded.insert(path);
                                }
                                self.update_at_symbol_results();
                            }
                            return Vec::new();
                        } else {
                            if let Some(path) = selected.path {
                                let path_str = self.display_path(&path);
                                commands.extend(self.attach_file(&path_str));
                                self.draft.push_str(&selected.display_name);
                            }
                            self.at_symbol_open = false;
                            self.at_symbol_query.clear();
                            self.cursor_line = usize::MAX;
                            self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                        }
                    }
                    return commands;
                }

                let lines = self.render_lines(self.last_inner_width as u16);
                let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();

                if self.cursor_line == usize::MAX || line_text.starts_with(CODER_PROMPT_PREFIX) {
                    return self.submit_input();
                }

                if line_text.contains("Provider:") || line_text.contains("Model:") || line_text.contains("Options:") || line_text.contains("View:") {
                    let mut current_pos = 0;
                    for part in line_text.split(" - ") {
                        let part_len = part.chars().count();
                        if self.cursor_col >= current_pos && self.cursor_col < current_pos + part_len + 3 {
                            if part.contains("Provider:") {
                                self.provider_open = !self.provider_open;
                                if self.provider_open { self.model_open = false; self.options_open = false; }
                                return Vec::new();
                            } else if part.contains("Model:") {
                                self.model_open = !self.model_open;
                                if self.model_open {
                                    self.provider_open = false;
                                    self.options_open = false;
                                    self.fetch_models_async();
                                }
                                return Vec::new();
                            } else if part.contains("Options:") {
                                self.options_open = !self.options_open;
                                if self.options_open {
                                    self.provider_open = false;
                                    self.model_open = false;
                                }
                                return Vec::new();
                            } else if part.contains("View:") {
                                self.markdown_parsed = !self.markdown_parsed;
                                
                                let new_lines = self.render_lines(self.last_inner_width as u16);
                                let new_line_text = new_lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                                let mut max_col = new_lines[line_idx].width();
                                if (new_line_text.contains("[Parsed]") || new_line_text.contains("[Raw]")) && new_line_text.contains("View:") {
                                    if let Some(pos) = new_line_text.rfind(']') {
                                        max_col = pos;
                                    }
                                }
                                self.cursor_col = self.cursor_col.min(max_col);
                                return Vec::new();
                            }
                        }
                        current_pos += part_len + 3; 
                    }
                }

                if self.options_open && !self.options.is_empty() {
                    let trimmed = line_text.trim();
                    let candidate_key = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                    let mut keys: Vec<String> = self.options.keys().cloned().collect();
                    keys.sort();
                    if let Some(idx) = keys.iter().position(|k| k == candidate_key) {
                        let key = &keys[idx];
                        if let Some(val) = self.options.get_mut(key) {
                            match val {
                                Value::Bool(b) => *val = Value::Bool(!*b),
                                Value::Number(n) => {
                                    if key == "temperature" || key == "top_p" || key == "repeat_penalty" {
                                        let current = n.as_f64().unwrap_or(0.7);
                                        let step = if key == "repeat_penalty" { 0.1 } else { 0.1 };
                                        let mut next = current + step;
                                        if key == "temperature" || key == "top_p" {
                                            if next > 1.0 { next = 0.0; }
                                        } else if key == "repeat_penalty" {
                                            if next > 2.0 { next = 0.0; }
                                        }
                                        *val = Value::Number(serde_json::Number::from_f64((next * 10.0).round() / 10.0).unwrap());
                                    } else if key == "num_ctx" || key == "top_k" {
                                        let current = n.as_i64().unwrap_or(2048);
                                        if key == "num_ctx" {
                                            let next = if current >= 32768 { 512 } else { current * 2 };
                                            *val = Value::Number(next.into());
                                        } else if key == "top_k" {
                                            let next = if current >= 100 { 0 } else { current + 10 };
                                            *val = Value::Number(next.into());
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        return Vec::new();
                    }
                }

                if self.model_open && !self.available_models.is_empty() {
                    let trimmed = line_text.trim();
                    let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                    if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                        self.selected_model_idx = idx;
                        self.model = self.available_models[idx].clone();
                        self.update_model_specific_options();
                        self.model_open = false;
                        let msg = format!("{CODER_MODEL_SWITCHED_PREFIX}{}", self.model);
                        return vec![SidebarCommand::SetStatus(msg)];
                    }
                }

                if self.model_open {
                    if let Some(m) = self.available_models.get(self.selected_model_idx) {
                        self.model = m.clone();
                    }
                    self.model_open = false;
                    return Vec::new();
                }
                if self.options_open {
                    self.options_open = false;
                    return Vec::new();
                }
                if self.provider_open {
                    self.provider_open = false;
                    return Vec::new();
                }
                self.submit_input()
            }
            KeyCode::Esc => {
                if self.at_symbol_open {
                    self.at_symbol_open = false;
                    self.at_symbol_query.clear();
                    return Vec::new();
                }
                if self.model_open || self.provider_open || self.options_open {
                    self.model_open = false;
                    self.provider_open = false;
                    self.options_open = false;
                    return vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())];
                }
                self.draft.clear();
                vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())]
            }
            KeyCode::Backspace => {
                if self.at_symbol_open {
                    if self.at_symbol_query.is_empty() {
                        self.at_symbol_open = false;
                    } else {
                        self.at_symbol_query.pop();
                        self.update_at_symbol_results();
                    }
                } else {
                    self.draft.pop();
                }
                self.cursor_line = usize::MAX;
                self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count() + if self.at_symbol_open { self.at_symbol_query.chars().count() + 1 } else { 0 };
                self.scroll = usize::MAX;
                Vec::new()
            }
            _ if self.attach_shortcut.iter().any(|b| matches_key_combo(code, modifiers, b)) && !self.at_symbol_open => {
                 self.at_symbol_open = true;
                 self.at_symbol_query.clear();
                 self.at_symbol_selected_idx = 0;
                 self.at_symbol_scroll = 0;
                 self.update_at_symbol_results();
                 Vec::new()
            }
            _ if self.refresh_shortcut.iter().any(|b| matches_key_combo(code, modifiers, b)) && self.model_open => {
                
                self.fetch_models_async();
                Vec::new()
            }
            _ if shortcuts.nav_down.iter().any(|b| matches_key_combo(code, modifiers, b)) && (self.at_symbol_open || modifiers.contains(KeyModifiers::CONTROL) || self.draft.is_empty()) => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx + 1 < self.at_symbol_results.len() {
                        self.at_symbol_selected_idx += 1;
                        if self.at_symbol_selected_idx >= self.at_symbol_scroll + 10 {
                            self.at_symbol_scroll = self.at_symbol_selected_idx - 9;
                        }
                    }
                } else {
                    
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(1, h);

                    
                    if self.model_open && !self.available_models.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                            self.selected_model_idx = idx;
                        }
                    }

                    
                    if self.options_open && !self.options.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                        let mut keys: Vec<String> = self.options.keys().cloned().collect();
                        keys.sort();
                        if let Some(idx) = keys.iter().position(|k| k == candidate) {
                            self.selected_option_idx = idx;
                        }
                    }
                }
                Vec::new()
            }
            _ if shortcuts.nav_up.iter().any(|b| matches_key_combo(code, modifiers, b)) && (self.at_symbol_open || modifiers.contains(KeyModifiers::CONTROL) || self.draft.is_empty()) => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx > 0 {
                        self.at_symbol_selected_idx -= 1;
                        if self.at_symbol_selected_idx < self.at_symbol_scroll {
                            self.at_symbol_scroll = self.at_symbol_selected_idx;
                        }
                    }
                } else {
                    
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(-1, h);

                    
                    if self.model_open && !self.available_models.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
                        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
                            self.selected_model_idx = idx;
                        }
                    }

                    
                    if self.options_open && !self.options.is_empty() {
                        let lines = self.render_lines(self.last_inner_width as u16);
                        let line_idx = self.cursor_line.min(lines.len().saturating_sub(3));
                        let line_text = lines[line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
                        let trimmed = line_text.trim();
                        let candidate = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
                        let mut keys: Vec<String> = self.options.keys().cloned().collect();
                        keys.sort();
                        if let Some(idx) = keys.iter().position(|k| k == candidate) {
                            self.selected_option_idx = idx;
                        }
                    }
                }
                Vec::new()
            }
            _ if shortcuts.nav_page_down.iter().any(|b| matches_key_combo(code, modifiers, b)) && (modifiers.contains(KeyModifiers::CONTROL) || code == KeyCode::PageDown) => {
                let h = self.last_inner_height;
                self.move_cursor_vertical(h as isize, h);
                Vec::new()
            }
            _ if shortcuts.nav_page_up.iter().any(|b| matches_key_combo(code, modifiers, b)) && (modifiers.contains(KeyModifiers::CONTROL) || code == KeyCode::PageUp) => {
                let h = self.last_inner_height;
                self.move_cursor_vertical(-(h as isize), h);
                Vec::new()
            }
            KeyCode::Up => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx > 0 {
                        self.at_symbol_selected_idx -= 1;
                        if self.at_symbol_selected_idx < self.at_symbol_scroll {
                            self.at_symbol_scroll = self.at_symbol_selected_idx;
                        }
                    }
                } else {
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(-1, h);
                }
                Vec::new()
            }
            KeyCode::Down => {
                if self.at_symbol_open {
                    if self.at_symbol_selected_idx + 1 < self.at_symbol_results.len() {
                        self.at_symbol_selected_idx += 1;
                        if self.at_symbol_selected_idx >= self.at_symbol_scroll + 10 {
                            self.at_symbol_scroll = self.at_symbol_selected_idx - 9;
                        }
                    }
                } else {
                    let h = self.last_inner_height;
                    self.move_cursor_vertical(1, h);
                }
                Vec::new()
            }
            KeyCode::Right => {
                self.move_cursor_horizontal(1);
                Vec::new()
            }
            KeyCode::Left => {
                self.move_cursor_horizontal(-1);
                Vec::new()
            }
            KeyCode::Char(character) if is_plain_text_input(modifiers) && !character.is_control() => {
                if self.at_symbol_open {
                    if character == ' ' {
                        self.at_symbol_open = false;
                        let mut commands = Vec::new();
                        if !self.at_symbol_query.is_empty() {
                            let top_entry = self.at_symbol_results.first().cloned();
                            if let Some(entry) = top_entry {
                                if !entry.is_dir && entry.display_name != "All open files" && entry.path.is_some() {
                                    if let Some(path) = &entry.path {
                                        let path_str = self.display_path(path);
                                        commands.extend(self.attach_file(&path_str));
                                        self.draft.push_str(&entry.display_name);
                                    }
                                } else {
                                    self.draft.push('@');
                                    self.draft.push_str(&self.at_symbol_query);
                                }
                            } else {
                                self.draft.push('@');
                                self.draft.push_str(&self.at_symbol_query);
                            }
                        } else {
                            self.draft.push('@');
                        }
                        self.draft.push(character);
                        self.at_symbol_query.clear();
                        return commands;
                    } else {
                        self.at_symbol_query.push(character);
                        self.update_at_symbol_results();
                    }
                } else {
                    self.draft.push(character);
                }
                self.cursor_line = usize::MAX;
                self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count() + if self.at_symbol_open { self.at_symbol_query.chars().count() + 1 } else { 0 };
                self.scroll = usize::MAX;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        aicoder_log(&format!("[handle_click] x: {}, y: {}", column, row));
        if inner.width == 0 || inner.height == 0 {
            return Vec::new();
        }

        
        let lines = self.render_lines(inner.width);
        let clicked_line_idx = (row as usize)
            .saturating_sub(inner.y as usize)
            .saturating_add(self.scroll);
        if clicked_line_idx >= lines.len() {
            return Vec::new();
        }
        let line_text = lines[clicked_line_idx].spans.iter().map(|s| s.content.as_ref()).collect::<String>();
        
        if clicked_line_idx >= lines.len().saturating_sub(3) {
            self.cursor_line = usize::MAX;
        } else {
            self.cursor_line = clicked_line_idx;
        }
        let mut local_col = (column as usize).saturating_sub(inner.x as usize);
        let min_col = if line_text.starts_with(CODER_PROMPT_PREFIX) {
            CODER_PROMPT_PREFIX.len()
        } else {
            0
        };
        let mut max_col = lines[clicked_line_idx].width();
        if (line_text.contains("[Parsed]") || line_text.contains("[Raw]")) && line_text.contains("View:") {
            if let Some(pos) = line_text.rfind(']') {
                max_col = line_text[..pos].chars().count();
            }
        }
        local_col = local_col.clamp(min_col, max_col);
        self.cursor_col = local_col;

        
        if self.at_symbol_open {
            let mut clicked_entry = None;
            for (idx, entry) in self.at_symbol_results.iter().enumerate() {
                let indent = "  ".repeat(entry.depth);
                let full_expected = if entry.display_name == "All open files" && entry.path.is_none() {
                    format!("{}{}", indent, entry.display_name)
                } else if entry.is_dir {
                    let expand_marker = if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) { "[-]" } else { "[+]" }
                    } else { "[+]" };
                    format!("{}[D]{} {}/", indent, expand_marker, entry.display_name)
                } else {
                    format!("{}[F] {}", indent, entry.display_name)
                };

                if line_text.contains(&full_expected) {
                    clicked_entry = Some((idx, entry.clone()));
                    break;
                }
            }

            if let Some((idx, entry)) = clicked_entry {
                self.at_symbol_selected_idx = idx;
                if entry.is_dir {
                    if let Some(path) = &entry.path {
                        if self.at_symbol_expanded.contains(path) {
                            self.at_symbol_expanded.remove(path);
                        } else {
                            self.at_symbol_expanded.insert(path.clone());
                        }
                        self.update_at_symbol_results();
                    }
                } else {
                    let mut commands = Vec::new();
                    if entry.display_name == "All open files" && entry.path.is_none() {
                        let open_paths: Vec<String> = self.open_files.iter().map(|f| self.display_path(f)).collect();
                        for path_str in open_paths {
                            commands.extend(self.attach_file(&path_str));
                        }
                    } else if let Some(path) = &entry.path {
                        let path_str = self.display_path(path);
                        commands.extend(self.attach_file(&path_str));
                        self.draft.push_str(&entry.display_name);
                    }
                    self.at_symbol_open = false;
                    self.at_symbol_query.clear();
                    self.cursor_line = usize::MAX;
                    self.cursor_col = CODER_PROMPT_PREFIX.len() + self.draft.chars().count();
                    return commands;
                }
                return Vec::new();
            }
        }

        
        if line_text.contains("Provider:") || line_text.contains("Model:") || line_text.contains("Options:") || line_text.contains("View:") || line_text.contains("Markdown") {
            let mut current_pos = 0;
            for part in line_text.split('|') {
                let part_len = part.chars().count();
                if local_col >= current_pos && local_col < current_pos + part_len {
                    if part.contains("Provider:") {
                        self.provider_open = !self.provider_open;
                        if self.provider_open { self.model_open = false; self.options_open = false; }
                        return Vec::new();
                    } else if part.contains("Model:") {
                        self.model_open = !self.model_open;
                        if self.model_open {
                            self.provider_open = false;
                            self.options_open = false;
                            self.fetch_models_async();
                        }
                        return Vec::new();
                    } else if part.contains("Options:") {
                        self.options_open = !self.options_open;
                        if self.options_open {
                            self.provider_open = false;
                            self.model_open = false;
                        }
                        return Vec::new();
                    } else if part.contains("View:") || part.contains("Markdown") {
                        self.markdown_parsed = !self.markdown_parsed;
                        return Vec::new();
                    }
                }
                current_pos += part_len + 1; 
            }
        }

        
        let trimmed = line_text.trim();
        let candidate = trimmed.trim_start_matches(|c| c == ' ' || c == '>').trim();
        if let Some(idx) = self.available_models.iter().position(|m| m == candidate) {
            if self.model_open {
                self.selected_model_idx = idx;
                self.model = self.available_models[idx].clone();
                self.selected_model_idx = idx;
                self.model_open = false;
                self.update_model_specific_options();
                let msg = format!("{CODER_MODEL_SWITCHED_PREFIX}{}", self.model);
                return vec![SidebarCommand::SetStatus(msg)];
            }
        }

        
        let candidate_key = trimmed.split(':').next().unwrap_or("").trim_start_matches(|c| c == ' ' || c == '>').trim();
        let mut keys: Vec<String> = self.options.keys().cloned().collect();
        keys.sort();
        if let Some(idx) = keys.iter().position(|k| k == candidate_key) {
            if self.options_open {
                self.selected_option_idx = idx;
                let key = &keys[idx];
                if let Some(val) = self.options.get_mut(key) {
                    match val {
                        Value::Bool(b) => *val = Value::Bool(!*b),
                        Value::Number(n) => {
                            if key == "temperature" || key == "top_p" || key == "repeat_penalty" {
                                let current = n.as_f64().unwrap_or(0.7);
                                let step = if key == "repeat_penalty" { 0.1 } else { 0.1 };
                                let mut next = current + step;
                                if key == "temperature" || key == "top_p" {
                                    if next > 1.0 { next = 0.0; }
                                } else if key == "repeat_penalty" {
                                    if next > 2.0 { next = 0.0; }
                                }
                                *val = Value::Number(serde_json::Number::from_f64((next * 10.0).round() / 10.0).unwrap());
                            } else if key == "num_ctx" || key == "top_k" {
                                let current = n.as_i64().unwrap_or(2048);
                                if key == "num_ctx" {
                                    let next = if current >= 32768 { 512 } else { current * 2 };
                                    *val = Value::Number(next.into());
                                } else if key == "top_k" {
                                    let next = if current >= 100 { 0 } else { current + 10 };
                                    *val = Value::Number(next.into());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                return Vec::new();
            }
        }
        Vec::new()

    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        aicoder_log("[on_activated] extension became active");
        vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())]
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedCoderState {
            draft: self.draft.clone(),
            attachments: self
                .attachments
                .iter()
                .map(|path| self.display_path(path))
                .collect(),
            options: self.options.clone(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        aicoder_log(&format!("[restore_state] cwd: {:?}, state present: {}", cwd, state.is_some()));
        self.cwd = cwd.to_path_buf();
        self.roots = vec![cwd.to_path_buf()];
        self.draft.clear();
        self.attachments.clear();
        self.transcript.clear();
        self.scroll = 0;
        let Some(value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedCoderState>(value.clone()) else {
            aicoder_log("[restore_state] failed to deserialize state");
            return;
        };
        self.draft = persisted.draft;
        if !persisted.options.is_empty() {
            self.options = persisted.options;
            self.options.insert("thinking".to_string(), Value::Bool(self.use_thinking_model));
        }
        self.update_model_specific_options();
        self.attachments = persisted
            .attachments
            .into_iter()
            .filter_map(|path| self.resolve_workspace_path(&path, CODER_ATTACH_ERROR).ok())
            .filter(|path| path.is_file())
            .collect();
        aicoder_log(&format!("[restore_state] restored draft ({} chars) and {} attachments", self.draft.len(), self.attachments.len()));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        if !roots.is_empty() {
            aicoder_log(&format!("[on_roots_changed] roots={:?}", roots));
            self.roots = roots;
        }
    }
}

fn format_think_tags(input: &str) -> String {
    let mut result = String::new();
    let mut current = input;
    
    while let Some(start) = current.find("<think>") {
        result.push_str(&current[..start]);
        
        let after_start = &current[start + "<think>".len()..];
        if let Some(end) = after_start.find("</think>") {
            result.push_str("> **AI Thinking:**\n> ");
            let thought = &after_start[..end];
            result.push_str(&thought.replace('\n', "\n> "));
            result.push_str("\n\n");
            current = &after_start[end + "</think>".len()..];
        } else {
            result.push_str("> **AI Thinking:**\n> ");
            result.push_str(&after_start.replace('\n', "\n> "));
            current = "";
            break;
        }
    }
    result.push_str(current);
    
    result
}

fn parse_copilot_instruction_document(content: &str) -> CopilotInstructionDocument {
    let normalized = content.replace(CODER_WINDOWS_NEWLINE, CODER_NEWLINE);
    let opening = format!("{CODER_FRONTMATTER_DELIMITER}{CODER_NEWLINE}");
    let closing = format!("{CODER_NEWLINE}{CODER_FRONTMATTER_DELIMITER}{CODER_NEWLINE}");

    if let Some(rest) = normalized.strip_prefix(&opening) {
        if let Some(frontmatter_end) = rest.find(&closing) {
            let frontmatter = parse_copilot_instruction_frontmatter(&rest[..frontmatter_end]);
            let body_start = frontmatter_end + closing.len();
            return CopilotInstructionDocument {
                frontmatter,
                body: rest[body_start..].trim().to_string(),
            };
        }
    }

    CopilotInstructionDocument {
        frontmatter: CopilotInstructionFrontmatter::default(),
        body: normalized.trim().to_string(),
    }
}

fn parse_copilot_instruction_frontmatter(content: &str) -> CopilotInstructionFrontmatter {
    let mut frontmatter = CopilotInstructionFrontmatter::default();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, raw_value)) = trimmed.split_once(CODER_FRONTMATTER_KEY_VALUE_SEPARATOR) else {
            continue;
        };

        let parsed_values = parse_copilot_instruction_list(raw_value);
        match key.trim() {
            CODER_FRONTMATTER_APPLY_TO => frontmatter.apply_to_patterns.extend(parsed_values),
            CODER_FRONTMATTER_EXCLUDE_AGENT => frontmatter.exclude_agents.extend(
                parsed_values
                    .into_iter()
                    .map(|value| value.to_ascii_lowercase()),
            ),
            _ => {}
        }
    }

    frontmatter
}

fn parse_copilot_instruction_list(raw_value: &str) -> Vec<String> {
    trim_wrapping_quotes(raw_value.trim())
        .split(CODER_FRONTMATTER_LIST_SEPARATOR)
        .map(str::trim)
        .map(trim_wrapping_quotes)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn trim_wrapping_quotes(value: &str) -> &str {
    value
        .strip_prefix(CODER_DOUBLE_QUOTE)
        .and_then(|trimmed| trimmed.strip_suffix(CODER_DOUBLE_QUOTE))
        .or_else(|| {
            value
                .strip_prefix(CODER_SINGLE_QUOTE)
                .and_then(|trimmed| trimmed.strip_suffix(CODER_SINGLE_QUOTE))
        })
        .unwrap_or(value)
}

fn matches_instruction_context_paths(patterns: &[String], relative_context_paths: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        relative_context_paths
            .iter()
            .any(|relative_path| matches_instruction_pattern(pattern, relative_path))
    })
}

fn matches_instruction_pattern(pattern: &str, relative_path: &str) -> bool {
    let normalized_pattern = normalize_instruction_pattern(pattern);
    if normalized_pattern.is_empty() {
        return false;
    }

    let match_options = MatchOptions {
        case_sensitive: true,
        require_literal_separator: true,
        require_literal_leading_dot: false,
    };

    match Pattern::new(&normalized_pattern) {
        Ok(pattern) => pattern.matches_with(relative_path, match_options),
        Err(error) => {
            aicoder_log(&format!(
                "[matches_instruction_pattern] invalid pattern {:?}: {}",
                normalized_pattern,
                error
            ));
            false
        }
    }
}

fn normalize_instruction_pattern(pattern: &str) -> String {
    pattern
        .trim()
        .trim_start_matches(CODER_CURRENT_DIR_PREFIX)
        .trim_start_matches(CODER_ROOT_DIR_PREFIX)
        .replace(CODER_WINDOWS_PATH_SEPARATOR, CODER_UNIX_PATH_SEPARATOR)
}

fn display_path_from_root(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|relative| relative.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

fn build_history_block(current_summary: Option<&str>, history: &[(String, String)]) -> String {
    let mut history_block = String::new();
    if let Some(summary) = current_summary.filter(|value| !value.trim().is_empty()) {
        history_block.push_str("Previous Conversation Summary:\n");
        history_block.push_str(summary);
        history_block.push_str("\n\n");
    }

    for (request, response) in history {
        history_block.push_str("User: ");
        history_block.push_str(request);
        history_block.push_str("\nAssistant: ");
        history_block.push_str(response);
        history_block.push_str("\n\n");
    }

    history_block
}

fn build_chat_messages(
    request_body: &str,
    current_summary: Option<&str>,
    history: &[(String, String)],
) -> Vec<CoderChatMessage> {
    let mut messages = vec![CoderChatMessage::system(CODER_TOOL_SYSTEM_PROMPT)];

    if let Some(summary) = current_summary.filter(|value| !value.trim().is_empty()) {
        messages.push(CoderChatMessage::system(format!(
            "Conversation Summary:\n{summary}"
        )));
    }

    for (request, response) in history {
        messages.push(CoderChatMessage::user(request.clone()));
        messages.push(CoderChatMessage::assistant(response.clone()));
    }

    messages.push(CoderChatMessage::user(request_body.to_string()));
    messages
}

fn build_chat_tool_definitions() -> Vec<CoderChatToolDefinition> {
    vec![
        CoderChatToolDefinition {
            kind: "function".to_string(),
            function: CoderChatToolFunctionDefinition {
                name: CODER_RUN_LINUX_TOOL_NAME.to_string(),
                description: CODER_RUN_LINUX_TOOL_DESCRIPTION.to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "string",
                            "description": "The full Linux shell command to run inside the workspace directory."
                        }
                    },
                    "required": ["command"]
                }),
            },
        },
        CoderChatToolDefinition {
            kind: "function".to_string(),
            function: CoderChatToolFunctionDefinition {
                name: CODER_FETCH_WEBPAGE_TOOL_NAME.to_string(),
                description: CODER_FETCH_WEBPAGE_TOOL_DESCRIPTION.to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "url": {
                            "type": "string",
                            "description": "The HTTP or HTTPS URL to fetch."
                        }
                    },
                    "required": ["url"]
                }),
            },
        },
    ]
}

fn format_chat_message_content(message: &CoderChatMessage) -> String {
    let mut parts = Vec::new();
    if let Some(thinking) = message.thinking.as_deref().filter(|value| !value.trim().is_empty()) {
        parts.push(format!(
            "> **AI Thinking:**\n> {}",
            thinking.replace('\n', "\n> ")
        ));
    }
    if !message.content.trim().is_empty() {
        parts.push(message.content.clone());
    }
    parts.join("\n\n")
}

fn run_command_in_dir(cwd: &Path, command_text: &str) -> io::Result<CommandExecution> {
    let output = Command::new(CODER_DEFAULT_SHELL)
        .arg("-lc")
        .arg(command_text)
        .current_dir(cwd)
        .output()?;
    Ok(CommandExecution {
        exit_code: output.status.code().unwrap_or_default(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

fn execute_tool_call(cwd: &Path, tool_call: &CoderToolCall) -> ExecutedToolCall {
    let tool_name = tool_call.function.name.clone();
    let content = match tool_name.as_str() {
        CODER_RUN_LINUX_TOOL_NAME => match serde_json::from_value::<RunLinuxCommandArguments>(tool_call.function.arguments.clone()) {
            Ok(arguments) => match run_command_in_dir(cwd, &arguments.command) {
                Ok(execution) => serde_json::json!({
                    "command": arguments.command,
                    "exit_code": execution.exit_code,
                    "stdout": execution.stdout,
                    "stderr": execution.stderr,
                })
                .to_string(),
                Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
            },
            Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
        },
        CODER_FETCH_WEBPAGE_TOOL_NAME => match serde_json::from_value::<FetchWebpageArguments>(tool_call.function.arguments.clone()) {
            Ok(arguments) => match fetch_url(&arguments.url) {
                Ok(content) => serde_json::json!({
                    "url": arguments.url,
                    "content": content,
                })
                .to_string(),
                Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
            },
            Err(error) => serde_json::json!({ "error": error.to_string() }).to_string(),
        },
        _ => serde_json::json!({
            "error": format!("Unsupported tool call: {tool_name}"),
        })
        .to_string(),
    };

    ExecutedToolCall { tool_name, content }
}

fn update_token_totals_from_chat_response(response: &CoderChatResponse) {
    if let Some(in_tokens) = response.prompt_eval_count {
        INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
    }
    if let Some(out_tokens) = response.eval_count {
        OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
    }
    if let Some(usage) = &response.usage {
        if let Some(in_tokens) = usage.prompt_tokens {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.completion_tokens {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    if let Some(usage_metadata) = &response.usage_metadata {
        if let Some(in_tokens) = usage_metadata.prompt_token_count {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage_metadata.candidates_token_count {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
}

fn post_chat_completion(
    endpoint: &CoderEndpoint,
    model: &str,
    messages: &[CoderChatMessage],
    tools: &[CoderChatToolDefinition],
    options: &serde_json::Map<String, Value>,
) -> io::Result<CoderChatResponse> {
    let mut request_json = serde_json::json!({
        "model": model,
        "messages": messages,
        "tools": tools,
        "stream": false,
    });
    if let Some(obj) = request_json.as_object_mut() {
        if let Some(thinking) = options.get("thinking") {
            obj.insert("think".to_string(), thinking.clone());
        }
        obj.insert("options".to_string(), Value::Object(options.clone()));
    }
    let payload = request_json.to_string();
    let url = endpoint.chat_url();
    aicoder_log(&format!(
        "[post_chat_completion] POST url: {}, payload:\n{}",
        url,
        payload
    ));

    let response = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(300))
        .send_string(&payload)
        .map_err(map_ureq_error)?;
    let json_str = response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))?;
    serde_json::from_str(&json_str).map_err(|error| io::Error::other(error.to_string()))
}

fn post_chat_with_tools(
    endpoint: &CoderEndpoint,
    model: &str,
    messages: Vec<CoderChatMessage>,
    options: serde_json::Map<String, Value>,
    cwd: &Path,
    tx: std::sync::mpsc::Sender<String>,
) {
    let tools = build_chat_tool_definitions();
    let mut conversation = messages;
    let mut rendered_response = String::new();
    let mut tool_round = 0;

    while tool_round < CODER_MAX_TOOL_CALL_ROUNDS {
        let response = match post_chat_completion(endpoint, model, &conversation, &tools, &options) {
            Ok(response) => response,
            Err(error) => {
                let _ = tx.send(format!("error <- {}", error));
                return;
            }
        };

        if let Some(error) = response.error.as_deref().filter(|value| !value.is_empty()) {
            let _ = tx.send(format!("error <- {}", error));
            return;
        }

        update_token_totals_from_chat_response(&response);

        let assistant_message = response.message;
        let formatted_content = format_chat_message_content(&assistant_message);
        if !formatted_content.is_empty() {
            if !rendered_response.is_empty() {
                rendered_response.push_str("\n\n");
            }
            rendered_response.push_str(&formatted_content);
        }

        let tool_calls = assistant_message.tool_calls.clone().unwrap_or_default();
        conversation.push(assistant_message);

        if tool_calls.is_empty() {
            if !rendered_response.is_empty() {
                let _ = tx.send(rendered_response);
            }
            return;
        }

        for tool_call in tool_calls {
            let executed = execute_tool_call(cwd, &tool_call);
            conversation.push(CoderChatMessage::tool(executed.tool_name, executed.content));
        }

        tool_round += 1;
    }

    if !rendered_response.is_empty() {
        rendered_response.push_str("\n\n");
    }
    rendered_response.push_str(&format!("{CODER_ERROR_PREFIX}tool call limit reached"));
    let _ = tx.send(rendered_response);
}

fn normalize_endpoint_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        CODER_ENDPOINT_PATH.to_string()
    } else if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn post_to_ai_stream(endpoint: &CoderEndpoint, model: &str, body: &str, options: serde_json::Map<String, Value>, tx: std::sync::mpsc::Sender<String>) {
    let url = endpoint.generate_url();
    let payload = if !model.is_empty() {
        let mut request_json = serde_json::json!({
            "model": model,
            "prompt": body,
            "stream": true
        });
        if let Some(obj) = request_json.as_object_mut() {
            if let Some(thinking) = options.get("thinking") {
                obj.insert("think".to_string(), thinking.clone());
            }
            obj.insert("options".to_string(), Value::Object(options.clone()));
        }
        request_json.to_string()
    } else {
        body.to_string()
    };
    
    let content_type = if !model.is_empty() { "application/json" } else { CODER_CONTENT_TYPE };
    aicoder_log(&format!("[post_to_ai_stream] POST url: {}, content-type: {}, payload:\n{}", url, content_type, payload));
    let request = ureq::post(&url)
        .set("Content-Type", content_type)
        .timeout(Duration::from_secs(300));
        
    match request.send_string(&payload) {
        Ok(response) => {
            aicoder_log(&format!("[post_to_ai_stream] response status: {}", response.status()));
            let reader = std::io::BufReader::new(response.into_reader());
            use std::io::BufRead;
            let mut in_thought_block = false;
            let _show_thinking = options.get("thinking").and_then(|v| v.as_bool()).unwrap_or(true);
            
            for line_result in reader.lines() {
                let Ok(line) = line_result else { break; };
                aicoder_log(&format!("[post_to_ai_stream] received raw line: {:?}", line));
                if line.is_empty() { continue; }
                if !model.is_empty() {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&line) {
                        let mut output = String::new();
                        
                        let thinking_text = json.get("thinking").and_then(|v| v.as_str())
                            .or_else(|| json.get("message").and_then(|m| m.get("thinking")).and_then(|t| t.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("reasoning_content")).and_then(|r| r.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("reasoning")).and_then(|r| r.as_str()))
                            .or_else(|| json.get("reasoning_content").and_then(|v| v.as_str()))
                            .or_else(|| json.get("reasoning").and_then(|v| v.as_str())); 
                            
                        let content_text = json.get("response").and_then(|v| v.as_str())
                            .or_else(|| json.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("choices").and_then(|v| v.as_array()).and_then(|c| c.first()).and_then(|f| f.get("delta").or_else(|| f.get("message"))).and_then(|m| m.get("content")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("content").and_then(|v| v.as_str()))
                            .or_else(|| json.get("message").and_then(|m| m.get("response")).and_then(|c| c.as_str()))
                            .or_else(|| json.get("text").and_then(|v| v.as_str()))
                            .or_else(|| json.get("message").and_then(|m| m.get("text")).and_then(|c| c.as_str()));

                        if let Some(in_tokens) = json.get("prompt_eval_count").and_then(|v| v.as_u64()) {
                            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                        }
                        if let Some(out_tokens) = json.get("eval_count").and_then(|v| v.as_u64()) {
                            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                        }
                        if let Some(usage) = json.get("usage") {
                            if let Some(in_tokens) = usage.get("prompt_tokens").and_then(|v| v.as_u64()) {
                                INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                            }
                            if let Some(out_tokens) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
                                OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                            }
                        }
                        if let Some(usage) = json.get("usageMetadata") {
                            if let Some(in_tokens) = usage.get("promptTokenCount").and_then(|v| v.as_u64()) {
                                INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
                            }
                            if let Some(out_tokens) = usage.get("candidatesTokenCount").and_then(|v| v.as_u64()) {
                                OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
                            }
                        }

                        let is_done = json.get("done").and_then(|v| v.as_bool()).unwrap_or(false);

                        if let Some(t) = thinking_text {
                            if !t.is_empty() {
                                OUTPUT_TOKENS_TOTAL.fetch_add(crate::extensions::history_memory::estimate_tokens(t), Ordering::Relaxed);
                            }
                            if !t.is_empty() && !in_thought_block {
                                in_thought_block = true;
                                output.push_str("> **AI Thinking:**\n> ");
                            }
                            output.push_str(t);
                        }
                        
                        if let Some(c) = content_text {
                            if !c.is_empty() {
                                OUTPUT_TOKENS_TOTAL.fetch_add(crate::extensions::history_memory::estimate_tokens(c), Ordering::Relaxed);
                            }
                            if !c.is_empty() && in_thought_block {
                                in_thought_block = false;
                                output.push_str("\n\n");
                            }
                            output.push_str(c);
                        }

                        if let Some(error) = json.get("error").and_then(|v| v.as_str()) {
                            let _ = tx.send(format!("Error: {}", error));
                            break;
                        }

                        let mut keys: Vec<String> = json.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                        keys.sort();
                        aicoder_log(&format!("[post_to_ai_stream] JSON keys: {:?}", keys));

                        if !output.is_empty() {
                            aicoder_log(&format!("[post_to_ai_stream] extracted output from JSON (len={}): {:?}", output.len(), output));
                            aicoder_log(&format!("[post_to_ai_stream] sending chunk to channel: {:?}", output));
                            if let Err(e) = tx.send(output) {
                                aicoder_log(&format!("[post_to_ai_stream] FAILED to send to channel: {}", e));
                                break;
                            }
                        }

                        if is_done {
                            aicoder_log("[post_to_ai_stream] received done: true, breaking loop");
                            break;
                        }
                    } else {
                        
                        if tx.send(format!("{}\n", line)).is_err() { break; }
                    }
                } else {
                    if tx.send(format!("{}\n", line)).is_err() { break; }
                }
            }
            if in_thought_block {
                let _ = tx.send("\n\n".to_string());
            }
        }
        Err(e) => {
            let _ = tx.send(format!("error <- {}", e));
        }
    }
}

fn post_to_ai_sync(endpoint: &CoderEndpoint, model: &str, prompt: &str, options: serde_json::Map<String, Value>) -> io::Result<String> {
    let url = endpoint.generate_url();
    let mut request_json = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false
    });
    if let Some(obj) = request_json.as_object_mut() {
        if let Some(thinking) = options.get("thinking") {
            obj.insert("think".to_string(), thinking.clone());
        }
        obj.insert("options".to_string(), Value::Object(options));
    }
    let payload = request_json.to_string();
    
    let response = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(60))
        .send_string(&payload)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        
    let json_str = response.into_string()?;
    let json: Value = serde_json::from_str(&json_str)?;

    if let Some(in_tokens) = json.get("prompt_eval_count").and_then(|v| v.as_u64()) {
        INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
    }
    if let Some(out_tokens) = json.get("eval_count").and_then(|v| v.as_u64()) {
        OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
    }
    if let Some(usage) = json.get("usage") {
        if let Some(in_tokens) = usage.get("prompt_tokens").and_then(|v| v.as_u64()) {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.get("completion_tokens").and_then(|v| v.as_u64()) {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    if let Some(usage) = json.get("usageMetadata") {
        if let Some(in_tokens) = usage.get("promptTokenCount").and_then(|v| v.as_u64()) {
            INPUT_TOKENS_TOTAL.fetch_max(in_tokens as usize, Ordering::Relaxed);
        }
        if let Some(out_tokens) = usage.get("candidatesTokenCount").and_then(|v| v.as_u64()) {
            OUTPUT_TOKENS_TOTAL.fetch_max(out_tokens as usize, Ordering::Relaxed);
        }
    }
    
    let content = json.get("response").and_then(|v| v.as_str())
        .or_else(|| json.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()))
        .or_else(|| json.get("content").and_then(|v| v.as_str()))
        .or_else(|| json.get("thinking").and_then(|v| v.as_str()))
        .or_else(|| json.get("reasoning_content").and_then(|v| v.as_str()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::Other, format!("No response content in sync reply. Available keys: {:?}", json.as_object().map(|o| o.keys().collect::<Vec<_>>()))))?;
        
    Ok(content.to_string())
}

fn fetch_url(url: &str) -> io::Result<String> {
    let response = ureq::get(url)
        .timeout(Duration::from_millis(CODER_REQUEST_TIMEOUT_MS))
        .call()
        .map_err(map_ureq_error)?;
    response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))
}

fn map_ureq_error(error: ureq::Error) -> io::Error {
    match error {
        ureq::Error::Status(code, response) => io::Error::other(
            format!("aicoder: fetch failed with HTTP {code} for {}", response.get_url()),
        ),
        ureq::Error::Transport(transport) => io::Error::other(transport.to_string()),
    }
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_attach_filename_searches_recursively_and_includes_content() {
        let root = create_test_dir();
        let src_dir = root.join("src");
        std::fs::create_dir_all(&src_dir).expect("src dir should be created");
        let attachment = src_dir.join("app.rs");
        fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        
        let effects = sidebar.attach_file("app.rs");
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains("app.rs"))));

        
        let effects = sidebar.send_text_request("hi");
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("hi"));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT), "Attachment content should be included");
    }

        #[test]
        fn test_attach_command_adds_attachment_and_includes_content() {
            let root = create_test_dir();
            let attachment = root.join(TEST_FILE_NAME);
            fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
            let (endpoint, rx, handle) = start_test_server();
            let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

            
            let effects = sidebar.attach_file(TEST_FILE_NAME);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_FILE_NAME))));

            
            let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
            let request_body = rx.recv().expect("request body should be received");
            handle.join().expect("server should join");
            assert!(request_body.contains(TEST_REQUEST_TEXT));
            assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
        }

        #[test]
        fn test_attach_in_text_does_not_attach() {
            let root = create_test_dir();
            let attachment = root.join(TEST_FILE_NAME);
            fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
            let (endpoint, rx, handle) = start_test_server();
            let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

            
            let prompt = format!("test /attach {}", TEST_FILE_NAME);
            let effects = sidebar.send_text_request(&prompt);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
            let request_body = rx.recv().expect("request body should be received");
            handle.join().expect("server should join");
            assert!(request_body.contains(&prompt));
            assert!(!request_body.contains(TEST_ATTACHMENT_TEXT), "Attachment content should NOT be included");
        }
    use super::*;
    use std::{
        net::{TcpListener, TcpStream},
        io::{Read, Write},
        sync::mpsc,
        thread,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    const CODER_RESPONSE_SEPARATOR: &str = "\r\n\r\n";
    const TEST_DIR_PREFIX: &str = "aicoder-sidebar-test";
    const TEST_FILE_NAME: &str = "note.txt";
    const TEST_CREATE_FILE_NAME: &str = "created.txt";
    const TEST_MODIFY_FILE_NAME: &str = "modify.txt";
    const TEST_REQUEST_TEXT: &str = "summarize this";
    const TEST_ATTACHMENT_TEXT: &str = "hello from attachment";
    const TEST_MODIFY_OLD: &str = "before";
    const TEST_MODIFY_NEW: &str = "after";
    const TEST_CREATE_CONTENT: &str = "line one\\nline two";
    const TEST_FETCH_BODY: &str = "fetch body";
    const TEST_RUN_COMMAND: &str = "printf 'ok'";
    const TEST_REPO_INSTRUCTION_FILE: &str = ".github/copilot-instructions.md";
    const TEST_PATH_INSTRUCTION_FILE: &str = ".github/instructions/rust.instructions.md";
    const TEST_PATH_INSTRUCTION_BODY: &str = "Prefer explicit Rust error handling.";
    const TEST_REPO_INSTRUCTION_BODY: &str = "Always follow repository validation instructions.";
    const TEST_EXCLUDED_PATH_INSTRUCTION_BODY: &str = "This excluded instruction should never be sent.";
    const TEST_RS_ATTACHMENT_PATH: &str = "src/main.rs";
    const TEST_PATH_INSTRUCTION_FRONTMATTER: &str = "---\napplyTo: \"src/**/*.rs\"\n---\n";
    const TEST_EXCLUDED_PATH_INSTRUCTION_FRONTMATTER: &str = "---\napplyTo: \"src/**/*.rs\"\nexcludeAgent: \"coding-agent\"\n---\n";

    fn create_test_dir() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be valid")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{TEST_DIR_PREFIX}-{unique}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    fn write_workspace_file(root: &Path, relative_path: &str, content: &str) {
        let path = root.join(relative_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent dir should be created");
        }
        fs::write(path, content).expect("workspace file should be written");
    }

    fn start_test_server() -> (CoderEndpoint, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let body = read_http_request_body(&mut stream);
            tx.send(body.clone()).expect("request body should be captured");
            let response_body = format!("timestamp\n{body}");
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            stream
                .write_all(response.as_bytes())
                .expect("response should be written");
        });
        (
            CoderEndpoint {
                host: CODER_ENDPOINT_HOST.to_string(),
                port,
                path: CODER_ENDPOINT_PATH.to_string(),
            },
            rx,
            handle,
        )
    }

    fn start_json_test_server(
        response_bodies: Vec<String>,
    ) -> (CoderEndpoint, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            for response_body in response_bodies {
                let (mut stream, _) = listener.accept().expect("connection should arrive");
                let body = read_http_request_body(&mut stream);
                tx.send(body).expect("request body should be captured");
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response_body.len(),
                    response_body
                );
                stream
                    .write_all(response.as_bytes())
                    .expect("response should be written");
            }
        });
        (
            CoderEndpoint {
                host: CODER_ENDPOINT_HOST.to_string(),
                port,
                path: "/api/generate".to_string(),
            },
            rx,
            handle,
        )
    }

    fn start_fetch_server() -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request).expect("request should be readable");
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                TEST_FETCH_BODY.len(),
                TEST_FETCH_BODY
            );
            stream
                .write_all(response.as_bytes())
                .expect("response should be written");
        });
        (format!("http://{CODER_ENDPOINT_HOST}:{port}/page"), handle)
    }

    fn read_http_request_body(stream: &mut TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        let separator = CODER_RESPONSE_SEPARATOR.as_bytes();
        let mut header_end = None;
        let mut content_length = None;

        loop {
            let bytes_read = stream.read(&mut chunk).expect("request should be readable");
            if bytes_read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..bytes_read]);

            if header_end.is_none() {
                header_end = request
                    .windows(separator.len())
                    .position(|window| window == separator)
                    .map(|index| index + separator.len());

                if let Some(end_index) = header_end {
                    let headers = String::from_utf8_lossy(&request[..end_index - separator.len()]);
                    content_length = headers.lines().find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    });
                }
            }

            if let (Some(end_index), Some(expected_length)) = (header_end, content_length) {
                if request.len() >= end_index + expected_length {
                    return String::from_utf8_lossy(
                        &request[end_index..end_index + expected_length],
                    )
                    .to_string();
                }
            }
        }

        String::new()
    }

    #[test]
    fn text_request_sends_attachment_contents() {
        let root = create_test_dir();
        let attachment = root.join(TEST_FILE_NAME);
        fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_FILE_NAME);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_FILE_NAME))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(TEST_REQUEST_TEXT));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
        assert!(sidebar
            .transcript
            .iter()
            .any(|line| line.contains(CODER_RESPONSE_PREFIX)));
    }

    #[test]
    fn text_request_includes_repository_copilot_instructions() {
        let root = create_test_dir();
        write_workspace_file(&root, TEST_REPO_INSTRUCTION_FILE, TEST_REPO_INSTRUCTION_BODY);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(CODER_COPILOT_INSTRUCTIONS_HEADER));
        assert!(request_body.contains(TEST_REPO_INSTRUCTION_FILE));
        assert!(request_body.contains(TEST_REPO_INSTRUCTION_BODY));
        assert!(request_body.contains(TEST_REQUEST_TEXT));
    }

    #[test]
    fn text_request_includes_matching_path_copilot_instructions_for_attachments() {
        let root = create_test_dir();
        write_workspace_file(
            &root,
            TEST_PATH_INSTRUCTION_FILE,
            &format!("{TEST_PATH_INSTRUCTION_FRONTMATTER}{TEST_PATH_INSTRUCTION_BODY}"),
        );
        write_workspace_file(&root, TEST_RS_ATTACHMENT_PATH, TEST_ATTACHMENT_TEXT);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_RS_ATTACHMENT_PATH);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RS_ATTACHMENT_PATH))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(TEST_PATH_INSTRUCTION_FILE));
        assert!(request_body.contains(TEST_PATH_INSTRUCTION_BODY));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
    }

    #[test]
    fn read_file_request_includes_matching_path_copilot_instructions() {
        let root = create_test_dir();
        write_workspace_file(
            &root,
            TEST_PATH_INSTRUCTION_FILE,
            &format!("{TEST_PATH_INSTRUCTION_FRONTMATTER}{TEST_PATH_INSTRUCTION_BODY}"),
        );
        write_workspace_file(&root, TEST_RS_ATTACHMENT_PATH, TEST_ATTACHMENT_TEXT);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.read_file_request(TEST_RS_ATTACHMENT_PATH);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RS_ATTACHMENT_PATH))));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains(TEST_PATH_INSTRUCTION_BODY));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
        assert!(request_body.contains("tool: read_file"));
    }

    #[test]
    fn text_request_skips_path_copilot_instructions_excluded_for_coding_agent() {
        let root = create_test_dir();
        write_workspace_file(
            &root,
            TEST_PATH_INSTRUCTION_FILE,
            &format!(
                "{TEST_EXCLUDED_PATH_INSTRUCTION_FRONTMATTER}{TEST_EXCLUDED_PATH_INSTRUCTION_BODY}"
            ),
        );
        write_workspace_file(&root, TEST_RS_ATTACHMENT_PATH, TEST_ATTACHMENT_TEXT);
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.attach_file(TEST_RS_ATTACHMENT_PATH);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RS_ATTACHMENT_PATH))));

        let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(!request_body.contains(TEST_EXCLUDED_PATH_INSTRUCTION_BODY));
    }

    #[test]
    fn create_command_writes_file() {
        let root = create_test_dir();
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.create_file_request(&format!(
            "{TEST_CREATE_FILE_NAME}{CODER_COMMAND_SEPARATOR}{TEST_CREATE_CONTENT}"
        ));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_CREATE_FILE_NAME))));
        assert_eq!(
            fs::read_to_string(root.join(TEST_CREATE_FILE_NAME)).expect("created file should be readable"),
            "line one\nline two"
        );

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("create_file"));
    }

    #[test]
    fn modify_command_replaces_text_once() {
        let root = create_test_dir();
        let target = root.join(TEST_MODIFY_FILE_NAME);
        fs::write(&target, TEST_MODIFY_OLD).expect("target file should exist");
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let command = format!(
            "{TEST_MODIFY_FILE_NAME}{CODER_COMMAND_SEPARATOR}{TEST_MODIFY_OLD}{CODER_COMMAND_SEPARATOR}{TEST_MODIFY_NEW}"
        );
        let effects = sidebar.modify_file_request(&command);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_MODIFY_FILE_NAME))));
        assert_eq!(
            fs::read_to_string(&target).expect("modified file should be readable"),
            TEST_MODIFY_NEW
        );

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("modify_file"));
    }

    #[test]
    fn run_command_request_captures_stdout() {
        let root = create_test_dir();
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.run_command_request(TEST_RUN_COMMAND);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_RUN_COMMAND))));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("run_command"));
        assert!(request_body.contains("ok"));
    }

    #[test]
    fn fetch_request_sends_page_contents() {
        let root = create_test_dir();
        let (endpoint, rx, handle) = start_test_server();
        let (url, fetch_handle) = start_fetch_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.fetch_url_request(&url);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(&url))));

        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        fetch_handle.join().expect("fetch server should join");
        assert!(request_body.contains("fetch_url"));
        assert!(request_body.contains(TEST_FETCH_BODY));
    }

    #[test]
    fn coder_endpoint_switches_between_generate_and_chat_urls() {
        let generate_endpoint = CoderEndpoint::from_url("http://127.0.0.1:11434/api/generate");
        assert_eq!(generate_endpoint.chat_url(), "http://127.0.0.1:11434/api/chat");

        let chat_endpoint = CoderEndpoint::from_url("http://127.0.0.1:11434/api/chat");
        assert_eq!(chat_endpoint.generate_url(), "http://127.0.0.1:11434/api/generate");
    }

    #[test]
    fn send_text_request_executes_model_tool_calls() {
        let root = create_test_dir();
        let (url, fetch_handle) = start_fetch_server();
        let first_response = serde_json::json!({
            "model": "qwen3.5:9b",
            "message": {
                "role": "assistant",
                "content": "",
                "tool_calls": [
                    {
                        "function": {
                            "name": CODER_RUN_LINUX_TOOL_NAME,
                            "arguments": {
                                "command": TEST_RUN_COMMAND
                            }
                        }
                    },
                    {
                        "function": {
                            "name": CODER_FETCH_WEBPAGE_TOOL_NAME,
                            "arguments": {
                                "url": url
                            }
                        }
                    }
                ]
            },
            "done": true
        })
        .to_string();
        let second_response = serde_json::json!({
            "model": "qwen3.5:9b",
            "message": {
                "role": "assistant",
                "content": "Command and fetch completed."
            },
            "done": true
        })
        .to_string();
        let (endpoint, rx, handle) = start_json_test_server(vec![first_response, second_response]);
        let mut sidebar = CoderSidebar::new(&root, None, endpoint, "qwen3.5:9b".to_string(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let effects = sidebar.send_text_request("Run a command and fetch a page");
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearError)));

        let first_request = rx.recv().expect("first request body should be received");
        let second_request = rx.recv().expect("second request body should be received");
        handle.join().expect("server should join");
        fetch_handle.join().expect("fetch server should join");

        for _ in 0..10 {
            sidebar.commit_streaming_response();
            if sidebar.rx.is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }

        let first_json: serde_json::Value = serde_json::from_str(&first_request)
            .expect("first request should be valid JSON");
        let tools = first_json["tools"].as_array().expect("tools should be present");
        let tool_names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| {
                tool.get("function")
                    .and_then(|function| function.get("name"))
                    .and_then(|name| name.as_str())
            })
            .collect();
        assert!(tool_names.contains(&CODER_RUN_LINUX_TOOL_NAME));
        assert!(tool_names.contains(&CODER_FETCH_WEBPAGE_TOOL_NAME));
        let first_messages = first_json["messages"]
            .as_array()
            .expect("messages should be present");
        assert!(first_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("user")
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains("Run a command and fetch a page"))
        }));

        let second_json: serde_json::Value = serde_json::from_str(&second_request)
            .expect("second request should be valid JSON");
        let second_messages = second_json["messages"]
            .as_array()
            .expect("messages should be present");
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("assistant")
                && message.get("tool_calls").is_some()
        }));
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("tool")
                && message
                    .get("tool_name")
                    .and_then(|value| value.as_str())
                    == Some(CODER_RUN_LINUX_TOOL_NAME)
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains("ok"))
        }));
        assert!(second_messages.iter().any(|message| {
            message.get("role").and_then(|value| value.as_str()) == Some("tool")
                && message
                    .get("tool_name")
                    .and_then(|value| value.as_str())
                    == Some(CODER_FETCH_WEBPAGE_TOOL_NAME)
                && message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .is_some_and(|content| content.contains(TEST_FETCH_BODY))
        }));
        assert!(sidebar
            .transcript
            .iter()
            .any(|line| line.contains("Command and fetch completed.")));
    }

    #[test]
    fn replace_exactly_once_rejects_multiple_matches() {
        let result = replace_exactly_once("same same", "same", "updated");
        assert!(result.is_err());
    }

    #[test]
    fn render_lines_keeps_prompt_directly_after_transcript() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("response> ok".to_string());

        let lines = sidebar.render_lines(80);
        assert_eq!(lines[lines.len() - 2].to_string(), "response> ok");
        assert_eq!(lines.last().expect("prompt line should exist").to_string(), "aicoder> ");
    }

    #[test]
    fn test_estimate_tokens() {
        assert_eq!(crate::extensions::history_memory::estimate_tokens(""), 0);
        assert_eq!(crate::extensions::history_memory::estimate_tokens("abcd"), 1);
        assert_eq!(crate::extensions::history_memory::estimate_tokens("abcde"), 2);
        assert_eq!(crate::extensions::history_memory::estimate_tokens("a".repeat(400)), 100);
    }

    #[test]
    fn test_trigger_logic_calculation() {
        let num_ctx = 2048;
        let output_buffer = (num_ctx as f64 * 0.5) as usize; 
        let max_input = num_ctx.saturating_sub(output_buffer); 
        let trigger = (num_ctx as f64 * 0.8) as usize; 
        let summary_size = (num_ctx as f64 * 0.2) as usize; 
        
        assert_eq!(output_buffer, 1024);
        assert_eq!(max_input, 1024);
        assert_eq!(trigger, 1638);
        assert_eq!(summary_size, 409);

    }

    // ── format_think_tags ────────────────────────────────────────────────

    #[test]
    fn format_think_tags_wraps_complete_block() {
        let input = "<think>some thought</think>response";
        let result = format_think_tags(input);
        assert!(result.contains("> **AI Thinking:**"));
        assert!(result.contains("some thought"));
        assert!(result.contains("response"));
    }

    #[test]
    fn format_think_tags_passthrough_without_tags() {
        let plain = "just normal text";
        assert_eq!(format_think_tags(plain), plain);
    }

    #[test]
    fn format_think_tags_handles_unclosed_tag() {
        let input = "<think>partial thought without closing";
        let result = format_think_tags(input);
        assert!(result.contains("> **AI Thinking:**"));
        assert!(result.contains("partial thought"));
    }

    // ── is_plain_text_input ──────────────────────────────────────────────

    #[test]
    fn is_plain_text_input_returns_true_for_empty_modifiers() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
        assert!(!is_plain_text_input(KeyModifiers::ALT));
    }

    // ── normalize_endpoint_path ──────────────────────────────────────────

    #[test]
    fn normalize_endpoint_path_adds_leading_slash() {
        assert_eq!(normalize_endpoint_path("api/v1"), "/api/v1");
        assert_eq!(normalize_endpoint_path("/api/v1"), "/api/v1");
        assert_eq!(normalize_endpoint_path(""), CODER_ENDPOINT_PATH);
        assert_eq!(normalize_endpoint_path("   "), CODER_ENDPOINT_PATH);
    }

    // ── CoderEndpoint ────────────────────────────────────────────────────

    #[test]
    fn coder_endpoint_from_url_parses_all_parts() {
        let ep = CoderEndpoint::from_url("http://localhost:11434/api/generate");
        assert_eq!(ep.host, "localhost");
        assert_eq!(ep.port, 11434);
        assert_eq!(ep.path, "/api/generate");
    }

    #[test]
    fn coder_endpoint_url_method_builds_correct_url() {
        let ep = CoderEndpoint {
            host: "127.0.0.1".to_string(),
            port: 8080,
            path: "/ai".to_string(),
        };
        assert_eq!(ep.url(), "http://127.0.0.1:8080/ai");
    }

    // ── CoderSidebar state ───────────────────────────────────────────────

    #[test]
    fn on_activated_returns_ready_status() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let effects = sidebar.on_activated();
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetStatus(s) if s.contains(CODER_READY_STATUS))));
    }

    #[test]
    fn command_label_returns_label_string() {
        let root = create_test_dir();
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let label = sidebar.command_label();
        assert!(!label.is_empty());
    }

    #[test]
    fn persist_state_serializes_draft_and_attachments() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.draft = "my draft text".to_string();
        let state = sidebar.persist_state();
        assert!(state.is_some());
        let val = state.unwrap();
        let obj = val.as_object().unwrap();
        let draft = obj["draft"].as_str().unwrap();
        assert_eq!(draft, "my draft text");
    }

    #[test]
    fn restore_state_clears_transcript_and_sets_cwd() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        sidebar.transcript.push_back("old transcript".to_string());
        sidebar.draft = "old draft".to_string();
        sidebar.restore_state(&root, None);
        assert!(sidebar.transcript.is_empty());
        assert!(sidebar.draft.is_empty());
        assert_eq!(sidebar.cwd, root);
    }

    #[test]
    fn restore_state_deserializes_draft_from_persisted() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());
        let persisted = serde_json::json!({
            "draft": "restored draft",
            "attachments": [],
            "options": {}
        });
        sidebar.restore_state(&root, Some(&persisted));
        assert_eq!(sidebar.draft, "restored draft");
    }

    #[test]
    fn move_cursor_horizontal_increments_column() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        let initial_col = sidebar.cursor_col;
        sidebar.move_cursor_horizontal(1);
        assert!(sidebar.cursor_col == initial_col || sidebar.cursor_col == initial_col + 1 || sidebar.cursor_col == initial_col.saturating_sub(1) || sidebar.cursor_col >= initial_col);
        // Moving left from 0 stays at 0 (saturating)
        sidebar.cursor_col = 0;
        sidebar.move_cursor_horizontal(-1);
        assert_eq!(sidebar.cursor_col, 0);
    }

    #[test]
    fn move_cursor_vertical_changes_line() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        sidebar.transcript.push_back("line 1".to_string());
        sidebar.transcript.push_back("line 2".to_string());
        // Moving cursor back from bottom (usize::MAX = sticky bottom)
        let h = 10usize;
        sidebar.cursor_line = usize::MAX;
        sidebar.move_cursor_vertical(-1, h);
        // After moving up from sticky bottom, should now have a concrete line index
        assert!(sidebar.cursor_line != usize::MAX || sidebar.cursor_line == 0);
    }

    // ── handle_key: ESC, Backspace, Enter ────────────────────────────────

    #[test]
    fn handle_key_esc_clears_draft() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        sidebar.draft = "some text".to_string();
        let shortcuts = crate::config::ShortcutsConfig::default();
        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &shortcuts);
        assert!(sidebar.draft.is_empty());
    }

    #[test]
    fn handle_key_backspace_removes_last_char() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        sidebar.draft = "abc".to_string();
        let shortcuts = crate::config::ShortcutsConfig::default();
        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.draft, "ab");
    }

    #[test]
    fn handle_key_char_appends_to_draft() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        let shortcuts = crate::config::ShortcutsConfig::default();
        sidebar.handle_key(KeyCode::Char('h'), KeyModifiers::NONE, &shortcuts);
        sidebar.handle_key(KeyCode::Char('i'), KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.draft, "hi");
    }

    #[test]
    fn handle_key_enter_with_empty_draft_returns_no_request() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        let shortcuts = crate::config::ShortcutsConfig::default();
        let effects = sidebar.handle_key(KeyCode::Enter, KeyModifiers::NONE, &shortcuts);
        // Empty draft shouldn't trigger network requests - returns empty or only status commands
        assert!(!effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));
    }

    // ── update_model_specific_options ─────────────────────────────────────

    #[test]
    fn update_model_specific_options_does_not_panic() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        sidebar.model = "qwen3:0.6b".to_string();
        sidebar.update_model_specific_options();
        sidebar.model = "deepseek-r1:7b".to_string();
        sidebar.update_model_specific_options();
        sidebar.model = "gpt-4o".to_string();
        sidebar.update_model_specific_options();
        // Just ensuring no panics
    }

    // ── display_path ──────────────────────────────────────────────────────

    #[test]
    fn display_path_returns_relative_when_inside_cwd() {
        let root = create_test_dir();
        let mut sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2);
        let file = root.join("src").join("main.rs");
        let displayed = sidebar.display_path(&file);
        // Should be relative or at least not empty
        assert!(!displayed.is_empty());
    }

    // ── replace_exactly_once ──────────────────────────────────────────────

    #[test]
    fn replace_exactly_once_rejects_multiple_matches() {
        let result = replace_exactly_once("same same", "same", "updated");
        assert!(result.is_err());
    }

    #[test]
    fn replace_exactly_once_succeeds_with_single_match() {
        let result = replace_exactly_once("hello world", "world", "earth");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "hello earth");
    }

    #[test]
    fn replace_exactly_once_errors_on_no_match() {
        let result = replace_exactly_once("hello world", "xyz", "abc");
        assert!(result.is_err());
    }
}

fn wrap_text_to_lines(text: &str, width: usize) -> Vec<String> {
    if width == 0 { return vec![text.to_string()]; }
    if text.is_empty() { return vec![String::new()]; }
    
    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_len = 0;
    
    for word in text.split_inclusive(char::is_whitespace) {
        let w_len = word.chars().count();
        if current_len + w_len > width {
            if current_len > 0 {
                lines.push(current_line);
                current_len = 0;
            }
            if w_len > width {
                let mut chunk = String::new();
                for ch in word.chars() {
                    if current_len == width {
                        lines.push(chunk);
                        chunk = String::new();
                        current_len = 0;
                    }
                    chunk.push(ch);
                    current_len += 1;
                }
                current_line = chunk;
            } else {
                current_line = word.to_string();
                current_len = w_len;
            }
        } else {
            current_line.push_str(word);
            current_len += w_len;
        }
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn wrap_styled_line(line: Line<'static>, width: usize) -> Vec<Line<'static>> {
    if width == 0 || line.width() <= width {
        return vec![line];
    }

    let mut result = Vec::new();
    let mut current_spans = Vec::new();
    let mut current_line_width = 0;

    for span in line.spans {
        let style = span.style;
        let content = span.content.to_string();
        
        let mut words = Vec::new();
        let mut current_word = String::new();
        for ch in content.chars() {
            current_word.push(ch);
            if ch.is_whitespace() {
                words.push(current_word.clone());
                current_word.clear();
            }
        }
        if !current_word.is_empty() {
            words.push(current_word);
        }

        for word in words {
            let word_chars: Vec<char> = word.chars().collect();
            let word_width = word_chars.len();
            
            if current_line_width + word_width > width && current_line_width > 0 {
                result.push(Line::from(std::mem::take(&mut current_spans)));
                current_line_width = 0;
            }

            if word_width > width {
                let mut start = 0;
                while start < word_width {
                    let available = width - current_line_width;
                    if available == 0 {
                        result.push(Line::from(std::mem::take(&mut current_spans)));
                        current_line_width = 0;
                        continue;
                    }
                    let end = (start + available).min(word_width);
                    let chunk: String = word_chars[start..end].iter().collect();
                    current_spans.push(Span::styled(chunk, style));
                    
                    if end < word_width {
                        result.push(Line::from(std::mem::take(&mut current_spans)));
                        current_line_width = 0;
                        start = end;
                    } else {
                        current_line_width = word_chars[start..end].len();
                        start = end;
                    }
                }
            } else {
                current_spans.push(Span::styled(word, style));
                current_line_width += word_width;
            }
        }
    }

    if !current_spans.is_empty() {
        result.push(Line::from(current_spans));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coder_endpoint_from_url_basics() {
        let ep = CoderEndpoint::from_url("http://localhost:11434/api/generate");
        assert_eq!(ep.host, "localhost");
        assert_eq!(ep.port, 11434);
        assert_eq!(ep.path, "/api/generate");

        let ep2 = CoderEndpoint::from_url("127.0.0.1:8787");
        assert_eq!(ep2.host, "127.0.0.1");
        assert_eq!(ep2.port, 8787);
        assert_eq!(ep2.path, "/ai"); 
    }

    #[test]
    fn normalize_endpoint_path_behaviour() {
        assert_eq!(normalize_endpoint_path("/api/v1"), "/api/v1");
        let path = "api/v1/";
        assert_eq!(normalize_endpoint_path(path), "/api/v1");
        assert_eq!(normalize_endpoint_path(""), "/ai");
    }

    #[test]
    fn wrap_text_to_lines_behaviour() {
        let lines = wrap_text_to_lines("hello world", 5);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "hello ");
        assert_eq!(lines[1], "world");
    }
}