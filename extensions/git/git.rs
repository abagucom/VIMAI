use std::{
    any::Any,
    collections::HashMap,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, prelude::Position, text::Line};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{contains_point, cursor_position_in_area, execute_pipeline_with_env, SidebarCommand, SidebarExtension};

pub const GIT_SIDEBAR_EXTENSION_ID: &str = "git";
pub const SIDEBAR_NAV_ORDER: usize = 20;

const GIT_BINARY: &str = "git";
const GIT_TITLE: &str = "Git";
const GIT_NO_REPOSITORY_LINE: &str = "No git repository detected in the current workspace";
const GIT_ACTIONS_HEADER: &str = "Actions";
const GIT_STAGED_HEADER: &str = "Staged (Enter unstages)";
const GIT_UNSTAGED_HEADER: &str = "Changes (Enter stages)";
const GIT_BRANCHES_HEADER: &str = "Branches (Enter switches)";
const GIT_DIFF_HEADER: &str = "Diff Preview";
const _GIT_EMPTY_STAGED: &str = "  No staged changes";
const _GIT_EMPTY_UNSTAGED: &str = "  Working tree clean";
const _GIT_EMPTY_BRANCHES: &str = "  No local branches";
const GIT_EMPTY_DIFF: &str = "  No diff preview selected";
const GIT_REFRESH_LABEL: &str = "refresh status";
const GIT_FETCH_LABEL: &str = "fetch";
const GIT_PULL_LABEL: &str = "pull --ff-only";
const GIT_PUSH_LABEL: &str = "push";
const GIT_STAGE_ALL_LABEL: &str = "stage all";
const GIT_UNSTAGE_ALL_LABEL: &str = "unstage all";
const GIT_COMMIT_LABEL: &str = "commit";
const GIT_COMMIT_ALL_MODIFIED_LABEL: &str = "stage & commit (tracked)";
const GIT_COMMIT_ALL_LABEL: &str = "add, stage & commit (all)";
const GIT_NEW_BRANCH_LABEL: &str = "new branch";
const GIT_SEARCH_BRANCHES_LABEL: &str = "search branches";
const GIT_CLONE_LABEL: &str = "clone";
const GIT_CLONE_RECURSIVE_LABEL: &str = "clone --recursive";
const GIT_COMMIT_PROMPT_PREFIX: &str = "commit message: ";
const GIT_CLONE_PROMPT_PREFIX: &str = "clone target: ";
const GIT_BRANCH_PROMPT_PREFIX: &str = "new branch: ";
const GIT_SEARCH_BRANCHES_PROMPT_PREFIX: &str = "search branches: ";
const GIT_PROMPT_HINT: &str = "_";
const GIT_BRANCH_PREFIX: &str = "branch: ";
const GIT_REPO_PREFIX: &str = "repo: ";
const GIT_WORKSPACE_PREFIX: &str = "workspace: ";
const GIT_OPEN_SUCCESS_PREFIX: &str = "git: opened ";
const GIT_DETACHED_BRANCH: &str = "detached";
const GIT_BRANCH_LINE_PREFIX: &str = "## ";
const GIT_AHEAD_PREFIX: &str = "ahead ";
const GIT_BEHIND_PREFIX: &str = "behind ";
const GIT_RENAME_SEPARATOR: &str = " -> ";
const GIT_STATUS_SUCCESS_PREFIX: &str = "git: ";
#[cfg(test)]
const GIT_REPOSITORY_MISSING_STATUS: &str = "git: no repository in current workspace";
const GIT_CLONE_ARG: &str = "clone";
const GIT_RECURSIVE_ARG: &str = "--recursive";
const GIT_CLONE_USAGE_MESSAGE: &str = "usage: <repository> [target_dir]";
const GIT_CLONE_SUCCESS_MESSAGE: &str = "git clone complete";
const GIT_COMMIT_REQUIRED_MESSAGE: &str = "git: commit requires at least one staged change";
const GIT_COMMIT_MESSAGE_REQUIRED: &str = "commit message is required";
const GIT_BRANCH_NAME_REQUIRED: &str = "branch name is required";
const GIT_FETCH_SUCCESS_MESSAGE: &str = "git fetch complete";
const GIT_PULL_SUCCESS_MESSAGE: &str = "git pull complete";
const GIT_PUSH_SUCCESS_MESSAGE: &str = "git push complete";
const GIT_STAGE_SUCCESS_MESSAGE: &str = "git add complete";
const GIT_UNSTAGE_SUCCESS_MESSAGE: &str = "git reset complete";
const GIT_REFRESH_SUCCESS_MESSAGE: &str = "git status refreshed";
const GIT_COMMIT_SUCCESS_MESSAGE: &str = "git commit complete";
const GIT_CHECKOUT_SUCCESS_MESSAGE: &str = "git checkout complete";
const GIT_BRANCH_CREATE_SUCCESS_MESSAGE: &str = "git branch created";
const GIT_DIFF_MAX_LINES: usize = 16;
const GIT_SELECTED_MARKER: &str = ">";
const GIT_UNSELECTED_MARKER: &str = " ";
const GIT_SCROLL_OFFSET: usize = 1;
const GIT_PROMPT_ROW: usize = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GitAction {
    Refresh,
    Fetch,
    Pull,
    Push,
    StageAll,
    UnstageAll,
    Commit,
    CommitAllModified,
    CommitAll,
    NewBranch,
    SearchBranches,
    Clone,
    CloneRecursive,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum GitSelectableItem {
    Action(GitAction, PathBuf),
    Branch(String, PathBuf),
    StagedFile(String, PathBuf),
    UnstagedFile(String, PathBuf),
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum GitPromptKind {
    CommitMessage,
    CommitAllModifiedMessage,
    CommitAllMessage,
    BranchName,
    SearchBranches,
    Clone { recursive: bool },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitCommandsConfig {
    pub status: Vec<String>,
    pub branches: Vec<String>,
    pub diff: Vec<String>,
    pub diff_staged: Vec<String>,
    pub add: Vec<String>,
    pub reset: Vec<String>,
    pub commit: Vec<String>,
    pub commit_all_modified: Vec<String>,
    pub commit_all: Vec<String>,
    pub checkout: Vec<String>,
    pub fetch: Vec<String>,
    pub pull: Vec<String>,
    pub push: Vec<String>,
    pub branch_create: Vec<String>,
    pub stage_all: Vec<String>,
    pub unstage_all: Vec<String>,
}

impl Default for GitCommandsConfig {
    fn default() -> Self {
        Self {
            status: vec!["git status --branch --porcelain=1".to_string()],
            branches: vec!["git branch --format='%(refname:short)'".to_string()],
            diff: vec!["git diff -- \"$FILE\"".to_string()],
            diff_staged: vec!["git diff --cached -- \"$FILE\"".to_string()],
            add: vec!["git add -- \"$FILE\"".to_string()],
            reset: vec!["git reset HEAD -- \"$FILE\"".to_string()],
            commit: vec!["git commit -m \"$MESSAGE\"".to_string()],
            commit_all_modified: vec!["git commit -am \"$MESSAGE\"".to_string()],
            commit_all: vec![
                "git add --all".to_string(),
                "git commit -m \"$MESSAGE\"".to_string(),
            ],
            checkout: vec!["git checkout \"$BRANCH\"".to_string()],
            fetch: vec!["git fetch --all --prune".to_string()],
            pull: vec!["git pull --ff-only".to_string()],
            push: vec!["git push".to_string()],
            branch_create: vec!["git checkout -b \"$BRANCH\"".to_string()],
            stage_all: vec!["git add --all".to_string()],
            unstage_all: vec!["git reset HEAD".to_string()],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GitConfig {
    pub commands: GitCommandsConfig,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GitPromptState {
    kind: GitPromptKind,
    value: String,
    repo_path: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitFileStatus {
    pub relative_path: String,
    pub status_code: String,
}
impl Default for GitFileStatus {
    fn default() -> Self {
        Self { relative_path: String::new(), status_code: String::new() }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GitRepositoryState {
    repo_root: PathBuf,
    branch: String,
    ahead: usize,
    behind: usize,
    branches: Vec<String>,
    staged: Vec<GitFileStatus>,
    unstaged: Vec<GitFileStatus>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GitDiffPreview {
    title: String,
    lines: Vec<String>,
}

#[derive(Debug)]
enum GitBackgroundEvent {
    Refreshed {
        request_id: u64,
        repos: HashMap<PathBuf, Option<GitRepositoryState>>,
        status: Option<String>,
        error: Option<String>,
        clear_diff_preview: bool,
    },
    DiffLoaded {
        request_id: u64,
        preview: Option<GitDiffPreview>,
        status: Option<String>,
        error: Option<String>,
    },
}

#[derive(Default)]
struct GitView {
    lines: Vec<Line<'static>>,
    line_to_selection: Vec<Option<usize>>,
    items: Vec<GitSelectableItem>,
}

pub struct GitSidebar {
    cwd: PathBuf,
    roots: Vec<PathBuf>,
    repos: HashMap<PathBuf, Option<GitRepositoryState>>,
    selected: usize,
    scroll: usize,
    prompt: Option<GitPromptState>,
    diff_preview: Option<GitDiffPreview>,
    config: GitConfig,
    background_tx: Sender<GitBackgroundEvent>,
    background_rx: Receiver<GitBackgroundEvent>,
    next_request_id: u64,
    active_request_id: u64,
    pending_commands: Vec<SidebarCommand>,
    background_in_progress: bool,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let git_config = if let Some(config_val) = config.extension_configs.get(GIT_SIDEBAR_EXTENSION_ID) {
        serde_json::from_value(config_val.clone()).unwrap_or_default()
    } else {
        GitConfig::default()
    };
    let s = GitSidebar::new_with_config(
        cwd,
        persisted
            .sidebar_extension_state
            .get(GIT_SIDEBAR_EXTENSION_ID),
        git_config,
    );
    crate::extensions::extension_log(GIT_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

include!("git_actions_and_prompts.rs");
include!("git_repository_operations.rs");
include!("git_view_builder.rs");

impl GitSidebar {
    git_actions_and_prompts!();
    git_repository_operations!();
    git_view_builder!();
}

include!("git_sidebar_extension.rs");

#[cfg(test)]
mod tests {
    include!("git_parsing_and_helpers_tests.rs");
    include!("git_sidebar_integration_tests.rs");
    include!("git_sidebar_behavior_tests.rs");
}

pub fn run_git_capture<I, S>(cwd: &Path, args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut cmd = Command::new(GIT_BINARY);
    cmd.current_dir(cwd);
    cmd.args(args);
    let output = cmd.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(stderr.to_string())
    }
}
