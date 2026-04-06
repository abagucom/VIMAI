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
        self.drain_background_events();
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
            format!("Git: {}/{} move, {} runs the selected action", _config.shortcuts.nav_down, _config.shortcuts.nav_up, _config.shortcuts.nav_open),
            format!("Git: {} on changed files stages or unstages them", _config.shortcuts.nav_open),
            format!("Git: {} or o opens the selected changed file", _config.shortcuts.nav_right),
            "Git: d toggles a diff preview for the selected changed file".to_string(),
            format!("Git: {} on a branch switches to it; new branch opens an inline prompt", _config.shortcuts.nav_open),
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
        self.drain_background_events();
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
        self.drain_background_events();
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
        self.selected = 0;
        self.scroll = 0;
        self.prompt = None;
        self.diff_preview = None;
        self.pending_commands.clear();
        self.background_in_progress = false;
        self.active_request_id = 0;
        self.next_request_id = 1;
        let refresh_commands = self.refresh_repository(None);
        self.pending_commands.extend(refresh_commands);
    }

    fn poll_background_commands(&mut self) -> Vec<SidebarCommand> {
        self.drain_background_events();
        self.take_pending_commands()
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
        GitAction::FetchAndMergeMainOrMaster,
        GitAction::StageAll,
        GitAction::UnstageAll,
        GitAction::Commit,
        GitAction::CommitAllModified,
        GitAction::CommitAll,
        GitAction::StageAllAndCommit,
        GitAction::UndoLastCommit,
        GitAction::UndoLastCommitAndUnstageAll,
        GitAction::UndoLastCommitHard,
        GitAction::RevertToLastCommit,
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
        GitAction::FetchAndMergeMainOrMaster => GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL,
        GitAction::StageAll => GIT_STAGE_ALL_LABEL,
        GitAction::UnstageAll => GIT_UNSTAGE_ALL_LABEL,
        GitAction::Commit => GIT_COMMIT_LABEL,
        GitAction::CommitAllModified => GIT_COMMIT_ALL_MODIFIED_LABEL,
        GitAction::CommitAll => GIT_COMMIT_ALL_LABEL,
        GitAction::StageAllAndCommit => GIT_STAGE_ALL_AND_COMMIT_LABEL,
        GitAction::UndoLastCommit => GIT_UNDO_LAST_COMMIT_LABEL,
        GitAction::UndoLastCommitAndUnstageAll => GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL,
        GitAction::UndoLastCommitHard => GIT_UNDO_LAST_COMMIT_HARD_LABEL,
        GitAction::RevertToLastCommit => GIT_REVERT_TO_LAST_COMMIT_LABEL,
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

fn parse_branches(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .map(|line| line.trim_start_matches('*').trim())
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn parse_branch_name(info: &str) -> String {
    let normalized = info
        .trim()
        .strip_prefix("No commits yet on ")
        .unwrap_or(info.trim());

    let branch = normalized
        .split("...")
        .next()
        .unwrap_or(normalized)
        .split('[')
        .next()
        .unwrap_or(normalized)
        .trim();

    if branch.is_empty() {
        GIT_DETACHED_BRANCH.to_string()
    } else {
        branch.to_string()
    }
}

fn parse_branch_tracking(info: &str) -> (usize, usize) {
    let mut ahead = 0;
    let mut behind = 0;

    let Some(start) = info.find('[') else {
        return (ahead, behind);
    };
    let Some(end) = info.rfind(']') else {
        return (ahead, behind);
    };

    for stat in info[start + 1..end].split(',').map(str::trim) {
        if let Some(value) = stat.strip_prefix(GIT_AHEAD_PREFIX) {
            ahead = value.parse().unwrap_or(0);
        } else if let Some(value) = stat.strip_prefix(GIT_BEHIND_PREFIX) {
            behind = value.parse().unwrap_or(0);
        }
    }

    (ahead, behind)
}

fn parse_status_path(path: &str) -> String {
    let path = path
        .rsplit_once(GIT_RENAME_SEPARATOR)
        .map(|(_, updated)| updated)
        .unwrap_or(path);
    path.trim().trim_matches('"').to_string()
}

fn parse_git_status(
    repo_root: &Path,
    status_output: &str,
    branches_output: &str,
) -> GitRepositoryState {
    let mut branch = GIT_DETACHED_BRANCH.to_string();
    let mut ahead = 0;
    let mut behind = 0;
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();

    for line in status_output.lines() {
        if let Some(info) = line.strip_prefix(GIT_BRANCH_LINE_PREFIX) {
            branch = parse_branch_name(info);
            (ahead, behind) = parse_branch_tracking(info);
            continue;
        }

        if line.len() < 3 {
            continue;
        }

        let status_code = &line[0..2];
        let file_status = GitFileStatus {
            relative_path: parse_status_path(&line[3..]),
            status_code: status_code.to_string(),
        };

        let staged_status = status_code.chars().next().unwrap_or(' ');
        let unstaged_status = status_code.chars().nth(1).unwrap_or(' ');

        if staged_status != ' ' && staged_status != '?' {
            staged.push(file_status.clone());
        }
        if unstaged_status != ' ' || staged_status == '?' {
            unstaged.push(file_status);
        }
    }

    GitRepositoryState {
        repo_root: repo_root.to_path_buf(),
        branch,
        ahead,
        behind,
        branches: parse_branches(branches_output),
        staged,
        unstaged,
    }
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

fn success_message(output: &str, fallback: &str) -> String {
    let line = output
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(fallback);
    format!("{GIT_STATUS_SUCCESS_PREFIX}{line}")
}
fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    crate::input::is_plain_text_input(modifiers)
}
