use std::{
    any::Any,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::Command,
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, prelude::Position, text::Line};
use serde_json::Value;

use super::{contains_point, cursor_position_in_area, SidebarCommand, SidebarExtension};
use crate::config::ShortcutsConfig;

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
const GIT_EMPTY_STAGED: &str = "  No staged changes";
const GIT_EMPTY_UNSTAGED: &str = "  Working tree clean";
const GIT_EMPTY_BRANCHES: &str = "  No local branches";
const GIT_EMPTY_DIFF: &str = "  No diff preview selected";
const GIT_REFRESH_LABEL: &str = "refresh status";
const GIT_FETCH_LABEL: &str = "fetch";
const GIT_PULL_LABEL: &str = "pull --ff-only";
const GIT_PUSH_LABEL: &str = "push";
const GIT_STAGE_ALL_LABEL: &str = "stage all";
const GIT_UNSTAGE_ALL_LABEL: &str = "unstage all";
const GIT_COMMIT_LABEL: &str = "commit";
const GIT_NEW_BRANCH_LABEL: &str = "new branch";
const GIT_CLONE_LABEL: &str = "clone";
const GIT_CLONE_RECURSIVE_LABEL: &str = "clone --recursive";
const GIT_COMMIT_PROMPT_PREFIX: &str = "commit message: ";
const GIT_CLONE_PROMPT_PREFIX: &str = "clone target: ";
const GIT_BRANCH_PROMPT_PREFIX: &str = "new branch: ";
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
const GIT_REPOSITORY_MISSING_STATUS: &str = "git: no repository in current workspace";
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
    NewBranch,
    Clone,
    CloneRecursive,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum GitSelectableItem {
    Action(GitAction),
    Branch(String),
    StagedFile(String),
    UnstagedFile(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum GitPromptKind {
    CommitMessage,
    BranchName,
    Clone { recursive: bool },
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GitPromptState {
    kind: GitPromptKind,
    value: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GitFileStatus {
    relative_path: String,
    status_code: String,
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
    repo: Option<GitRepositoryState>,
    selected: usize,
    scroll: usize,
    prompt: Option<GitPromptState>,
    diff_preview: Option<GitDiffPreview>,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    let s = GitSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(GIT_SIDEBAR_EXTENSION_ID),
    );
    crate::extensions::extension_log(GIT_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl GitSidebar {
    pub fn new(cwd: &Path, persisted: Option<&Value>) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            repo: None,
            selected: 0,
            scroll: 0,
            prompt: None,
            diff_preview: None,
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
            GitSelectableItem::Action(action) => self.execute_action(action),
            GitSelectableItem::Branch(branch) => self.checkout_branch(&branch),
            GitSelectableItem::StagedFile(path) => self.unstage_path(&path),
            GitSelectableItem::UnstagedFile(path) => self.stage_path(&path),
        }
    }

    fn execute_action(&mut self, action: GitAction) -> Vec<SidebarCommand> {
        match action {
            GitAction::Refresh => {
                self.refresh_repository(Some(GIT_REFRESH_SUCCESS_MESSAGE.to_string()))
            }
            GitAction::Fetch => self.run_repo_command(
                [GIT_FETCH_ARG, GIT_ALL_ARG, GIT_PRUNE_ARG],
                GIT_FETCH_SUCCESS_MESSAGE,
            ),
            GitAction::Pull => {
                self.run_repo_command([GIT_PULL_ARG, GIT_FF_ONLY_ARG], GIT_PULL_SUCCESS_MESSAGE)
            }
            GitAction::Push => self.run_repo_command([GIT_PUSH_ARG], GIT_PUSH_SUCCESS_MESSAGE),
            GitAction::StageAll => {
                self.run_repo_command([GIT_ADD_ARG, GIT_ALL_ARG], GIT_STAGE_SUCCESS_MESSAGE)
            }
            GitAction::UnstageAll => {
                self.run_repo_command([GIT_RESET_ARG, GIT_HEAD_ARG], GIT_UNSTAGE_SUCCESS_MESSAGE)
            }
            GitAction::Commit => {
                if self.repo.as_ref().is_none_or(|repo| repo.staged.is_empty()) {
                    return vec![SidebarCommand::SetError(
                        GIT_COMMIT_REQUIRED_MESSAGE.to_string(),
                    )];
                }
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::CommitMessage,
                    value: String::new(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::NewBranch => {
                self.prompt = Some(GitPromptState {
                    kind: GitPromptKind::BranchName,
                    value: String::new(),
                });
                vec![SidebarCommand::ClearError, SidebarCommand::ClearStatus]
            }
            GitAction::Clone => self.start_clone_prompt(false),
            GitAction::CloneRecursive => self.start_clone_prompt(true),
        }
    }

    fn start_clone_prompt(&mut self, recursive: bool) -> Vec<SidebarCommand> {
        self.prompt = Some(GitPromptState {
            kind: GitPromptKind::Clone { recursive },
            value: String::new(),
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

        match prompt.kind {
            GitPromptKind::CommitMessage => self.commit_changes(&prompt.value),
            GitPromptKind::BranchName => self.create_branch(&prompt.value),
            GitPromptKind::Clone { recursive } => self.clone_repository(&prompt.value, recursive),
        }
    }

    fn open_selected_file(&mut self) -> Vec<SidebarCommand> {
        let view = self.build_view();
        if view.items.is_empty() {
            return Vec::new();
        }

        let selected = self.selected.min(view.items.len().saturating_sub(1));
        let relative_path = match &view.items[selected] {
            GitSelectableItem::StagedFile(path) | GitSelectableItem::UnstagedFile(path) => path,
            _ => return Vec::new(),
        };
        let Some(repo_root) = self.repo.as_ref().map(|repo| repo.repo_root.clone()) else {
            return Vec::new();
        };
        let path = repo_root.join(relative_path);
        vec![
            SidebarCommand::OpenFile {
                path,
                line_number: None,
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
        let (relative_path, staged) = match &view.items[selected] {
            GitSelectableItem::StagedFile(path) => (path.clone(), true),
            GitSelectableItem::UnstagedFile(path) => (path.clone(), false),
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

        let Some(repo_root) = self.repo.as_ref().map(|repo| repo.repo_root.clone()) else {
            return Vec::new();
        };
        match load_diff_preview(&repo_root, &relative_path, staged) {
            Ok(preview) => {
                self.diff_preview = Some(preview);
                vec![SidebarCommand::SetStatus(format!(
                    "{GIT_STATUS_SUCCESS_PREFIX}diff preview ready for {relative_path}"
                ))]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn commit_changes(&mut self, message: &str) -> Vec<SidebarCommand> {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            self.prompt = Some(GitPromptState {
                kind: GitPromptKind::CommitMessage,
                value: String::new(),
            });
            return vec![SidebarCommand::SetError(
                GIT_COMMIT_MESSAGE_REQUIRED.to_string(),
            )];
        }

        let Some(repo_root) = self.repo.as_ref().map(|repo| repo.repo_root.clone()) else {
            return vec![SidebarCommand::SetError(
                GIT_REPOSITORY_MISSING_STATUS.to_string(),
            )];
        };

        match run_git_capture(&repo_root, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, trimmed]) {
            Ok(output) => {
                self.refresh_repository(Some(success_message(&output, GIT_COMMIT_SUCCESS_MESSAGE)))
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn create_branch(&mut self, branch_name: &str) -> Vec<SidebarCommand> {
        let trimmed = branch_name.trim();
        if trimmed.is_empty() {
            self.prompt = Some(GitPromptState {
                kind: GitPromptKind::BranchName,
                value: String::new(),
            });
            return vec![SidebarCommand::SetError(
                GIT_BRANCH_NAME_REQUIRED.to_string(),
            )];
        }

        self.run_repo_command(
            [GIT_CHECKOUT_ARG, GIT_SWITCH_CREATE_ARG, trimmed],
            GIT_BRANCH_CREATE_SUCCESS_MESSAGE,
        )
    }

    fn checkout_branch(&mut self, branch_name: &str) -> Vec<SidebarCommand> {
        if self
            .repo
            .as_ref()
            .is_some_and(|repo| repo.branch == branch_name)
        {
            return vec![SidebarCommand::SetStatus(format!(
                "{GIT_STATUS_SUCCESS_PREFIX}already on {branch_name}"
            ))];
        }

        self.run_repo_command(
            [GIT_CHECKOUT_ARG, branch_name],
            GIT_CHECKOUT_SUCCESS_MESSAGE,
        )
    }

    fn clone_repository(&mut self, value: &str, recursive: bool) -> Vec<SidebarCommand> {
        let Ok((repository, target_dir)) = parse_clone_request(value) else {
            self.prompt = Some(GitPromptState {
                kind: GitPromptKind::Clone { recursive },
                value: value.to_string(),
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

        match run_git_capture(&self.cwd, args) {
            Ok(output) => {
                self.refresh_repository(Some(success_message(&output, GIT_CLONE_SUCCESS_MESSAGE)))
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn run_repo_command<I, S>(&mut self, args: I, fallback: &str) -> Vec<SidebarCommand>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let Some(repo_root) = self.repo.as_ref().map(|repo| repo.repo_root.clone()) else {
            return vec![SidebarCommand::SetError(
                GIT_REPOSITORY_MISSING_STATUS.to_string(),
            )];
        };

        match run_git_capture(&repo_root, args) {
            Ok(output) => self.refresh_repository(Some(success_message(&output, fallback))),
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn stage_path(&mut self, relative_path: &str) -> Vec<SidebarCommand> {
        self.run_repo_command(
            [
                OsString::from(GIT_ADD_ARG),
                OsString::from(GIT_PATH_SEPARATOR_ARG),
                OsString::from(relative_path),
            ],
            GIT_STAGE_SUCCESS_MESSAGE,
        )
    }

    fn unstage_path(&mut self, relative_path: &str) -> Vec<SidebarCommand> {
        self.run_repo_command(
            [
                OsString::from(GIT_RESET_ARG),
                OsString::from(GIT_HEAD_ARG),
                OsString::from(GIT_PATH_SEPARATOR_ARG),
                OsString::from(relative_path),
            ],
            GIT_UNSTAGE_SUCCESS_MESSAGE,
        )
    }

    fn refresh_repository(&mut self, message: Option<String>) -> Vec<SidebarCommand> {
        match load_git_repository_state(&self.cwd) {
            Ok(repo) => {
                self.repo = repo;
                self.prompt = None;
                self.scroll = 0;
                self.diff_preview = None;
                self.clamp_selection();
                let status_message = message.unwrap_or_else(|| self.default_status_message());
                vec![
                    SidebarCommand::ClearError,
                    SidebarCommand::SetStatus(status_message),
                ]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn clamp_selection(&mut self) {
        let total = self.build_view().items.len();
        self.selected = if total == 0 {
            0
        } else {
            self.selected.min(total.saturating_sub(1))
        };
    }

    fn default_status_message(&self) -> String {
        match &self.repo {
            Some(repo) => format!(
                "{GIT_STATUS_SUCCESS_PREFIX}{} | {} staged | {} changed",
                repo.branch,
                repo.staged.len(),
                repo.unstaged.len()
            ),
            None => GIT_REPOSITORY_MISSING_STATUS.to_string(),
        }
    }

    fn build_view(&self) -> GitView {
        let mut view = GitView::default();
        view.push_text(GIT_TITLE);

        if let Some(prompt) = &self.prompt {
            view.push_text(build_prompt_line(prompt));
        }

        if let Some(repo) = &self.repo {
            view.push_text(format!(
                "{GIT_REPO_PREFIX}{}",
                display_repo_name(&repo.repo_root)
            ));
            view.push_text(format!(
                "{GIT_BRANCH_PREFIX}{}{}",
                repo.branch,
                build_remote_summary(repo.ahead, repo.behind)
            ));
            view.push_text(GIT_ACTIONS_HEADER);
            for action in repo_actions() {
                let index = view.items.len();
                view.push_selectable(
                    GitSelectableItem::Action(action),
                    action_label(action).to_string(),
                    self.selected == index,
                );
            }
            view.push_text(GIT_BRANCHES_HEADER);
            if repo.branches.is_empty() {
                view.push_text(GIT_EMPTY_BRANCHES);
            } else {
                for branch in &repo.branches {
                    let index = view.items.len();
                    let label = if branch == &repo.branch {
                        format!("* {branch}")
                    } else {
                        branch.clone()
                    };
                    view.push_selectable(
                        GitSelectableItem::Branch(branch.clone()),
                        label,
                        self.selected == index,
                    );
                }
            }
            view.push_text(GIT_STAGED_HEADER);
            if repo.staged.is_empty() {
                view.push_text(GIT_EMPTY_STAGED);
            } else {
                for file in &repo.staged {
                    let index = view.items.len();
                    view.push_selectable(
                        GitSelectableItem::StagedFile(file.relative_path.clone()),
                        format!("[{}] {}", file.status_code, file.relative_path),
                        self.selected == index,
                    );
                }
            }
            view.push_text(GIT_UNSTAGED_HEADER);
            if repo.unstaged.is_empty() {
                view.push_text(GIT_EMPTY_UNSTAGED);
            } else {
                for file in &repo.unstaged {
                    let index = view.items.len();
                    view.push_selectable(
                        GitSelectableItem::UnstagedFile(file.relative_path.clone()),
                        format!("[{}] {}", file.status_code, file.relative_path),
                        self.selected == index,
                    );
                }
            }
        } else {
            view.push_text(format!("{GIT_WORKSPACE_PREFIX}{}", self.cwd.display()));
            view.push_text(GIT_NO_REPOSITORY_LINE);
            view.push_text(GIT_ACTIONS_HEADER);
            for action in outside_repo_actions() {
                let index = view.items.len();
                view.push_selectable(
                    GitSelectableItem::Action(action),
                    action_label(action).to_string(),
                    self.selected == index,
                );
            }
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
        match &self.repo {
            Some(repo) => format!("git {}", repo.branch),
            None => GIT_SIDEBAR_EXTENSION_ID.to_string(),
        }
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

    fn help_lines(&self, _shortcuts: &ShortcutsConfig) -> Vec<String> {
        vec![
            "Git: j/k or arrows move, Enter runs the selected action".to_string(),
            "Git: Enter on changed files stages or unstages them".to_string(),
            "Git: Right or o opens the selected changed file".to_string(),
            "Git: d toggles a diff preview for the selected changed file".to_string(),
            "Git: Enter on a branch switches to it; new branch opens an inline prompt".to_string(),
            "Git: clone prompt accepts '<repo-url> [directory]'".to_string(),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        crate::extensions::extension_log(GIT_SIDEBAR_EXTENSION_ID, &format!("handle_key: {:?} {:?}", code, modifiers));
        if self.prompt.is_some() {
            return match code {
                KeyCode::Esc => self.cancel_prompt(),
                KeyCode::Enter => self.submit_prompt(),
                KeyCode::Backspace => {
                    if let Some(prompt) = &mut self.prompt {
                        prompt.value.pop();
                    }
                    Vec::new()
                }
                KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                    if let Some(prompt) = &mut self.prompt {
                        prompt.value.push(value);
                    }
                    Vec::new()
                }
                _ => Vec::new(),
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

    fn restore_state(&mut self, cwd: &Path, _state: Option<&Value>) {
        self.cwd = cwd.to_path_buf();
        self.repo = load_git_repository_state(cwd).ok().flatten();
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

fn repo_actions() -> [GitAction; 8] {
    [
        GitAction::Refresh,
        GitAction::Fetch,
        GitAction::Pull,
        GitAction::Push,
        GitAction::StageAll,
        GitAction::UnstageAll,
        GitAction::Commit,
        GitAction::NewBranch,
    ]
}

fn outside_repo_actions() -> [GitAction; 3] {
    [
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
        GitAction::NewBranch => GIT_NEW_BRANCH_LABEL,
        GitAction::Clone => GIT_CLONE_LABEL,
        GitAction::CloneRecursive => GIT_CLONE_RECURSIVE_LABEL,
    }
}

fn prompt_prefix(kind: &GitPromptKind) -> &'static str {
    match kind {
        GitPromptKind::CommitMessage => GIT_COMMIT_PROMPT_PREFIX,
        GitPromptKind::BranchName => GIT_BRANCH_PROMPT_PREFIX,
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

fn load_git_repository_state(cwd: &Path) -> io::Result<Option<GitRepositoryState>> {
    let repo_root = match run_git_capture(cwd, [GIT_REV_PARSE_ARG, GIT_SHOW_TOPLEVEL_ARG]) {
        Ok(output) => PathBuf::from(output.trim()),
        Err(_) => return Ok(None),
    };
    let status_output = run_git_capture(
        &repo_root,
        [GIT_STATUS_ARG, GIT_PORCELAIN_ARG, GIT_BRANCH_STATUS_ARG],
    )?;
    let branches_output = run_git_capture(&repo_root, [GIT_BRANCH_ARG, GIT_BRANCHES_FORMAT_ARG])?;
    Ok(Some(parse_git_status(
        &repo_root,
        &status_output,
        &branches_output,
    )))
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
    let output = run_git_capture(repo_root, args)?;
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

fn run_git_capture<I, S>(cwd: &Path, args: I) -> io::Result<String>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut command = Command::new(GIT_BINARY);
    command.current_dir(cwd);
    for arg in args {
        command.arg(arg.into());
    }

    let output = command.output()?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        return Ok(if stdout.is_empty() { stderr } else { stdout });
    }

    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(io::Error::other(message))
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
            .map(|repo| repo.branch.clone())
            .expect("repository branch should be available");
        let create_effects = sidebar.execute_action(GitAction::NewBranch);
        assert!(create_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearStatus)));
        if let Some(prompt) = &mut sidebar.prompt {
            prompt.value = "feature/test".to_string();
        }
        let _ = sidebar.submit_prompt();

        assert_eq!(
            sidebar.repo.as_ref().map(|repo| repo.branch.as_str()),
            Some("feature/test")
        );
        assert!(sidebar
            .repo
            .as_ref()
            .is_some_and(|repo| repo.branches.iter().any(|branch| branch == "feature/test")));

        let branch_effects = sidebar.checkout_branch(&original_branch);
        assert!(branch_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(GIT_STATUS_SUCCESS_PREFIX))));

        let head = run_git_capture(
            &root,
            [GIT_REV_PARSE_ARG, GIT_REV_PARSE_HEAD_ARG, GIT_HEAD_ARG],
        )
        .expect("git rev-parse should succeed");
        assert_eq!(head.trim(), original_branch);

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

    #[test]
    fn git_sidebar_stages_and_commits_changes() {
        let root = create_test_repo("git-stage-commit");
        fs::write(root.join("main.rs"), "fn main() {}\n").expect("fixture should be written");

        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(
            sidebar.repo.as_ref().map(|repo| repo.unstaged.len()),
            Some(1)
        );

        let stage_effects = sidebar.execute_action(GitAction::StageAll);
        assert!(stage_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert_eq!(sidebar.repo.as_ref().map(|repo| repo.staged.len()), Some(1));

        let commit_effects = sidebar.execute_action(GitAction::Commit);
        assert!(commit_effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::ClearStatus)));
        if let Some(prompt) = &mut sidebar.prompt {
            prompt.value = TEST_MESSAGE.to_string();
        }
        let _ = sidebar.submit_prompt();

        assert_eq!(sidebar.repo.as_ref().map(|repo| repo.staged.len()), Some(0));
        assert_eq!(
            sidebar.repo.as_ref().map(|repo| repo.unstaged.len()),
            Some(0)
        );

        let log_output =
            run_git_capture(&root, [GIT_LOG_ARG, GIT_LOG_ONELINE_ARG, GIT_LOG_LIMIT_ARG])
                .expect("git log should succeed");
        assert!(log_output.contains(TEST_MESSAGE));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_sidebar_clone_recursive_clones_local_repository() {
        let source = create_test_repo("git-clone-source");
        fs::write(source.join("README.md"), "hello\n").expect("source fixture should be written");
        run_git_capture(&source, [GIT_ADD_ARG, GIT_ALL_ARG]).expect("source add should succeed");
        run_git_capture(&source, [GIT_COMMIT_ARG, GIT_MESSAGE_ARG, TEST_MESSAGE])
            .expect("source commit should succeed");

        let workspace = create_test_dir("git-clone-workspace");
        let mut sidebar = GitSidebar::new(&workspace, None);
        sidebar.prompt = Some(GitPromptState {
            kind: GitPromptKind::Clone { recursive: true },
            value: format!("{} cloned-repo", source.display()),
        });

        let effects = sidebar.submit_prompt();
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(GIT_STATUS_SUCCESS_PREFIX))));
        assert!(workspace.join("cloned-repo").join(".git").is_dir());

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&workspace);
    }

    #[test]
    fn git_sidebar_default_status_message_basics() {
        let root = PathBuf::from("/tmp/dummy-git");
        let mut sidebar = GitSidebar::new(&root, None);
        assert_eq!(sidebar.default_status_message(), GIT_REPOSITORY_MISSING_STATUS);
        
        sidebar.repo = Some(GitRepositoryState {
            repo_root: root,
            branch: "main".to_string(),
            ahead: 0,
            behind: 0,
            branches: vec!["main".to_string()],
            staged: vec![],
            unstaged: vec![],
        });
        assert!(sidebar.default_status_message().contains("main"));
    }
}
