use std::{
    any::Any,
    collections::{BTreeSet, HashMap, VecDeque},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};
#[cfg(unix)]
pub use std::os::unix::fs::PermissionsExt;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::Rect,
    prelude::Position,
    style::{Color, Style},
    text::{Line, Span},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use super::{
    contains_point, cursor_position_in_area,
    SidebarCommand, SidebarExtension,
};
use crate::config::ShortcutBindings;
pub const EXPLORER_SIDEBAR_EXTENSION_ID: &str = "explorer";
pub const SIDEBAR_NAV_ORDER: usize = 0;
pub const MAX_EXPLORER_ITEMS: usize = 5000;
pub const EXPLORER_CREATE_PROMPT_PREFIX: &str = "new ";
pub const EXPLORER_CREATE_PROMPT_SEPARATOR: &str = ": ";
pub const EXPLORER_CREATE_PROMPT_SUFFIX: &str = "_ (Enter create, Esc cancel)";
pub const EXPLORER_CREATE_PROMPT_ROW: usize = 1;
pub const EXPLORER_CONFIRM_PROMPT_PREFIX: &str = "confirm> ";
pub const EXPLORER_CONFIRM_PROMPT_SUFFIX: &str = " (Enter/y confirm, n/Esc cancel)";
pub const EXPLORER_GIT_BINARY: &str = "git";
pub const EXPLORER_GIT_REPO_ROOT_ARGS: [&str; 2] = ["rev-parse", "--show-toplevel"];
pub const EXPLORER_GIT_STATUS_ARGS: [&str; 3] = ["status", "--porcelain=1", "--untracked-files=all"];
pub const EXPLORER_GIT_BRANCH_PREFIX: &str = "## ";
pub const EXPLORER_GIT_RENAME_SEPARATOR: &str = " -> ";
pub const EXPLORER_GIT_STAGED_MARKER: &str = "A";
pub const EXPLORER_GIT_MODIFIED_MARKER: &str = "*";
pub const EXPLORER_GIT_UNTRACKED_MARKER: &str = "U";
pub const EXPLORER_GIT_EMPTY_MARKER: &str = " ";
pub const EXPLORER_OPEN_EDITORS_SECTION_LABEL: &str = "OPEN EDITORS";
pub const EXPLORER_TREE_SECTION_LABEL: &str = "Trees";
pub const EXPLORER_GIT_ACTIONS_TOGGLE_LABEL: &str = "+ (Git)";
pub const EXPLORER_STAGE_ALL_AND_COMMIT_LABEL: &str = "[Stage All & Commit]";
pub const EXPLORER_UNDO_LAST_COMMIT_LABEL: &str = "[Undo Last Commit]";
pub const EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL: &str = "[Undo Last Commit & Unstage Changes]";
pub const EXPLORER_UNDO_LAST_COMMIT_HARD_LABEL: &str = "[Undo Last Commit & Discard Changes]";
pub const EXPLORER_REVERT_TO_LAST_COMMIT_LABEL: &str = "[Discard Uncommitted Changes]";
pub const EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL: &str = "[Fetch & Merge Main/Master]";
pub const EXPLORER_AI_PROCESSING_LABEL: &str = "AI is processing...";
pub const EXPLORER_UNDO_LAST_COMMIT_PROCESSING_LABEL: &str = "Undoing last commit...";
pub const EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_PROCESSING_LABEL: &str = "Undoing last commit and unstaging changes...";
pub const EXPLORER_UNDO_LAST_COMMIT_HARD_PROCESSING_LABEL: &str = "Undoing last commit and discarding changes...";
pub const EXPLORER_REVERT_TO_LAST_COMMIT_PROCESSING_LABEL: &str = "Discarding uncommitted changes...";
pub const EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_PROCESSING_LABEL: &str = "Fetching and merging main/master...";
pub const EXPLORER_AI_REQUEST_PREFIX: &str = "request> ";
pub const EXPLORER_AI_RESPONSE_PREFIX: &str = "response> ";
pub const EXPLORER_AI_INFO_PREFIX: &str = "info> ";
pub const EXPLORER_AI_ERROR_PREFIX: &str = "error> ";
pub const EXPLORER_AI_LOG_LIMIT: usize = 0;
pub const EXPLORER_BACKGROUND_ACTION_ALREADY_RUNNING_STATUS: &str = "explorer: a background git action is already running";
pub const EXPLORER_AI_COMMIT_STARTED_STATUS: &str = "explorer: AI commit started in background";
pub const EXPLORER_UNDO_LAST_COMMIT_STARTED_STATUS: &str = "explorer: undo last commit started in background";
pub const EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_STARTED_STATUS: &str = "explorer: undo last commit and unstage changes started in background";
pub const EXPLORER_UNDO_LAST_COMMIT_HARD_STARTED_STATUS: &str = "explorer: undo last commit and discard changes started in background";
pub const EXPLORER_REVERT_TO_LAST_COMMIT_STARTED_STATUS: &str = "explorer: discard uncommitted changes started in background";
pub const EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_STARTED_STATUS: &str = "explorer: fetch and merge main/master started in background";
pub const EXPLORER_AI_COMMIT_WORKER_DISCONNECTED_ERROR: &str = "explorer: background AI commit worker disconnected";
pub const EXPLORER_AI_REQUEST_HEADERS_LABEL: &str = "headers:";
pub const EXPLORER_AI_REQUEST_PAYLOAD_LABEL: &str = "payload:";
pub const EXPLORER_AI_REQUEST_PROMPT_LABEL: &str = "prompt:";
pub const EXPLORER_AI_RESPONSE_BODY_LABEL: &str = "body:";
pub const EXPLORER_AI_RESPONSE_MESSAGE_LABEL: &str = "message:";
pub const EXPLORER_AI_COMMIT_HASH_LABEL: &str = "commit hash=";
pub const EXPLORER_AI_STAGE_COMMAND_LABEL: &str = "git add --all";
pub const EXPLORER_AI_DIFF_COMMAND_LABEL: &str = "git diff --cached --no-ext-diff";
pub const EXPLORER_AI_COMMIT_COMMAND_LABEL: &str = "git commit -m";
pub const EXPLORER_GIT_UNDO_LAST_COMMIT_COMMAND_LABEL: &str = "git reset --soft HEAD~1";
pub const EXPLORER_GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_COMMAND_LABEL: &str = "git reset --mixed HEAD~1";
pub const EXPLORER_GIT_UNDO_LAST_COMMIT_HARD_COMMAND_LABEL: &str = "git reset --hard HEAD~1";
pub const EXPLORER_GIT_REVERT_TO_LAST_COMMIT_COMMAND_LABEL: &str = "git reset --hard HEAD";
pub const EXPLORER_GIT_CLEAN_COMMAND_LABEL: &str = "git clean -fd";
pub const EXPLORER_GIT_FETCH_COMMAND_LABEL: &str = "git fetch";
pub const EXPLORER_GIT_MERGE_FETCH_HEAD_COMMAND_LABEL: &str = "git merge --no-edit FETCH_HEAD";
pub const EXPLORER_OLLAMA_CONTENT_TYPE: &str = "application/json";
pub const EXPLORER_OLLAMA_RESPONSE_KEY: &str = "response";
pub const EXPLORER_OLLAMA_MESSAGE_KEY: &str = "message";
pub const EXPLORER_OLLAMA_CONTENT_KEY: &str = "content";
pub const EXPLORER_OLLAMA_THINK_KEY: &str = "think";
pub const EXPLORER_OLLAMA_THINKING_KEY: &str = "thinking";
pub const EXPLORER_OLLAMA_REASONING_KEY: &str = "reasoning_content";
pub const EXPLORER_OLLAMA_MODEL_KEY: &str = "model";
pub const EXPLORER_OLLAMA_PROMPT_KEY: &str = "prompt";
pub const EXPLORER_OLLAMA_STREAM_KEY: &str = "stream";
pub const EXPLORER_OLLAMA_CHAT_SEGMENT: &str = "chat";
pub const EXPLORER_OLLAMA_GENERATE_SEGMENT: &str = "generate";
pub const EXPLORER_AI_COMMIT_TIMEOUT_SECS: u64 = 300;
pub const EXPLORER_AI_COMMIT_PROMPT: &str = "Write a single concise git commit subject in imperative mood, maximum 72 characters, summarizing the staged diff below. Reply with only the commit subject. Do not use quotes, bullets, code fences, or extra commentary.";
pub const EXPLORER_AI_COMMIT_PREFIX: &str = "commit message:";
pub const EXPLORER_NO_GIT_REPOSITORY_ERROR: &str = "explorer: no git repository detected for current trees";
pub const EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR: &str = "explorer: no git repository detected for selected tree";
pub const EXPLORER_NO_CHANGES_STATUS: &str = "explorer: no changes to commit";
pub const EXPLORER_AI_COMMIT_CONFIG_ERROR: &str = "explorer: Ollama endpoint or model is not configured";
pub const EXPLORER_AI_COMMIT_EMPTY_MESSAGE_ERROR: &str = "explorer: Ollama returned an empty commit message";
pub const EXPLORER_COMMIT_SUCCESS_PREFIX: &str = "explorer: committed ";
pub const EXPLORER_GIT_NO_COMMITS_ERROR: &str = "explorer: repository has no commits";
pub const EXPLORER_GIT_UNDO_INITIAL_COMMIT_ERROR: &str = "explorer: cannot undo the initial commit";
pub const EXPLORER_GIT_NO_REMOTE_ERROR: &str = "explorer: no git remote configured";
pub const EXPLORER_GIT_MAIN_OR_MASTER_MISSING_ERROR: &str = "explorer: neither remote main nor master branch exists";
pub const EXPLORER_SPINNER_FRAMES: [char; 4] = ['|', '/', '-', '\\'];
pub const EXPLORER_GIT_ADD_ALL_ARGS: [&str; 2] = ["add", "--all"];
pub const EXPLORER_GIT_DIFF_CACHED_ARGS: [&str; 3] = ["diff", "--cached", "--no-ext-diff"];
pub const EXPLORER_GIT_HEAD_REV_ARGS: [&str; 2] = ["rev-parse", "HEAD"];
pub const EXPLORER_GIT_FETCH_HEAD_REV_ARGS: [&str; 2] = ["rev-parse", "FETCH_HEAD"];
pub const EXPLORER_GIT_REMOTE_ARGS: [&str; 1] = ["remote"];
pub const EXPLORER_GIT_BRANCH_SHOW_CURRENT_ARGS: [&str; 2] = ["branch", "--show-current"];
pub const EXPLORER_GIT_COMMIT_COUNT_ARGS: [&str; 3] = ["rev-list", "--count", "HEAD"];
pub const EXPLORER_GIT_MAIN_BRANCH: &str = "main";
pub const EXPLORER_GIT_MASTER_BRANCH: &str = "master";
#[derive(Clone, Debug)]
struct ExplorerItem {
    is_dir: bool,
    name: String,
    path: PathBuf,
}
#[derive(Clone, Debug)]
enum ExplorerEntryKind {
    Section { label: String },
    Spacer,
    OpenEditor { path: PathBuf, name: String },
    Directory { item: ExplorerItem, depth: usize, root_index: usize },
    File { item: ExplorerItem, depth: usize, root_index: usize },
    GitActionsToggle { root_index: usize },
    AddRoot { root_index: usize },
    RemoveRoot { root_index: usize },
    StageAllAndCommit { root_index: usize },
    UndoLastCommit { root_index: usize },
    UndoLastCommitAndUnstageAll { root_index: usize },
    UndoLastCommitHard { root_index: usize },
    RevertToLastCommit { root_index: usize },
    FetchAndMergeMainOrMaster { root_index: usize },
}
#[derive(Clone, Debug)]
struct ExplorerEntry {
    kind: ExplorerEntryKind,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExplorerCreateMode {
    Directory,
    File,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExplorerConfirmationAction {
    UndoLastCommit,
    UndoLastCommitAndUnstageAll,
    UndoLastCommitHard,
    RevertToLastCommit,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ExplorerConfirmationState {
    action: ExplorerConfirmationAction,
    root_index: usize,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExplorerUndoLastCommitMode {
    Soft,
    Mixed,
    Hard,
}
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ExplorerConfig {
    pub commands: ExplorerCommandsConfig,
    pub shortcuts: ExplorerShortcutsConfig,
    pub ai_commit: ExplorerAiCommitConfig,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ExplorerCommandsConfig {
    #[serde(default = "default_walk")]
    pub walk: Vec<String>,
    #[serde(default = "default_create_dir")]
    pub create_dir: Vec<String>,
    #[serde(default = "default_create_file")]
    pub create_file: Vec<String>,
    #[serde(default = "default_realpath")]
    pub realpath: Vec<String>,
    #[serde(default = "default_item_type")]
    pub item_type: Vec<String>,
}
fn default_walk() -> Vec<String> { vec!["ls -a -tr -F".to_string(), "grep -v '^\\.\\.\\?/$'".to_string()] }
fn default_create_dir() -> Vec<String> { vec!["mkdir -p".to_string()] }
fn default_create_file() -> Vec<String> { vec!["touch".to_string()] }
fn default_realpath() -> Vec<String> { vec!["realpath".to_string()] }
fn default_item_type() -> Vec<String> { vec!["test -d \"$ITEM\" && echo dir || echo file".to_string()] }
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ExplorerShortcutsConfig {
    pub tree_up: ShortcutBindings,
    pub tree_down: ShortcutBindings,
    pub tree_open: ShortcutBindings,
    pub tree_toggle: ShortcutBindings,
    pub tree_parent: ShortcutBindings,
    pub tree_create_dir_prefix: ShortcutBindings,
    pub tree_create_dir: ShortcutBindings,
    pub tree_create_file: ShortcutBindings,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ExplorerAiCommitConfig {
    pub endpoint: String,
    pub model: String,
    #[serde(default = "default_explorer_ai_commit_use_thinking_model")]
    pub use_thinking_model: bool,
    #[serde(default = "default_explorer_ai_commit_timeout_secs")]
    pub timeout_secs: u64,
}
fn default_explorer_ai_commit_use_thinking_model() -> bool { false }
fn default_explorer_ai_commit_timeout_secs() -> u64 { EXPLORER_AI_COMMIT_TIMEOUT_SECS }

impl Default for ExplorerAiCommitConfig {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            model: String::new(),
            use_thinking_model: default_explorer_ai_commit_use_thinking_model(),
            timeout_secs: default_explorer_ai_commit_timeout_secs(),
        }
    }
}

impl Default for ExplorerCommandsConfig {
    fn default() -> Self {
        Self {
            walk: default_walk(),
            create_dir: default_create_dir(),
            create_file: default_create_file(),
            realpath: default_realpath(),
            item_type: default_item_type(),
        }
    }
}

impl Default for ExplorerShortcutsConfig {
    fn default() -> Self {
        Self {
            tree_up: ShortcutBindings::new(&["k", "up"]),
            tree_down: ShortcutBindings::new(&["j", "down"]),
            tree_open: ShortcutBindings::new(&["l"]),
            tree_toggle: ShortcutBindings::new(&[" "]),
            tree_parent: ShortcutBindings::new(&["esc", "left", "backspace"]),
            tree_create_dir_prefix: ShortcutBindings::new(&["n"]),
            tree_create_dir: ShortcutBindings::new(&["d"]),
            tree_create_file: ShortcutBindings::new(&["f"]),
        }
    }
}
impl ExplorerConfig {
    pub fn expand_placeholders(&mut self, base: &str) {
        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }
        fn expand(bindings: &mut ShortcutBindings, base: &str) {
            for s in bindings.0.iter_mut() {
                *s = s.replace("${base_shortcut}", base);
            }
        }
        expand(&mut self.shortcuts.tree_up, base);
        expand(&mut self.shortcuts.tree_down, base);
        expand(&mut self.shortcuts.tree_open, base);
        expand(&mut self.shortcuts.tree_toggle, base);
        expand(&mut self.shortcuts.tree_parent, base);
        expand(&mut self.shortcuts.tree_create_dir_prefix, base);
        expand(&mut self.shortcuts.tree_create_dir, base);
        expand(&mut self.shortcuts.tree_create_file, base);
    }
    pub fn apply_ai_commit_defaults(&mut self, aicoder: &crate::config::AicoderConfig) {
        if self.ai_commit.endpoint.trim().is_empty() {
            self.ai_commit.endpoint = aicoder.endpoint.clone();
        }
        if self.ai_commit.timeout_secs == 0 {
            self.ai_commit.timeout_secs = default_explorer_ai_commit_timeout_secs();
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct PersistedExplorerState {
    #[serde(default)]
    roots: Vec<String>,
    root: String,
    #[serde(default)]
    expanded: BTreeSet<String>,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct ExplorerGitStatus {
    staged: bool,
    modified: bool,
    untracked: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExplorerAiCommitLogKind {
    Request,
    Response,
    Info,
    Error,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ExplorerAiCommitLogEntry {
    kind: ExplorerAiCommitLogKind,
    message: String,
}
#[derive(Debug)]
enum ExplorerAiCommitEvent {
    Log(ExplorerAiCommitLogEntry),
    Finished(Result<String, String>),
}

#[derive(Debug)]
enum ExplorerRefreshEvent {
    Refreshed {
        request_id: u64,
        entries: Vec<ExplorerEntry>,
        git_statuses: HashMap<PathBuf, ExplorerGitStatus>,
    },
}

struct ExplorerSidebar {
    config: ExplorerConfig,
    roots: Vec<PathBuf>,
    open_files: Vec<PathBuf>,
    cached_entries: Vec<ExplorerEntry>,
    git_statuses: HashMap<PathBuf, ExplorerGitStatus>,
    ai_commit_rx: Option<Receiver<ExplorerAiCommitEvent>>,
    refresh_tx: Sender<ExplorerRefreshEvent>,
    refresh_rx: Receiver<ExplorerRefreshEvent>,
    next_refresh_id: u64,
    active_refresh_id: u64,
    refresh_in_progress: bool,
    ai_commit_logs: VecDeque<ExplorerAiCommitLogEntry>,
    ai_commit_in_progress: bool,
    background_action_label: String,
    spinner_frame: usize,
    action_root_index: usize,
    selected: usize,
    scroll: usize,
    expanded: BTreeSet<PathBuf>,
    expanded_git_actions: BTreeSet<usize>,
    confirmation: Option<ExplorerConfirmationState>,
    create_mode: Option<ExplorerCreateMode>,
    create_name: String,
    new_prefix_pending: bool,
}
fn explorer_log(message: &str) {
    crate::extensions::extension_log(EXPLORER_SIDEBAR_EXTENSION_ID, message);
}
pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let mut explorer_config: ExplorerConfig = config.get_extension_config(EXPLORER_SIDEBAR_EXTENSION_ID);
    explorer_config.expand_placeholders(&config.shortcuts.base_shortcut);
    explorer_config.apply_ai_commit_defaults(&config.aicoder);
    let s = ExplorerSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(EXPLORER_SIDEBAR_EXTENSION_ID),
        explorer_config,
    );
    crate::extensions::extension_log(EXPLORER_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

include!("explorer_sidebar_impl.rs");
include!("explorer_sidebar_trait.rs");
include!("explorer_helpers.rs");

#[cfg(test)]
mod tests {
    include!("explorer_tree_actions_tests.rs");
    include!("explorer_state_and_input_tests.rs");
}
