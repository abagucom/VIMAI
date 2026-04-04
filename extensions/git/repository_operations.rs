macro_rules! git_repository_operations {
    () => {
    fn stage_all_and_commit(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        let repo_roots = std::iter::once(repo_path.to_path_buf()).collect();
        let ai_commit = self.ai_commit.clone();
        self.run_git_automation_action(
            GIT_AI_COMMIT_STARTED_STATUS,
            true,
            move || {
                let result = commit_all_repositories(
                    &repo_roots,
                    &ai_commit,
                    Some(&log_git_sidebar_automation_message),
                    GIT_AUTOMATION_MESSAGES,
                )?;
                Ok(format_git_commit_all_status(&result))
            },
        )
    }

    fn undo_last_commit(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        self.run_git_undo_last_commit_action(
            repo_path,
            GitUndoLastCommitMode::Soft,
            GIT_UNDO_LAST_COMMIT_STARTED_STATUS,
        )
    }

    fn undo_last_commit_and_unstage_all(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        self.run_git_undo_last_commit_action(
            repo_path,
            GitUndoLastCommitMode::Mixed,
            GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_STARTED_STATUS,
        )
    }

    fn undo_last_commit_hard(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        self.run_git_undo_last_commit_action(
            repo_path,
            GitUndoLastCommitMode::Hard,
            GIT_UNDO_LAST_COMMIT_HARD_STARTED_STATUS,
        )
    }

    fn run_git_undo_last_commit_action(
        &mut self,
        repo_path: &Path,
        mode: GitUndoLastCommitMode,
        started_status: &'static str,
    ) -> Vec<SidebarCommand> {
        let repo_roots = std::iter::once(repo_path.to_path_buf()).collect();
        self.run_git_automation_action(started_status, true, move || {
            let result = undo_last_commit_for_repositories(
                &repo_roots,
                mode,
                Some(&log_git_sidebar_automation_message),
                GIT_AUTOMATION_MESSAGES,
            )?;
            Ok(format_git_undo_last_commit_status(&result, mode))
        })
    }

    fn revert_to_last_commit(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        let repo_roots = std::iter::once(repo_path.to_path_buf()).collect();
        self.run_git_automation_action(
            GIT_REVERT_TO_LAST_COMMIT_STARTED_STATUS,
            true,
            move || {
                let result = revert_repositories_to_last_commit(
                    &repo_roots,
                    Some(&log_git_sidebar_automation_message),
                    GIT_AUTOMATION_MESSAGES,
                )?;
                Ok(format_git_revert_to_last_commit_status(&result))
            },
        )
    }

    fn fetch_and_merge_main_or_master(&mut self, repo_path: &Path) -> Vec<SidebarCommand> {
        let repo_roots = std::iter::once(repo_path.to_path_buf()).collect();
        self.run_git_automation_action(
            GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_STARTED_STATUS,
            true,
            move || {
                let result = fetch_and_merge_main_or_master_for_repositories(
                    &repo_roots,
                    Some(&log_git_sidebar_automation_message),
                    GIT_AUTOMATION_MESSAGES,
                )?;
                Ok(format_git_fetch_and_merge_status(&result))
            },
        )
    }

    fn run_git_automation_action<F>(
        &mut self,
        started_status: &'static str,
        clear_diff_preview: bool,
        work: F,
    ) -> Vec<SidebarCommand>
    where
        F: FnOnce() -> io::Result<String> + Send + 'static,
    {
        if self.background_in_progress {
            return vec![SidebarCommand::SetStatus(
                GIT_BACKGROUND_ACTION_ALREADY_RUNNING_STATUS.to_string(),
            )];
        }

        self.prompt = None;
        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.background_in_progress = true;

        let roots = self.roots.clone();
        let config = self.config.clone();
        let tx = self.background_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_background_event(build_git_refresh_event_from_result(
                request_id,
                roots,
                config,
                work(),
                clear_diff_preview,
            ));
            return self.take_pending_commands();
        }

        std::thread::spawn(move || {
            let _ = tx.send(build_git_refresh_event_from_result(
                request_id,
                roots,
                config,
                work(),
                clear_diff_preview,
            ));
        });

        vec![
            SidebarCommand::ClearError,
            SidebarCommand::SetStatus(started_status.to_string()),
        ]
    }

    fn load_diff_preview(&mut self, repo_root: &Path, relative_path: &str, staged: bool) -> Vec<SidebarCommand> {
        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.background_in_progress = true;

        let config = self.config.clone();
        let repo_root = repo_root.to_path_buf();
        let relative_path = relative_path.to_string();
        let tx = self.background_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_background_event(run_git_diff_job(
                request_id,
                config,
                repo_root,
                relative_path,
                staged,
            ));
            return self.take_pending_commands();
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_git_diff_job(
                request_id,
                config,
                repo_root,
                relative_path,
                staged,
            ));
        });

        vec![SidebarCommand::ClearError]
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
        self.run_pipeline_action_with_env(
            repo_root,
            pipeline.to_vec(),
            envs,
            GIT_COMMIT_SUCCESS_MESSAGE.to_string(),
            true,
        )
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
        self.run_pipeline_action_with_env(
            repo_path,
            self.config.commands.branch_create.clone(),
            envs,
            GIT_BRANCH_CREATE_SUCCESS_MESSAGE.to_string(),
            true,
        )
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
        self.run_pipeline_action_with_env(
            repo_path,
            self.config.commands.checkout.clone(),
            envs,
            GIT_CHECKOUT_SUCCESS_MESSAGE.to_string(),
            true,
        )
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

        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.background_in_progress = true;

        let cwd = self.cwd.clone();
        let roots = self.roots.clone();
        let config = self.config.clone();
        let tx = self.background_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_background_event(run_git_clone_job(
                request_id,
                cwd,
                roots,
                config,
                args,
            ));
            return self.take_pending_commands();
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_git_clone_job(request_id, cwd, roots, config, args));
        });

        vec![SidebarCommand::ClearError]
    }

    fn stage_path(&mut self, relative_path: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());
        self.run_pipeline_action_with_env(
            repo_path,
            self.config.commands.add.clone(),
            envs,
            GIT_STAGE_SUCCESS_MESSAGE.to_string(),
            true,
        )
    }

    fn unstage_path(&mut self, relative_path: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());

        self.run_pipeline_action_with_env(
            repo_path,
            self.config.commands.reset.clone(),
            envs,
            GIT_UNSTAGE_SUCCESS_MESSAGE.to_string(),
            true,
        )
    }

    fn refresh_repository(&mut self, message: Option<String>) -> Vec<SidebarCommand> {
        self.prompt = None;
        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.background_in_progress = true;

        let roots = self.roots.clone();
        let config = self.config.clone();
        let tx = self.background_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_background_event(run_git_refresh_job(request_id, roots, config, message));
            return self.take_pending_commands();
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_git_refresh_job(request_id, roots, config, message));
        });

        vec![SidebarCommand::ClearError]
    }

    fn clamp_selection(&mut self) {
        let total = self.build_view().items.len();
        self.selected = if total == 0 {
            0
        } else {
            self.selected.min(total.saturating_sub(1))
        };
    }

    #[cfg(test)]
    fn default_status_message(&self) -> String {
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
            GIT_REPOSITORY_MISSING_STATUS.to_string()
        }
    }

    fn run_repo_pipeline_action(
        &mut self,
        repo_path: &Path,
        pipeline: Vec<String>,
        success_fallback: &str,
    ) -> Vec<SidebarCommand> {
        self.run_pipeline_action_with_env(
            repo_path,
            pipeline,
            HashMap::new(),
            success_fallback.to_string(),
            true,
        )
    }

    fn run_pipeline_action_with_env(
        &mut self,
        repo_path: &Path,
        pipeline: Vec<String>,
        envs: HashMap<String, String>,
        success_fallback: String,
        clear_diff_preview: bool,
    ) -> Vec<SidebarCommand> {
        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.background_in_progress = true;

        let repo_path = repo_path.to_path_buf();
        let roots = self.roots.clone();
        let config = self.config.clone();
        let tx = self.background_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_background_event(run_git_pipeline_job(
                request_id,
                repo_path,
                pipeline,
                envs,
                roots,
                config,
                success_fallback,
                clear_diff_preview,
            ));
            return self.take_pending_commands();
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_git_pipeline_job(
                request_id,
                repo_path,
                pipeline,
                envs,
                roots,
                config,
                success_fallback,
                clear_diff_preview,
            ));
        });

        vec![SidebarCommand::ClearError]
    }

    fn drain_background_events(&mut self) {
        while let Ok(event) = self.background_rx.try_recv() {
            self.handle_background_event(event);
        }
    }

    fn handle_background_event(&mut self, event: GitBackgroundEvent) {
        match event {
            GitBackgroundEvent::Refreshed {
                request_id,
                repos,
                status,
                error,
                clear_diff_preview,
            } => {
                if request_id < self.active_request_id {
                    return;
                }
                self.active_request_id = request_id;
                self.background_in_progress = false;
                self.repos = repos;
                if clear_diff_preview {
                    self.diff_preview = None;
                }
                self.clamp_selection();
                match error {
                    Some(error) => self.pending_commands.push(SidebarCommand::SetError(error)),
                    None => self.pending_commands.push(SidebarCommand::ClearError),
                }
                if let Some(status) = status {
                    self.pending_commands.push(SidebarCommand::SetStatus(status));
                }
            }
            GitBackgroundEvent::DiffLoaded {
                request_id,
                preview,
                status,
                error,
            } => {
                if request_id < self.active_request_id {
                    return;
                }
                self.active_request_id = request_id;
                self.background_in_progress = false;
                self.diff_preview = preview;
                match error {
                    Some(error) => self.pending_commands.push(SidebarCommand::SetError(error)),
                    None => self.pending_commands.push(SidebarCommand::ClearError),
                }
                if let Some(status) = status {
                    self.pending_commands.push(SidebarCommand::SetStatus(status));
                }
            }
        }
    }

    fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    };
}

fn load_git_repository_state_with_config(
    config: &GitConfig,
    root: &Path,
) -> Result<Option<GitRepositoryState>, String> {
    if config.commands.status.is_empty() {
        return Ok(None);
    }

    let status_output = execute_pipeline_with_env(
        &config.commands.status,
        None,
        &HashMap::new(),
        Some(root),
    )?;

    if status_output.trim().is_empty() && !status_output.contains(GIT_BRANCH_LINE_PREFIX) {
        return Ok(None);
    }

    let branches_output = execute_pipeline_with_env(
        &config.commands.branches,
        None,
        &HashMap::new(),
        Some(root),
    )
    .unwrap_or_default();

    Ok(Some(parse_git_status(root, &status_output, &branches_output)))
}

fn load_git_repositories(
    roots: &[PathBuf],
    config: &GitConfig,
) -> HashMap<PathBuf, Option<GitRepositoryState>> {
    let mut repos = HashMap::new();
    for root in roots {
        repos.insert(
            root.clone(),
            load_git_repository_state_with_config(config, root).ok().flatten(),
        );
    }
    repos
}

fn load_git_diff_preview_with_config(
    config: &GitConfig,
    repo_root: &Path,
    relative_path: &str,
    staged: bool,
) -> Result<GitDiffPreview, String> {
    let pipeline = if staged {
        &config.commands.diff_staged
    } else {
        &config.commands.diff
    };

    if pipeline.is_empty() {
        return Err("Diff command not configured".to_string());
    }

    let mut envs = HashMap::new();
    envs.insert("FILE".to_string(), relative_path.to_string());
    let output = execute_pipeline_with_env(pipeline, None, &envs, Some(repo_root))?;
    Ok(GitDiffPreview {
        title: format!("{} ({})", relative_path, if staged { "staged" } else { "unstaged" }),
        lines: output
            .lines()
            .take(GIT_DIFF_MAX_LINES)
            .map(|line| line.to_string())
            .collect(),
    })
}

fn run_git_refresh_job(
    request_id: u64,
    roots: Vec<PathBuf>,
    config: GitConfig,
    message: Option<String>,
) -> GitBackgroundEvent {
    let status = message.or_else(|| Some(format!("Refreshed {} roots", roots.len())));
    GitBackgroundEvent::Refreshed {
        request_id,
        repos: load_git_repositories(&roots, &config),
        status,
        error: None,
        clear_diff_preview: true,
    }
}

fn run_git_pipeline_job(
    request_id: u64,
    repo_path: PathBuf,
    pipeline: Vec<String>,
    envs: HashMap<String, String>,
    roots: Vec<PathBuf>,
    config: GitConfig,
    success_fallback: String,
    clear_diff_preview: bool,
) -> GitBackgroundEvent {
    let result = execute_pipeline_with_env(&pipeline, None, &envs, Some(&repo_path));
    let status = result
        .as_ref()
        .ok()
        .map(|output| success_message(output, &success_fallback));
    let error = result.err();
    GitBackgroundEvent::Refreshed {
        request_id,
        repos: load_git_repositories(&roots, &config),
        status,
        error,
        clear_diff_preview,
    }
}

fn run_git_clone_job(
    request_id: u64,
    cwd: PathBuf,
    roots: Vec<PathBuf>,
    config: GitConfig,
    args: Vec<OsString>,
) -> GitBackgroundEvent {
    let mut cmd = Command::new(GIT_BINARY);
    cmd.current_dir(&cwd);
    cmd.args(args);
    let result = cmd.output().map_err(|error| error.to_string()).and_then(|output| {
        if output.status.success() {
            Ok(success_message(
                &String::from_utf8_lossy(&output.stdout),
                GIT_CLONE_SUCCESS_MESSAGE,
            ))
        } else {
            Err(String::from_utf8_lossy(&output.stderr).to_string())
        }
    });
    GitBackgroundEvent::Refreshed {
        request_id,
        repos: load_git_repositories(&roots, &config),
        status: result.clone().ok(),
        error: result.err(),
        clear_diff_preview: true,
    }
}

fn run_git_diff_job(
    request_id: u64,
    config: GitConfig,
    repo_root: PathBuf,
    relative_path: String,
    staged: bool,
) -> GitBackgroundEvent {
    match load_git_diff_preview_with_config(&config, &repo_root, &relative_path, staged) {
        Ok(preview) => GitBackgroundEvent::DiffLoaded {
            request_id,
            preview: Some(preview),
            status: Some(format!(
                "{GIT_STATUS_SUCCESS_PREFIX}diff preview ready for {relative_path}"
            )),
            error: None,
        },
        Err(error) => GitBackgroundEvent::DiffLoaded {
            request_id,
            preview: None,
            status: None,
            error: Some(error),
        },
    }
}

fn log_git_sidebar_automation_message(kind: GitAiCommitLogKind, message: &str) {
    crate::extensions::extension_log(
        GIT_SIDEBAR_EXTENSION_ID,
        &format!("{}{}", git_ai_commit_log_prefix(kind), message),
    );
}

fn format_git_commit_all_status(result: &GitCommitAllResult) -> String {
    if result.commit_messages.is_empty() {
        GIT_NO_CHANGES_STATUS.to_string()
    } else if result.commit_messages.len() == 1 {
        format!("{GIT_COMMIT_SUCCESS_PREFIX}{}", result.commit_messages[0])
    } else {
        format!("{GIT_COMMIT_SUCCESS_PREFIX}{} repositories", result.commit_messages.len())
    }
}

fn format_git_undo_last_commit_status(
    result: &GitRepositoryListResult,
    mode: GitUndoLastCommitMode,
) -> String {
    if result.repositories.len() == 1 {
        let repo = result.repositories[0].display().to_string();
        return match mode {
            GitUndoLastCommitMode::Soft => format!("git: undid last commit on {repo}"),
            GitUndoLastCommitMode::Mixed => {
                format!("git: undid last commit and unstaged changes on {repo}")
            }
            GitUndoLastCommitMode::Hard => {
                format!("git: undid last commit and discarded changes on {repo}")
            }
        };
    }
    match mode {
        GitUndoLastCommitMode::Soft => {
            format!("git: undid last commit on {} repositories", result.repositories.len())
        }
        GitUndoLastCommitMode::Mixed => format!(
            "git: undid last commit and unstaged changes on {} repositories",
            result.repositories.len(),
        ),
        GitUndoLastCommitMode::Hard => format!(
            "git: undid last commit and discarded changes on {} repositories",
            result.repositories.len(),
        ),
    }
}

fn format_git_revert_to_last_commit_status(result: &GitRepositoryListResult) -> String {
    if result.repositories.len() == 1 {
        return format!(
            "git: reverted {} to last commit",
            result.repositories[0].display(),
        );
    }
    format!(
        "git: reverted {} repositories to last commit",
        result.repositories.len(),
    )
}

fn format_git_fetch_and_merge_status(result: &GitFetchMergeResult) -> String {
    if result.merged_targets.len() == 1 {
        return format!("git: merged {} into current branch", result.merged_targets[0]);
    }
    format!(
        "git: merged main/master into {} repositories",
        result.merged_targets.len(),
    )
}

fn build_git_refresh_event_from_result(
    request_id: u64,
    roots: Vec<PathBuf>,
    config: GitConfig,
    result: io::Result<String>,
    clear_diff_preview: bool,
) -> GitBackgroundEvent {
    let status = result.as_ref().ok().cloned();
    let error = result.err().map(|error| error.to_string());
    GitBackgroundEvent::Refreshed {
        request_id,
        repos: load_git_repositories(&roots, &config),
        status,
        error,
        clear_diff_preview,
    }
}
