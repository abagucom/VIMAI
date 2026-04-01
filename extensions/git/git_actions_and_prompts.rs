macro_rules! git_actions_and_prompts {
    () => {
    pub fn new(cwd: &Path, persisted: Option<&Value>) -> Self {
        Self::new_with_config(cwd, persisted, GitConfig::default())
    }

    pub fn new_with_config(cwd: &Path, persisted: Option<&Value>, config: GitConfig) -> Self {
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
                add_to_open_editors: true,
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

    };
}
