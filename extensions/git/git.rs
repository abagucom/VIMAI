use std::{
    any::Any,
    collections::HashMap,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::Command,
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
const GIT_NO_COMMITS_YET_PREFIX: &str = "No commits yet on ";
const GIT_BRANCH_LINE_PREFIX: &str = "## ";
const GIT_AHEAD_PREFIX: &str = "ahead ";
const GIT_BEHIND_PREFIX: &str = "behind ";
const GIT_RENAME_SEPARATOR: &str = " -> ";
const GIT_STATUS_SUCCESS_PREFIX: &str = "git: ";
const _GIT_REPOSITORY_MISSING_STATUS: &str = "git: no repository in current workspace";
const GIT_COMMIT_REQUIRED_MESSAGE: &str = "git: commit requires at least one staged change";
const GIT_COMMIT_MESSAGE_REQUIRED: &str = "commit message is required";
const GIT_BRANCH_NAME_REQUIRED: &str = "branch name is required";
const GIT_CLONE_USAGE_MESSAGE: &str = "clone expects '<repo-url> [directory]'";
const GIT_CLONE_SUCCESS_MESSAGE: &str = "git clone complete";
const GIT_FETCH_SUCCESS_MESSAGE: &str = "git fetch complete";
const GIT_PULL_SUCCESS_MESSAGE: &str = "git pull complete";
const GIT_PUSH_SUCCESS_MESSAGE: &str = "git push complete";
const GIT_STAGE_SUCCESS_MESSAGE: &str = "git add complete";
const GIT_UNSTAGE_SUCCESS_MESSAGE: &str = "git reset complete";
const GIT_REFRESH_SUCCESS_MESSAGE: &str = "git status refreshed";
const GIT_COMMIT_SUCCESS_MESSAGE: &str = "git commit complete";
const GIT_CHECKOUT_SUCCESS_MESSAGE: &str = "git checkout complete";
const GIT_BRANCH_CREATE_SUCCESS_MESSAGE: &str = "git branch created";
const GIT_ADD_ARG: &str = "add";
const GIT_ALL_ARG: &str = "--all";
const GIT_BRANCH_ARG: &str = "branch";
const GIT_BRANCH_STATUS_ARG: &str = "--branch";
const GIT_BRANCHES_FORMAT_ARG: &str = "--format=%(refname:short)";
const GIT_CACHED_ARG: &str = "--cached";
const GIT_CHECKOUT_ARG: &str = "checkout";
const GIT_CLONE_ARG: &str = "clone";
const GIT_COMMIT_ARG: &str = "commit";
const GIT_DIFF_ARG: &str = "diff";
const GIT_FETCH_ARG: &str = "fetch";
const GIT_FF_ONLY_ARG: &str = "--ff-only";
const GIT_HEAD_ARG: &str = "HEAD";
const GIT_MESSAGE_ARG: &str = "-m";
const GIT_PATH_SEPARATOR_ARG: &str = "--";
const GIT_PULL_ARG: &str = "pull";
const GIT_PUSH_ARG: &str = "push";
const GIT_PORCELAIN_ARG: &str = "--porcelain=1";
const GIT_PRUNE_ARG: &str = "--prune";
const GIT_RECURSIVE_ARG: &str = "--recursive";
const GIT_RESET_ARG: &str = "reset";
const GIT_REV_PARSE_ARG: &str = "rev-parse";
const GIT_SHOW_TOPLEVEL_ARG: &str = "--show-toplevel";
const GIT_STATUS_ARG: &str = "status";
const GIT_SWITCH_CREATE_ARG: &str = "-b";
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, Default)]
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
    let s = GitSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(GIT_SIDEBAR_EXTENSION_ID),
        git_config,
    );
    crate::extensions::extension_log(GIT_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl GitSidebar {
    pub fn new(cwd: &Path, persisted: Option<&Value>, config: GitConfig) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            repos: HashMap::new(),
            selected: 0,
            scroll: 0,
            prompt: None,
            diff_preview: None,
            config,
        };
        sidebar.restore_state(cwd, persisted);
        sidebar
    }

    fn move_selection(&mut self, delta: isize) {
        let total = self.build_view().items.len();
        if total == 0 {
            self.selected = 0;
            return;
        }
        let max_index = total.saturating_sub(1) as isize;
        self.selected = (self.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn activate_selected_item(&mut self) -> Vec<SidebarCommand> {
        let view = self.build_view();
        if view.items.is_empty() {
            return Vec::new();
        }

        let selected = self.selected.min(view.items.len().saturating_sub(1));
        match view.items[selected].clone() {
            GitSelectableItem::Action(action, repo_path) => self.execute_action(action, &repo_path),
            GitSelectableItem::Branch(branch, repo_path) => self.checkout_branch(&branch, &repo_path),
            GitSelectableItem::StagedFile(path, repo_path) => self.unstage_path(&path, &repo_path),
            GitSelectableItem::UnstagedFile(path, repo_path) => self.stage_path(&path, &repo_path),
        }
    }

    fn execute_action(&mut self, action: GitAction, repo_path: &Path) -> Vec<SidebarCommand> {
        match action {
            GitAction::Refresh => {
                self.refresh_repository(Some(GIT_REFRESH_SUCCESS_MESSAGE.to_string()))
            }
            GitAction::Fetch => match execute_pipeline_with_env(&self.config.commands.fetch, None, &HashMap::new(), Some(repo_path)) {
                Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_FETCH_SUCCESS_MESSAGE))),
                Err(error) => vec![SidebarCommand::SetError(error.to_string())],
            }
            GitAction::Pull => match execute_pipeline_with_env(&self.config.commands.pull, None, &HashMap::new(), Some(repo_path)) {
                Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_PULL_SUCCESS_MESSAGE))),
                Err(error) => vec![SidebarCommand::SetError(error.to_string())],
            }
            GitAction::Push => match execute_pipeline_with_env(&self.config.commands.push, None, &HashMap::new(), Some(repo_path)) {
                Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_PUSH_SUCCESS_MESSAGE))),
                Err(error) => vec![SidebarCommand::SetError(error.to_string())],
            }
            GitAction::StageAll => match execute_pipeline_with_env(&self.config.commands.stage_all, None, &HashMap::new(), Some(repo_path)) {
                Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_STAGE_SUCCESS_MESSAGE))),
                Err(error) => vec![SidebarCommand::SetError(error.to_string())],
            }
            GitAction::UnstageAll => match execute_pipeline_with_env(&self.config.commands.unstage_all, None, &HashMap::new(), Some(repo_path)) {
                Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_UNSTAGE_SUCCESS_MESSAGE))),
                Err(error) => vec![SidebarCommand::SetError(error.to_string())],
            }
            GitAction::Commit => {
                if self.repos.get(repo_path).and_then(|r| r.as_ref()).is_some_and(|repo| repo.staged.is_empty()) {
                    return vec![SidebarCommand::SetError(
                        GIT_COMMIT_REQUIRED_MESSAGE.to_string(),
                    )];
                }
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::CommitMessage,
                    value: String::new(),
                    repo_path: repo_path.to_path_buf(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::CommitAllModified => {
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::CommitAllModifiedMessage,
                    value: String::new(),
                    repo_path: repo_path.to_path_buf(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::CommitAll => {
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::CommitAllMessage,
                    value: String::new(),
                    repo_path: repo_path.to_path_buf(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::NewBranch => {
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::BranchName,
                    value: String::new(),
                    repo_path: repo_path.to_path_buf(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::SearchBranches => {
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::SearchBranches,
                    value: String::new(),
                    repo_path: repo_path.to_path_buf(),
                });
                self.selected = 0;
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::Clone => self.start_clone_prompt(false, repo_path),
            GitAction::CloneRecursive => self.start_clone_prompt(true, repo_path),
        }
    }

    fn start_clone_prompt(&mut self, recursive: bool, repo_path: &Path) -> Vec<SidebarCommand> {
        self.prompt = Some(GitPromptState {
            kind: GitPromptKind::Clone { recursive },
            value: String::new(),
            repo_path: repo_path.to_path_buf(),
        });
        vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
    }

    fn cancel_prompt(&mut self) -> Vec<SidebarCommand> {
        self.prompt = None;
        vec![SidebarCommand::ClearError]
    }

    fn submit_prompt(&mut self) -> Vec<SidebarCommand> {
        let Some(prompt) = self.prompt.take() else {
            return Vec::new();
        };

        let pipeline = match prompt.kind {
            GitPromptKind::CommitMessage => Some(self.config.commands.commit.clone()),
            GitPromptKind::CommitAllModifiedMessage => Some(self.config.commands.commit_all_modified.clone()),
            GitPromptKind::CommitAllMessage => Some(self.config.commands.commit_all.clone()),
            _ => None,
        };

        match prompt.kind {
            GitPromptKind::CommitMessage | GitPromptKind::CommitAllModifiedMessage | GitPromptKind::CommitAllMessage => {
                if let Some(p) = pipeline {
                    self.commit_changes(&prompt.value, &prompt.repo_path, &p)
                } else {
                    Vec::new()
                }
            }
            GitPromptKind::BranchName => self.create_branch(&prompt.value, &prompt.repo_path),
            GitPromptKind::SearchBranches => self.activate_selected_item(),
            GitPromptKind::Clone { recursive } => self.clone_repository(&prompt.value, recursive, &prompt.repo_path),
        }
    }

    fn open_selected_file(&mut self) -> Vec<SidebarCommand> {
        let view = self.build_view();
        if view.items.is_empty() {
            return Vec::new();
        }

        let selected = self.selected.min(view.items.len().saturating_sub(1));
        let (relative_path, repo_root) = match &view.items[selected] {
            GitSelectableItem::StagedFile(path, repo) | GitSelectableItem::UnstagedFile(path, repo) => (path, repo),
            _ => return Vec::new(),
        };
        let path = repo_root.join(relative_path);
        vec![
            SidebarCommand::OpenFile {
                path,
                line_number: None,
                focus: true,
            },
            SidebarCommand::SetStatus(format!("{GIT_OPEN_SUCCESS_PREFIX}{relative_path}")),
        ]
    }

    fn toggle_selected_diff_preview(&mut self) -> Vec<SidebarCommand> {
        let view = self.build_view();
        if view.items.is_empty() {
            return Vec::new();
        }

        let selected = self.selected.min(view.items.len().saturating_sub(1));
        let (relative_path, repo_root, staged) = match &view.items[selected] {
            GitSelectableItem::StagedFile(path, repo) => (path.clone(), repo.clone(), true),
            GitSelectableItem::UnstagedFile(path, repo) => (path.clone(), repo.clone(), false),
            _ => return Vec::new(),
        };

        if self
            .diff_preview
            .as_ref()
            .is_some_and(|preview| preview.title.contains(&relative_path))
        {
            self.diff_preview = None;
            return vec![SidebarCommand::SetStatus(format!(
                "{GIT_STATUS_SUCCESS_PREFIX}diff preview hidden"
            ))];
        }

        match self.load_diff_preview(&repo_root, &relative_path, staged) {
            Ok(preview) => {
                self.diff_preview = Some(preview);
                vec![SidebarCommand::SetStatus(format!(
                    "{GIT_STATUS_SUCCESS_PREFIX}diff preview ready for {relative_path}"
                ))]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn load_diff_preview(&self, repo_root: &Path, relative_path: &str, staged: bool) -> Result<GitDiffPreview, String> {
        let pipeline = if staged {
            &self.config.commands.diff_staged
        } else {
            &self.config.commands.diff
        };

        if pipeline.is_empty() {
            return Err("Diff command not configured".to_string());
        }

        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());

        match execute_pipeline_with_env(pipeline, None, &envs, Some(repo_root)) {
            Ok(output) => Ok(GitDiffPreview {
                title: format!("{} ({})", relative_path, if staged { "staged" } else { "unstaged" }),
                lines: output.lines().take(GIT_DIFF_MAX_LINES).map(|l| l.to_string()).collect(),
            }),
            Err(e) => Err(e),
        }
    }

    fn commit_changes(&mut self, message: &str, repo_root: &Path, pipeline: &[String]) -> Vec<SidebarCommand> {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return vec![SidebarCommand::SetError(
                GIT_COMMIT_MESSAGE_REQUIRED.to_string(),
            )];
        }

        let mut envs = HashMap::new();
        envs.insert("MESSAGE".to_string(), trimmed.to_string());

        match execute_pipeline_with_env(pipeline, None, &envs, Some(repo_root)) {
            Ok(output) => {
                self.refresh_repository(Some(success_message(&output, GIT_COMMIT_SUCCESS_MESSAGE)))
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn create_branch(&mut self, branch_name: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let trimmed = branch_name.trim();
        if trimmed.is_empty() {
            self.prompt = Some(GitPromptState {
                kind: GitPromptKind::BranchName,
                value: String::new(),
                repo_path: repo_path.to_path_buf(),
            });
            return vec![SidebarCommand::SetError(
                GIT_BRANCH_NAME_REQUIRED.to_string(),
            )];
        }

        let mut envs = HashMap::new();
        envs.insert("BRANCH".to_string(), trimmed.to_string());

        match execute_pipeline_with_env(&self.config.commands.branch_create, None, &envs, Some(repo_path)) {
            Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_BRANCH_CREATE_SUCCESS_MESSAGE))),
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn checkout_branch(&mut self, branch_name: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        if self
            .repos.get(repo_path)
            .and_then(|r| r.as_ref())
            .is_some_and(|repo| repo.branch == branch_name)
        {
            return vec![SidebarCommand::SetStatus(format!(
                "{GIT_STATUS_SUCCESS_PREFIX}already on {branch_name}"
            ))];
        }

        let mut envs = HashMap::new();
        envs.insert("BRANCH".to_string(), branch_name.to_string());

        match execute_pipeline_with_env(&self.config.commands.checkout, None, &envs, Some(repo_path)) {
            Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_CHECKOUT_SUCCESS_MESSAGE))),
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn clone_repository(&mut self, value: &str, recursive: bool, repo_path: &Path) -> Vec<SidebarCommand> {
        let Ok((repository, target_dir)) = parse_clone_request(value) else {
            self.prompt = Some(GitPromptState {
                kind: GitPromptKind::Clone { recursive },
                value: value.to_string(),
                repo_path: repo_path.to_path_buf(),
            });
            return vec![SidebarCommand::SetError(
                GIT_CLONE_USAGE_MESSAGE.to_string(),
            )];
        };

        let mut args = vec![
            OsString::from(GIT_CLONE_ARG),
            if recursive {
                OsString::from(GIT_RECURSIVE_ARG)
            } else {
                OsString::new()
            },
            OsString::from(repository),
        ];
        args.retain(|value| !value.is_empty());
        if let Some(target_dir) = target_dir {
            args.push(OsString::from(target_dir));
        }

        let mut cmd = Command::new(GIT_BINARY);
        cmd.current_dir(&self.cwd);
        cmd.args(args);
        match cmd.output() {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                self.refresh_repository(Some(success_message(&stdout, GIT_CLONE_SUCCESS_MESSAGE)))
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                vec![SidebarCommand::SetError(stderr.to_string())]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn run_repo_command<I, S>(&mut self, args: I, fallback: &str, repo_root: &Path) -> Vec<SidebarCommand>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut cmd = Command::new(GIT_BINARY);
        cmd.current_dir(repo_root);
        cmd.args(args);
        match cmd.output() {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                self.refresh_repository(Some(success_message(&stdout, fallback)))
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                vec![SidebarCommand::SetError(stderr.to_string())]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }
    fn load_git_repository_state(&self, root: &Path) -> Result<Option<GitRepositoryState>, String> {
        if self.config.commands.status.is_empty() {
            return Ok(None);
        }

        let output = match execute_pipeline_with_env(&self.config.commands.status, None, &HashMap::new(), Some(root)) {
            Ok(o) => o,
            Err(e) => return Err(e),
        };

        if output.trim().is_empty() && !output.contains("##") {
            return Ok(None);
        }

        let mut branch = GIT_DETACHED_BRANCH.to_string();
        let mut ahead = 0;
        let mut behind = 0;
        let mut staged = Vec::new();
        let mut unstaged = Vec::new();

        for line in output.lines() {
            if line.starts_with(GIT_BRANCH_LINE_PREFIX) {
                let info = &line[GIT_BRANCH_LINE_PREFIX.len()..];
                if let Some((b, rest)) = info.split_once("...") {
                    branch = b.to_string();
                    if let Some(pos) = rest.find('[') {
                        let stats = &rest[pos + 1..rest.len().saturating_sub(1)];
                        for part in stats.split(',') {
                            let part = part.trim();
                            if part.starts_with(GIT_AHEAD_PREFIX) {
                                ahead = part[GIT_AHEAD_PREFIX.len()..].parse().unwrap_or(0);
                            } else if part.starts_with(GIT_BEHIND_PREFIX) {
                                behind = part[GIT_BEHIND_PREFIX.len()..].parse().unwrap_or(0);
                            }
                        }
                    }
                } else {
                    branch = info.to_string();
                }
            } else if line.len() >= 3 {
                let status_code = &line[0..2];
                let path = &line[3..];
                let file_status = GitFileStatus {
                    relative_path: if let Some((_, new_path)) = path.split_once(GIT_RENAME_SEPARATOR) {
                        new_path.to_string()
                    } else {
                        path.to_string()
                    },
                    status_code: status_code.to_string(),
                };

                let s_char = status_code.chars().next().unwrap_or(' ');
                let u_char = status_code.chars().nth(1).unwrap_or(' ');

                if s_char != ' ' && s_char != '?' {
                    staged.push(file_status.clone());
                }
                if u_char != ' ' || s_char == '?' {
                    unstaged.push(file_status);
                }
            }
        }

        let branches = match execute_pipeline_with_env(&self.config.commands.branches, None, &HashMap::new(), Some(root)) {
            Ok(o) => o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
            Err(_) => Vec::new(),
        };

        Ok(Some(GitRepositoryState {
            repo_root: root.to_path_buf(),
            branch,
            ahead,
            behind,
            branches,
            staged,
            unstaged,
        }))
    }

    fn stage_path(&mut self, relative_path: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());

        match execute_pipeline_with_env(&self.config.commands.add, None, &envs, Some(repo_path)) {
            Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_STAGE_SUCCESS_MESSAGE))),
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn unstage_path(&mut self, relative_path: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());

        match execute_pipeline_with_env(&self.config.commands.reset, None, &envs, Some(repo_path)) {
            Ok(output) => self.refresh_repository(Some(success_message(&output, GIT_UNSTAGE_SUCCESS_MESSAGE))),
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn refresh_repository(&mut self, message: Option<String>) -> Vec<SidebarCommand> {
        self.repos.clear();
        for root in &self.roots {
            self.repos.insert(
                root.clone(),
                self.load_git_repository_state(root).ok().flatten(),
            );
        }
        self.prompt = None;
        self.diff_preview = None;
        self.clamp_selection();
        let status_message = message.unwrap_or_else(|| format!("Refreshed {} roots", self.roots.len()));
        vec![
            SidebarCommand::ClearError,
            SidebarCommand::SetStatus(status_message),
        ]
    }

    fn clamp_selection(&mut self) {
        let total = self.build_view().items.len();
        self.selected = if total == 0 {
            0
        } else {
            self.selected.min(total.saturating_sub(1))
        };
    }

    fn _default_status_message(&self) -> String {
        let repos: Vec<_> = self.repos.values().filter_map(|r| r.as_ref()).collect();
        if repos.len() == 1 {
            let repo = repos[0];
            format!(
                "{GIT_STATUS_SUCCESS_PREFIX}{} | {} staged | {} changed",
                repo.branch,
                repo.staged.len(),
                repo.unstaged.len()
            )
        } else if !repos.is_empty() {
            format!("{GIT_STATUS_SUCCESS_PREFIX}{} repositories active", repos.len())
        } else {
            _GIT_REPOSITORY_MISSING_STATUS.to_string()
        }
    }

    fn build_view(&self) -> GitView {
        let mut view = GitView::default();
        view.push_text(GIT_TITLE);

        if let Some(prompt) = &self.prompt {
            view.push_text(build_prompt_line(prompt));
        }

        for root in &self.roots {
            if let Some(repo) = self.repos.get(root).and_then(|r| r.as_ref()) {
                let search_prompt = self.prompt.as_ref()
                    .filter(|p| p.repo_path == *root && p.kind == GitPromptKind::SearchBranches);

                if search_prompt.is_some() {
                    view.push_text(format!("{GIT_BRANCHES_HEADER} - {}", display_repo_name(root)));
                    let search_query = search_prompt.as_ref().map(|p| p.value.to_lowercase());

                    let mut branches_to_show = repo.branches.iter().collect::<Vec<_>>();
                    if let Some(query) = &search_query {
                        branches_to_show.retain(|branch| branch.to_lowercase().contains(query));
                    }

                    if branches_to_show.is_empty() {
                        view.push_text("  No matching branches");
                    } else {
                        for branch in branches_to_show {
                            let index = view.items.len();
                            let label = if branch == &repo.branch {
                                format!("* {branch}")
                            } else {
                                branch.clone()
                            };
                            view.push_selectable(
                                GitSelectableItem::Branch(branch.clone(), root.clone()),
                                label,
                                self.selected == index,
                            );
                        }
                    }
                } else {
                    view.push_text(format!(
                        "{} {}",
                        GIT_REPO_PREFIX,
                        display_repo_name(root)
                    ));
                    view.push_text(format!(
                        "  {GIT_BRANCH_PREFIX}{}{}",
                        repo.branch,
                        build_remote_summary(repo.ahead, repo.behind)
                    ));
                    
                    view.push_text(format!("  {GIT_ACTIONS_HEADER}"));
                    for action in repo_actions() {
                        let index = view.items.len();
                        view.push_selectable(
                            GitSelectableItem::Action(action, root.clone()),
                            format!("    {}", action_label(action)),
                            self.selected == index,
                        );
                    }

                    if !repo.branches.is_empty() {
                        view.push_text(format!("  {GIT_BRANCHES_HEADER}"));
                        for branch in &repo.branches {
                            let index = view.items.len();
                            let label = if branch == &repo.branch {
                                format!("* {branch}")
                            } else {
                                branch.clone()
                            };
                            view.push_selectable(
                                GitSelectableItem::Branch(branch.clone(), root.clone()),
                                format!("    {label}"),
                                self.selected == index,
                            );
                        }
                    }

                    if !repo.staged.is_empty() {
                        view.push_text(format!("  {GIT_STAGED_HEADER}"));
                        for file in &repo.staged {
                            let index = view.items.len();
                            view.push_selectable(
                                GitSelectableItem::StagedFile(file.relative_path.clone(), root.clone()),
                                format!("    [{}] {}", file.status_code, file.relative_path),
                                self.selected == index,
                            );
                        }
                    }

                    if !repo.unstaged.is_empty() {
                        view.push_text(format!("  {GIT_UNSTAGED_HEADER}"));
                        for file in &repo.unstaged {
                            let index = view.items.len();
                            view.push_selectable(
                                GitSelectableItem::UnstagedFile(file.relative_path.clone(), root.clone()),
                                format!("    [{}] {}", file.status_code, file.relative_path),
                                self.selected == index,
                            );
                        }
                    }
                }
            } else {
                view.push_text(format!("{GIT_WORKSPACE_PREFIX}{}", root.display()));
                view.push_text(format!("  {GIT_NO_REPOSITORY_LINE}"));
                view.push_text(format!("  {GIT_ACTIONS_HEADER}"));
                for action in outside_repo_actions() {
                    let index = view.items.len();
                    view.push_selectable(
                        GitSelectableItem::Action(action, root.clone()),
                        format!("    {}", action_label(action)),
                        self.selected == index,
                    );
                }
            }
            view.push_text("");
        }

        view.push_text(GIT_DIFF_HEADER);
        match &self.diff_preview {
            Some(preview) => {
                view.push_text(format!("  {}", preview.title));
                for line in &preview.lines {
                    view.push_text(format!("  {line}"));
                }
            }
            None => view.push_text(GIT_EMPTY_DIFF),
        }

        view
    }
}

impl SidebarExtension for GitSidebar {
    fn id(&self) -> &'static str {
        GIT_SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        GIT_SIDEBAR_EXTENSION_ID
    }

    fn command_label(&self) -> String {
        if self.roots.len() == 1 {
            if let Some(repo) = self.repos.get(&self.roots[0]).and_then(|r| r.as_ref()) {
                return format!("git ({})", repo.branch);
            }
        }
        GIT_SIDEBAR_EXTENSION_ID.to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        self.build_view().lines
    }

    fn scroll(&self) -> usize {
        self.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        let inner_height = inner.height as usize;
        let view = self.build_view();
        if view.items.is_empty() {
            self.scroll = 0;
            return;
        }

        let selected = self.selected.min(view.items.len().saturating_sub(1));
        let Some(target_line) = view.selected_line_index(selected) else {
            self.scroll = 0;
            return;
        };

        if target_line < self.scroll + GIT_SCROLL_OFFSET {
            self.scroll = target_line.saturating_sub(GIT_SCROLL_OFFSET);
        } else if inner_height > 0
            && target_line >= self.scroll + inner_height.saturating_sub(GIT_SCROLL_OFFSET)
        {
            self.scroll =
                target_line.saturating_sub(inner_height.saturating_sub(GIT_SCROLL_OFFSET + 1));
        }
    }

    fn cursor_position(&self, inner: Rect) -> Option<Position> {
        let prompt = self.prompt.as_ref()?;
        let prefix = prompt_prefix(&prompt.kind);
        let column = prefix.chars().count() + prompt.value.chars().count();
        cursor_position_in_area(inner, column, GIT_PROMPT_ROW, self.scroll)
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec![
            "Git: j/k or arrows move, Enter runs the selected action".to_string(),
            "Git: Enter on changed files stages or unstages them".to_string(),
            "Git: Right or o opens the selected changed file".to_string(),
            "Git: d toggles a diff preview for the selected changed file".to_string(),
            "Git: Enter on a branch switches to it; new branch opens an inline prompt".to_string(),
            "Git: search branches filters the list and allows selecting a branch".to_string(),
            "Git: clone prompt accepts '<repo-url> [directory]'".to_string(),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        crate::extensions::extension_log(GIT_SIDEBAR_EXTENSION_ID, &format!("handle_key: {:?} {:?}", code, modifiers));
        if let Some(prompt) = &mut self.prompt {
            match code {
                KeyCode::Esc => return self.cancel_prompt(),
                KeyCode::Enter => return self.submit_prompt(),
                KeyCode::Up | KeyCode::Char('k') if prompt.kind == GitPromptKind::SearchBranches && modifiers.is_empty() => {
                    self.move_selection(-1);
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') if prompt.kind == GitPromptKind::SearchBranches && modifiers.is_empty() => {
                    self.move_selection(1);
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    prompt.value.pop();
                    if prompt.kind == GitPromptKind::SearchBranches {
                        self.selected = 0;
                        self.clamp_selection();
                    }
                    return Vec::new();
                }
                KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                    prompt.value.push(value);
                    if prompt.kind == GitPromptKind::SearchBranches {
                        self.selected = 0;
                        self.clamp_selection();
                    }
                    return Vec::new();
                }
                _ => return Vec::new(),
            };
        }

        match code {
            KeyCode::Up => {
                self.move_selection(-1);
                Vec::new()
            }
            KeyCode::Down => {
                self.move_selection(1);
                Vec::new()
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                self.move_selection(-1);
                Vec::new()
            }
            KeyCode::Char('j') if modifiers.is_empty() => {
                self.move_selection(1);
                Vec::new()
            }
            KeyCode::Right => self.open_selected_file(),
            KeyCode::Char('o') if modifiers.is_empty() => self.open_selected_file(),
            KeyCode::Char('d') if modifiers.is_empty() => self.toggle_selected_diff_preview(),
            KeyCode::Enter => self.activate_selected_item(),
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }

        let view = self.build_view();
        let line_index = row.saturating_sub(inner.y) as usize + self.scroll;
        let Some(Some(selected)) = view.line_to_selection.get(line_index).copied() else {
            return Vec::new();
        };

        self.selected = selected;
        self.activate_selected_item()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.refresh_repository(None)
    }

    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        self.roots = roots;
        self.refresh_repository(None);
    }

    fn restore_state(&mut self, cwd: &Path, _state: Option<&Value>) {
        self.cwd = cwd.to_path_buf();
        self.roots = vec![cwd.to_path_buf()];
        self.refresh_repository(None);
        self.selected = 0;
        self.scroll = 0;
        self.prompt = None;
        self.diff_preview = None;
        self.clamp_selection();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl GitView {
    fn push_text(&mut self, value: impl Into<String>) {
        self.lines.push(Line::from(value.into()));
        self.line_to_selection.push(None);
    }

    fn push_selectable(&mut self, item: GitSelectableItem, label: String, selected: bool) {
        let index = self.items.len();
        self.items.push(item);
        self.lines.push(Line::from(format!(
            "{} {}",
            if selected {
                GIT_SELECTED_MARKER
            } else {
                GIT_UNSELECTED_MARKER
            },
            label
        )));
        self.line_to_selection.push(Some(index));
    }

    fn selected_line_index(&self, selected: usize) -> Option<usize> {
        self.line_to_selection
            .iter()
            .position(|value| *value == Some(selected))
    }
}

fn repo_actions() -> Vec<GitAction> {
    vec![
        GitAction::Refresh,
        GitAction::Fetch,
        GitAction::Pull,
        GitAction::Push,
        GitAction::StageAll,
        GitAction::UnstageAll,
        GitAction::Commit,
        GitAction::CommitAllModified,
        GitAction::CommitAll,
        GitAction::NewBranch,
        GitAction::SearchBranches,
    ]
}

fn outside_repo_actions() -> Vec<GitAction> {
    vec![
        GitAction::Refresh,
        GitAction::Clone,
        GitAction::CloneRecursive,
    ]
}

fn action_label(action: GitAction) -> &'static str {
    match action {
        GitAction::Refresh => GIT_REFRESH_LABEL,
        GitAction::Fetch => GIT_FETCH_LABEL,
        GitAction::Pull => GIT_PULL_LABEL,
        GitAction::Push => GIT_PUSH_LABEL,
        GitAction::StageAll => GIT_STAGE_ALL_LABEL,
        GitAction::UnstageAll => GIT_UNSTAGE_ALL_LABEL,
        GitAction::Commit => GIT_COMMIT_LABEL,
        GitAction::CommitAllModified => GIT_COMMIT_ALL_MODIFIED_LABEL,
        GitAction::CommitAll => GIT_COMMIT_ALL_LABEL,
        GitAction::NewBranch => GIT_NEW_BRANCH_LABEL,
        GitAction::SearchBranches => GIT_SEARCH_BRANCHES_LABEL,
        GitAction::Clone => GIT_CLONE_LABEL,
        GitAction::CloneRecursive => GIT_CLONE_RECURSIVE_LABEL,
    }
}

fn prompt_prefix(kind: &GitPromptKind) -> &'static str {
    match kind {
        GitPromptKind::CommitMessage => GIT_COMMIT_PROMPT_PREFIX,
        GitPromptKind::CommitAllModifiedMessage => GIT_COMMIT_PROMPT_PREFIX,
        GitPromptKind::CommitAllMessage => GIT_COMMIT_PROMPT_PREFIX,
        GitPromptKind::BranchName => GIT_BRANCH_PROMPT_PREFIX,
        GitPromptKind::SearchBranches => GIT_SEARCH_BRANCHES_PROMPT_PREFIX,
        GitPromptKind::Clone { .. } => GIT_CLONE_PROMPT_PREFIX,
    }
}

fn build_prompt_line(prompt: &GitPromptState) -> String {
    format!(
        "{}{}{}",
        prompt_prefix(&prompt.kind),
        prompt.value,
        GIT_PROMPT_HINT
    )
}

fn build_remote_summary(ahead: usize, behind: usize) -> String {
    match (ahead, behind) {
        (0, 0) => String::new(),
        (ahead, 0) => format!(" | ahead {ahead}"),
        (0, behind) => format!(" | behind {behind}"),
        (ahead, behind) => format!(" | ahead {ahead} behind {behind}"),
    }
}

fn display_repo_name(repo_root: &Path) -> String {
    repo_root
        .file_name()
        .and_then(|value| value.to_str())
        .map(ToString::to_string)
        .unwrap_or_else(|| repo_root.display().to_string())
}

fn parse_clone_request(value: &str) -> io::Result<(String, Option<String>)> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(io::Error::other(GIT_CLONE_USAGE_MESSAGE));
    }

    let mut parts = trimmed.split_whitespace();
    let Some(repository) = parts.next() else {
        return Err(io::Error::other(GIT_CLONE_USAGE_MESSAGE));
    };
    let remainder = parts.collect::<Vec<&str>>().join(" ");
    let target_dir = (!remainder.is_empty()).then_some(remainder);
    Ok((repository.to_string(), target_dir))
}


fn parse_git_status(repo_root: &Path, output: &str, branches_output: &str) -> GitRepositoryState {
    let mut branch = GIT_DETACHED_BRANCH.to_string();
    let mut ahead = 0usize;
    let mut behind = 0usize;
    let branches = parse_branches(branches_output);
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();

    for line in output.lines() {
        if let Some(metadata) = line.strip_prefix(GIT_BRANCH_LINE_PREFIX) {
            branch = parse_branch_name(metadata);
            (ahead, behind) = parse_branch_tracking(metadata);
            continue;
        }

        if line.len() < 4 {
            continue;
        }

        let index_status = line.chars().next().unwrap_or(' ');
        let worktree_status = line.chars().nth(1).unwrap_or(' ');
        let relative_path = parse_status_path(&line[3..]);
        let entry = GitFileStatus {
            relative_path,
            status_code: format!("{index_status}{worktree_status}"),
        };

        if index_status != ' ' && index_status != '?' {
            staged.push(entry.clone());
        }
        if worktree_status != ' ' || index_status == '?' {
            unstaged.push(entry);
        }
    }

    GitRepositoryState {
        repo_root: repo_root.to_path_buf(),
        branch,
        ahead,
        behind,
        branches,
        staged,
        unstaged,
    }
}

fn parse_branches(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn parse_branch_name(metadata: &str) -> String {
    if let Some(branch) = metadata.strip_prefix(GIT_NO_COMMITS_YET_PREFIX) {
        return branch.trim().to_string();
    }

    metadata
        .split("...")
        .next()
        .unwrap_or(metadata)
        .split('[')
        .next()
        .unwrap_or(metadata)
        .trim()
        .to_string()
}

fn parse_branch_tracking(metadata: &str) -> (usize, usize) {
    let mut ahead = 0usize;
    let mut behind = 0usize;

    for bracket in metadata.split('[').skip(1) {
        let content = bracket.split(']').next().unwrap_or_default();
        for part in content.split(',') {
            let trimmed = part.trim();
            if let Some(value) = trimmed.strip_prefix(GIT_AHEAD_PREFIX) {
                ahead = value.parse().unwrap_or(0);
            }
            if let Some(value) = trimmed.strip_prefix(GIT_BEHIND_PREFIX) {
                behind = value.parse().unwrap_or(0);
            }
        }
    }

    (ahead, behind)
}

fn parse_status_path(value: &str) -> String {
    value
        .trim()
        .rsplit(GIT_RENAME_SEPARATOR)
        .next()
        .unwrap_or(value)
        .trim_matches('"')
        .to_string()
}

fn load_diff_preview(
    repo_root: &Path,
    relative_path: &str,
    staged: bool,
) -> io::Result<GitDiffPreview> {
    let args = if staged {
        vec![
            OsString::from(GIT_DIFF_ARG),
            OsString::from(GIT_CACHED_ARG),
            OsString::from(GIT_PATH_SEPARATOR_ARG),
            OsString::from(relative_path),
        ]
    } else {
        vec![
            OsString::from(GIT_DIFF_ARG),
            OsString::from(GIT_PATH_SEPARATOR_ARG),
            OsString::from(relative_path),
        ]
    };
    let output = run_git_capture(repo_root, args).map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    let mut lines = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(GIT_DIFF_MAX_LINES)
        .map(ToString::to_string)
        .collect::<Vec<String>>();
    if lines.is_empty() {
        lines.push("(no diff output)".to_string());
    }
    Ok(GitDiffPreview {
        title: format!(
            "{} {}",
            if staged { "staged" } else { "worktree" },
            relative_path
        ),
        lines,
    })
}


fn success_message(output: &str, fallback: &str) -> String {
    let line = output
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(fallback);
    format!("{GIT_STATUS_SUCCESS_PREFIX}{line}")
}
fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    const GIT_CONFIG_ARG: &str = "config";
    const GIT_INIT_ARG: &str = "init";
    const GIT_LOG_ARG: &str = "log";
    const GIT_LOG_ONELINE_ARG: &str = "--oneline";
    const GIT_LOG_LIMIT_ARG: &str = "-1";
    const GIT_REV_PARSE_HEAD_ARG: &str = "--abbrev-ref";
    const GIT_USER_EMAIL_KEY: &str = "user.email";
    const GIT_USER_NAME_KEY: &str = "user.name";
    const TEST_EMAIL: &str = "vimai@example.com";
    const TEST_MESSAGE: &str = "initial commit";
    const TEST_NAME: &str = "VIMAI";

    fn create_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let dir = std::env::current_dir()
            .expect("current dir should be available")
            .join("target")
            .join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    fn create_non_repo_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let current_dir = std::env::current_dir().expect("current dir should be available");
        let base_dir = current_dir
            .parent()
            .expect("workspace parent should exist")
            .join("vimai-test-scratch");
        let dir = base_dir.join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("external test dir should be created");
        dir
    }

    fn create_test_repo(prefix: &str) -> PathBuf {
        let dir = create_test_dir(prefix);
        run_git_capture(&dir, [GIT_INIT_ARG]).expect("git init should succeed");
        run_git_capture(&dir, [GIT_CONFIG_ARG, GIT_USER_EMAIL_KEY, TEST_EMAIL])
            .expect("git user.email should be configured");
        run_git_capture(&dir, [GIT_CONFIG_ARG, GIT_USER_NAME_KEY, TEST_NAME])
            .expect("git user.name should be configured");
        dir
    }

    // ── Parser tests ─────────────────────────────────────────────────────────

    #[test]
    fn parse_git_status_collects_branch_and_changes() {
        let repo_root = Path::new("/tmp/repo");
        let parsed = parse_git_status(
            repo_root,
            "## main...origin/main [ahead 2, behind 1]\nM  src/app.rs\n M README.md\n?? extensions/git.rs\n",
            "main\nfeature\n",
        );
        assert_eq!(parsed.branch, "main");
        assert_eq!(parsed.ahead, 2);
        assert_eq!(parsed.behind, 1);
        assert_eq!(
            parsed.branches,
            vec!["main".to_string(), "feature".to_string()]
        );
        assert_eq!(parsed.staged.len(), 1);
        assert_eq!(parsed.unstaged.len(), 2);
        assert_eq!(parsed.staged[0].relative_path, "src/app.rs");
        assert_eq!(parsed.unstaged[1].relative_path, "extensions/git.rs");
    }

    #[test]
    fn parse_branches_filters_empty_lines() {
        let result = parse_branches("main\n  dev  \n\nfeature");
        assert_eq!(result, vec!["main", "dev", "feature"]);
    }

    #[test]
    fn parse_branch_name_strips_various_formats() {
        assert_eq!(parse_branch_name("main"), "main");
        assert_eq!(parse_branch_name("main...origin/main [ahead 1]"), "main");
        assert_eq!(parse_branch_name("main [ahead 1]"), "main");
        assert_eq!(parse_branch_name("No commits yet on main"), "main");
        assert_eq!(parse_branch_name("detached"), "detached");
    }

    #[test]
    fn parse_branch_tracking_returns_ahead_behind() {
        assert_eq!(parse_branch_tracking("main...origin/main [ahead 3, behind 2]"), (3, 2));
        assert_eq!(parse_branch_tracking("main...origin/main [ahead 5]"), (5, 0));
        assert_eq!(parse_branch_tracking("main...origin/main [behind 1]"), (0, 1));
        assert_eq!(parse_branch_tracking("main...origin/main"), (0, 0));
    }

    #[test]
    fn parse_status_path_strips_rename_arrow_and_quotes() {
        assert_eq!(parse_status_path("old.txt -> new.txt"), "new.txt");
        assert_eq!(parse_status_path("src/app.rs"), "src/app.rs");
        assert_eq!(parse_status_path("\"quoted.rs\""), "quoted.rs");
    }

    #[test]
    fn parse_clone_request_parses_url_and_optional_dir() {
        let result = parse_clone_request("https://example.com/repo.git").expect("should parse");
        assert_eq!(result.0, "https://example.com/repo.git");
        assert!(result.1.is_none());

        let result2 = parse_clone_request("https://example.com/repo.git my-dir").expect("should parse");
        assert_eq!(result2.0, "https://example.com/repo.git");
        assert_eq!(result2.1, Some("my-dir".to_string()));

        assert!(parse_clone_request("").is_err());
        assert!(parse_clone_request("   ").is_err());
    }

    // ── Helper function tests ─────────────────────────────────────────────────

    #[test]
    fn build_remote_summary_formats_correctly() {
        assert_eq!(build_remote_summary(0, 0), "");
        assert_eq!(build_remote_summary(1, 0), " | ahead 1");
        assert_eq!(build_remote_summary(0, 2), " | behind 2");
        assert_eq!(build_remote_summary(1, 2), " | ahead 1 behind 2");
    }

    #[test]
    fn display_repo_name_returns_last_path_component() {
        let path = PathBuf::from("/projects/myrepo");
        assert_eq!(display_repo_name(&path), "myrepo");
    }

    #[test]
    fn success_message_uses_first_non_empty_line() {
        let msg = success_message("  some git output  ", "fallback");
        assert!(msg.starts_with(GIT_STATUS_SUCCESS_PREFIX));
        assert!(msg.contains("some git output"));

        let empty_msg = success_message("", "fallback");
        assert!(empty_msg.contains("fallback"));
    }

    #[test]
    fn prompt_prefix_returns_correct_prefix() {
        assert_eq!(prompt_prefix(&GitPromptKind::CommitMessage), GIT_COMMIT_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::BranchName), GIT_BRANCH_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::Clone { recursive: false }), GIT_CLONE_PROMPT_PREFIX);
        assert_eq!(prompt_prefix(&GitPromptKind::Clone { recursive: true }), GIT_CLONE_PROMPT_PREFIX);
    }

    #[test]
    fn build_prompt_line_includes_value_and_hint() {
        let prompt = GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: "my commit".to_string(),
        };
        let line = build_prompt_line(&prompt);
        assert!(line.contains("my commit"));
        assert!(line.contains(GIT_PROMPT_HINT));
        assert!(line.starts_with(GIT_COMMIT_PROMPT_PREFIX));
    }

    #[test]
    fn action_label_maps_all_actions() {
        assert_eq!(action_label(GitAction::Refresh), GIT_REFRESH_LABEL);
        assert_eq!(action_label(GitAction::Fetch), GIT_FETCH_LABEL);
        assert_eq!(action_label(GitAction::Pull), GIT_PULL_LABEL);
        assert_eq!(action_label(GitAction::Push), GIT_PUSH_LABEL);
        assert_eq!(action_label(GitAction::StageAll), GIT_STAGE_ALL_LABEL);
        assert_eq!(action_label(GitAction::UnstageAll), GIT_UNSTAGE_ALL_LABEL);
        assert_eq!(action_label(GitAction::Commit), GIT_COMMIT_LABEL);
        assert_eq!(action_label(GitAction::NewBranch), GIT_NEW_BRANCH_LABEL);
        assert_eq!(action_label(GitAction::SearchBranches), GIT_SEARCH_BRANCHES_LABEL);
        assert_eq!(action_label(GitAction::Clone), GIT_CLONE_LABEL);
        assert_eq!(action_label(GitAction::CloneRecursive), GIT_CLONE_RECURSIVE_LABEL);
    }

    #[test]
    fn is_plain_text_input_behaviour() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }

    // ── GitSidebar navigation tests ───────────────────────────────────────────

    #[test]
    fn move_selection_clamps_to_valid_bounds() {
        let root = create_non_repo_test_dir("git-move-selection");
        let mut sidebar = GitSidebar::new(&root, None);

        let item_count = sidebar.build_view().items.len();
        assert!(item_count > 0);

        sidebar.move_selection(-10);
        assert_eq!(sidebar.selected, 0);

        sidebar.move_selection(100);
        assert_eq!(sidebar.selected, item_count - 1);

        sidebar.move_selection(-1);
        assert_eq!(sidebar.selected, item_count - 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clamp_selection_resets_when_out_of_bounds() {
        let root = PathBuf::from("/tmp/dummy-clamp");
        let mut sidebar = GitSidebar::new(&root, None);
        sidebar.selected = 999;
        sidebar.clamp_selection();
        let count = sidebar.build_view().items.len();
        if count == 0 {
            assert_eq!(sidebar.selected, 0);
        } else {
            assert!(sidebar.selected < count);
        }
    }

    // ── Prompt tests ──────────────────────────────────────────────────────────

    #[test]
    fn cancel_prompt_clears_prompt_state() {
        let root = PathBuf::from("/tmp/dummy-cancel");
        let mut sidebar = GitSidebar::new(&root, None);
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: "wip".to_string(),
        });
        let effects = sidebar.cancel_prompt();
        assert!(sidebar.prompt.is_none());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
    }

    #[test]
    fn start_clone_prompt_initialises_prompt_with_correct_kind() {
        let root = PathBuf::from("/tmp/dummy-clone-prompt");
        let mut sidebar = GitSidebar::new(&root, None);

        let _ = sidebar.start_clone_prompt(false);
        assert!(matches!(
            sidebar.prompt.as_ref().map(|p| &p.kind),
            Some(GitPromptKind::Clone { recursive: false })
        ));

        let _ = sidebar.start_clone_prompt(true);
        assert!(matches!(
            sidebar.prompt.as_ref().map(|p| &p.kind),
            Some(GitPromptKind::Clone { recursive: true })
        ));
    }

    #[test]
    fn commit_changes_requires_non_empty_message() {
        let root = create_test_repo("git-empty-commit-msg");
        fs::write(root.join("f.rs"), "fn f() {}").expect("file write");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("add all");
        let mut sidebar = GitSidebar::new(&root, None);
        let _ = sidebar.refresh_repository(None);

        let effects = sidebar.commit_changes("");
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));
        assert!(sidebar.prompt.is_some());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_branch_requires_non_empty_name() {
        let root = create_test_repo("git-empty-branch-name");
        let mut sidebar = GitSidebar::new(&root, None);
        let effects = sidebar.create_branch("   ");
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetError(_))));
        assert!(sidebar.prompt.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn checkout_branch_returns_already_on_message() {
        let root = create_test_repo("git-checkout-same-branch");
        fs::write(root.join("f.rs"), "").expect("file write");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("add");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, "init"]).expect("commit");
        let mut sidebar = GitSidebar::new(&root, None);
        let branch = sidebar.repo.as_ref().map(|r| r.branch.clone()).unwrap_or_default();
        let effects = sidebar.checkout_branch(&branch);
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::SetStatus(m) if m.contains("already on"))));
        let _ = fs::remove_dir_all(&root);
    }

    // ── View and rendering tests ──────────────────────────────────────────────

    #[test]
    fn git_sidebar_opens_file_and_toggles_diff_preview() {
        let root = create_test_repo("git-open-diff");
        fs::write(
            root.join("main.rs"),
            "fn main() {\n    println!(\"hi\");\n}\n",
        )
        .expect("fixture should be written");

        let mut sidebar = GitSidebar::new(&root, None);
        let unstaged_index = sidebar
            .build_view()
            .items
            .iter()
            .position(
                |item| matches!(item, GitSelectableItem::UnstagedFile(path) if path == "main.rs"),
            )
            .expect("unstaged file should exist");
        sidebar.selected = unstaged_index;

        let open_effects = sidebar.open_selected_file();
        assert!(open_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::OpenFile { path, line_number: None } if path.ends_with("main.rs")
        )));

        let preview_effects = sidebar.toggle_selected_diff_preview();
        assert!(preview_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(message) if message.contains("diff preview ready")
        )));
        assert!(sidebar.diff_preview.is_some());

        let hide_effects = sidebar.toggle_selected_diff_preview();
        assert!(hide_effects.iter().any(|effect| matches!(
            effect,
            SidebarCommand::SetStatus(message) if message.contains("diff preview hidden")
        )));
        assert!(sidebar.diff_preview.is_none());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_view_shows_clone_actions_outside_repository() {
        let root = create_non_repo_test_dir("git-view-outside-repo");
        let sidebar = GitSidebar::new(&root, None);
        let lines = sidebar.render_lines(80);

        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_NO_REPOSITORY_LINE)));
        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_CLONE_LABEL)));
        assert!(lines
            .iter()
            .any(|line| line.to_string().contains(GIT_CLONE_RECURSIVE_LABEL)));

        let _ = fs::remove_dir_all(&root);
    }

    // ── Full integration tests ────────────────────────────────────────────────

    #[test]
    fn git_sidebar_stages_and_commits_changes() {
        let root = create_test_repo("git-stage-commit");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");

        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(sidebar.repo.as_ref().map(|r| r.unstaged.len()), Some(1));

        let stage_effects = sidebar.execute_action(GitAction::StageAll);
        assert!(stage_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(m) if m.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert_eq!(sidebar.repo.as_ref().map(|r| r.staged.len()), Some(1));

        let commit_effects = sidebar.execute_action(GitAction::Commit);
        assert!(commit_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearStatus)));
        if let Some(prompt) = &mut sidebar.prompt {
            prompt.value = TEST_MESSAGE.to_string();
        }
        let _ = sidebar.submit_prompt();

        assert_eq!(sidebar.repo.as_ref().map(|r| r.staged.len()), Some(0));
        assert_eq!(sidebar.repo.as_ref().map(|r| r.unstaged.len()), Some(0));

        let log = run_git_capture(&root, [GIT_LOG_ARG, GIT_LOG_ONELINE_ARG, GIT_LOG_LIMIT_ARG])
            .expect("git log should succeed");
        assert!(log.contains(TEST_MESSAGE));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_creates_and_switches_branches() {
        let root = create_test_repo("git-branch-actions");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");
        run_git_capture(&root, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("git add should succeed");
        run_git_capture(&root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("git commit should succeed");

        let mut sidebar = GitSidebar::new(&root, None);
        let original_branch = sidebar
            .repo
            .as_ref()
            .map(|r| r.branch.clone())
            .expect("branch should exist");

        let _ = sidebar.execute_action(GitAction::NewBranch);
        if let Some(p) = &mut sidebar.prompt {
            p.value = "feature/test".to_string();
        }
        let _ = sidebar.submit_prompt();
        assert_eq!(sidebar.repo.as_ref().map(|r| r.branch.as_str()), Some("feature/test"));

        let _ = sidebar.checkout_branch(&original_branch);

        let head = run_git_capture(&root, [GIT_REV_PARSE_ARG, GIT_REV_PARSE_HEAD_ARG, GIT_HEAD_ARG])
            .expect("git rev-parse should succeed");
        assert_eq!(head.trim(), original_branch);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_clone_recursive_clones_local_repository() {
        let source = create_test_repo("git-clone-source");
        fs::write(source.join("README.md"), "hello\n").expect("source fixture");
        run_git_capture(&source, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("source add");
        run_git_capture(&source, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("source commit");

        let workspace = create_test_dir("git-clone-workspace");
        let mut sidebar = GitSidebar::new(&workspace, None);
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::Clone { recursive: true },
            value: format!("{} cloned-repo", source.display()),
        });

        let effects = sidebar.submit_prompt();
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(m) if m.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert!(workspace.join("cloned-repo").join(".git").is_dir());

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&workspace);
    }

    // ── State tests ───────────────────────────────────────────────────────────

    #[test]
    fn git_sidebar_default_status_message_basics() {
        let root = PathBuf::from("/tmp/dummy-git-default-status");
        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(sidebar.default_status_message(), GIT_REPOSITORY_MISSING_STATUS);

        sidebar.repo = Some(GitRepositoryState {
            repo_root: root.clone(),
            branch: "main".to_string(),
            ahead: 0,
            behind: 0,
            branches: vec!["main".to_string()],
            staged: vec![],
            unstaged: vec![],
        });
        assert!(sidebar.default_status_message().contains("main"));
    }

    #[test]
    fn restore_state_resets_all_sidebar_fields() {
        let root = PathBuf::from("/tmp/dummy-restore-git");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        sidebar.selected = 5;
        sidebar.scroll = 3;
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::BranchName,
            value: "test".to_string(),
        });
        sidebar.restore_state(&root, None);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.prompt.is_none());
        assert!(sidebar.diff_preview.is_none());
    }

    // ── Cursor and click tests ───────────────────────────────────────────────

    #[test]
    fn cursor_position_returns_none_without_prompt() {
        let root = PathBuf::from("/tmp/dummy-cursor-none");
        let sidebar = GitSidebar::new(&root, None);
        let inner = ratatui::layout::Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_none());
    }

    #[test]
    fn cursor_position_returns_some_with_active_prompt() {
        let root = PathBuf::from("/tmp/dummy-cursor-some");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: String::new(),
        });
        let inner = ratatui::layout::Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_some());
    }

    #[test]
    fn handle_click_outside_area_returns_empty() {
        let root = PathBuf::from("/tmp/dummy-click-outside");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        let inner = ratatui::layout::Rect::new(0, 0, 20, 10);
        let effects = sidebar.handle_click(inner, 100, 100);
        assert!(effects.is_empty());
    }

    // ── handle_key tests ──────────────────────────────────────────────────────

    #[test]
    fn handle_key_moves_selection_with_j_and_k() {
        let root = create_non_repo_test_dir("git-handle-key-jk");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        let shortcuts = crate::config::ShortcutsConfig::default();
        sidebar.selected = 0;

        sidebar.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &shortcuts);
        let after_j = sidebar.selected;
        sidebar.handle_key(KeyCode::Char('k'), KeyModifiers::NONE, &shortcuts);
        let after_k = sidebar.selected;

        let item_count = sidebar.build_view().items.len();
        if item_count > 1 {
            assert_eq!(after_j, 1);
            assert_eq!(after_k, 0);
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handle_key_in_prompt_mode_types_and_cancels() {
        let root = PathBuf::from("/tmp/dummy-hk-prompt");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::CommitMessage,
            value: String::new(),
        });
        let shortcuts = crate::config::ShortcutsConfig::default();

        sidebar.handle_key(KeyCode::Char('a'), KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.prompt.as_ref().map(|p| p.value.as_str()), Some("a"));

        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.prompt.as_ref().map(|p| p.value.as_str()), Some(""));

        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &shortcuts);
        assert!(sidebar.prompt.is_none());
    }

    // ── Label / ID tests ──────────────────────────────────────────────────────

    #[test]
    fn command_label_includes_branch_when_repo_is_present() {
        let root = PathBuf::from("/tmp/dummy-label-git");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        assert_eq!(sidebar.command_label(), GIT_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.id(), GIT_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.label(), GIT_SIDEBAR_EXTENSION_ID);

        sidebar.repo = Some(GitRepositoryState {
            repo_root: root.clone(),
            branch: "main".to_string(),
            ahead: 0,
            behind: 0,
            branches: vec![],
            staged: vec![],
            unstaged: vec![],
        });
        assert!(sidebar.command_label().contains("main"));
    }

    #[test]
    fn git_view_selected_line_index_returns_correct_position() {
        let root = create_non_repo_test_dir("git-view-line-idx");
        let sidebar = GitSidebar::new(&root, None);
        let view = sidebar.build_view();
        assert!(!view.items.is_empty());
        let idx = view.selected_line_index(0);
        assert!(idx.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn on_activated_returns_non_empty_commands() {
        let root = create_non_repo_test_dir("git-on-activated");
        let mut sidebar = GitSidebar::new(&root, None, GitConfig::default());
        let effects = sidebar.on_activated();
        assert!(!effects.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn run_git_capture_fails_on_invalid_subcommand() {
        let dir = create_test_dir("git-capture-fail");
        let result = run_git_capture(&dir, ["invalid-subcommand-xyz"]);
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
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
