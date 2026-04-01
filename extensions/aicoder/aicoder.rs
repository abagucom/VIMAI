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
const CODER_EMPTY_LINE: &str = "";
const CODER_EMPTY_TRANSCRIPT: &str = "Send a prompt or attach files with @. Tool-capable models can call shell and web tools automatically.";
const CODER_ATTACHMENT_HEADER: &str = "attachments:";
const CODER_COMMANDS_HINT: &str = "Attach: @ browse files | Auto tools: shell, web";
const CODER_HELP_HINT: &str = "Text input goes directly to the AI. Tool-capable models can call shell and web tools automatically. Use Up/Down and Enter to navigate and toggle sections.";
const CODER_MODEL_SWITCHED_PREFIX: &str = "aicoder: model switched to ";
const CODER_REQUEST_PREFIX: &str = "request> ";
const CODER_RESPONSE_PREFIX: &str = "response> ";
const CODER_TOOL_PREFIX: &str = "tool> ";
const CODER_HELP_PREFIX: &str = "aicoder: ";
const CODER_ERROR_PREFIX: &str = "aicoder: ";
const CODER_TEXT_ATTACHMENTS_HEADER: &str = "attachments:";
const CODER_ATTACHED_STATUS_PREFIX: &str = "aicoder: attached ";
const CODER_READY_STATUS: &str = "aicoder: ready";
const CODER_PARENT_DIR_ERROR: &str = "aicoder: parent directory traversal is not allowed";
const CODER_OUTSIDE_WORKSPACE_ERROR: &str = "aicoder: path must stay inside the workspace";
const CODER_ATTACH_ERROR: &str = "aicoder: failed to attach path";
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

include!("aicoder_sidebar_actions.rs");
include!("aicoder_instruction_context.rs");
include!("aicoder_transport_and_navigation.rs");
include!("aicoder_attachment_picker_and_rendering.rs");
include!("aicoder_sidebar_rendering.rs");
include!("aicoder_keyboard_controls.rs");
include!("aicoder_mouse_controls.rs");

impl CoderSidebar {
    aicoder_sidebar_actions!();
    aicoder_instruction_context!();
    aicoder_transport_and_navigation!();
    aicoder_attachment_picker_and_rendering!();
}

impl SidebarExtension for CoderSidebar {
    aicoder_sidebar_rendering!();
    aicoder_keyboard_controls!();
    aicoder_mouse_controls!();
    aicoder_sidebar_state!();
}

include!("aicoder_prompt_and_tools.rs");
include!("aicoder_network_client.rs");

#[cfg(test)]
mod tests {
    include!("aicoder_attachment_tests.rs");
    include!("aicoder_request_flow_tests.rs");
    include!("aicoder_sidebar_behavior_tests.rs");
}

include!("aicoder_text_wrapping.rs");
