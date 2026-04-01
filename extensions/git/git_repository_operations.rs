macro_rules! git_repository_operations {
    () => {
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
            GIT_COMMIT_SUCCESS_MESSAGE,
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
            GIT_BRANCH_CREATE_SUCCESS_MESSAGE,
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
            GIT_CHECKOUT_SUCCESS_MESSAGE,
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

    fn load_git_repository_state(&self, root: &Path) -> Result<Option<GitRepositoryState>, String> {
        load_git_repository_state_with_config(&self.config, root)
    }

    fn stage_path(&mut self, relative_path: &str, repo_path: &Path) -> Vec<SidebarCommand> {
        let mut envs = HashMap::new();
        envs.insert("FILE".to_string(), relative_path.to_string());
        self.run_pipeline_action_with_env(
            repo_path,
            self.config.commands.add.clone(),
            envs,
            GIT_STAGE_SUCCESS_MESSAGE,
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
            GIT_UNSTAGE_SUCCESS_MESSAGE,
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
            success_fallback,
            true,
        )
    }

    fn run_pipeline_action_with_env(
        &mut self,
        repo_path: &Path,
        pipeline: Vec<String>,
        envs: HashMap<String, String>,
        success_fallback: &'static str,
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
    success_fallback: &'static str,
    clear_diff_preview: bool,
) -> GitBackgroundEvent {
    let result = execute_pipeline_with_env(&pipeline, None, &envs, Some(&repo_path));
    let status = result
        .as_ref()
        .ok()
        .map(|output| success_message(output, success_fallback));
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
