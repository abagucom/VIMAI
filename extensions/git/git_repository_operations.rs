macro_rules! git_repository_operations {
    () => {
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

    fn load_git_repository_state(&self, root: &Path) -> Result<Option<GitRepositoryState>, String> {
        if self.config.commands.status.is_empty() {
            return Ok(None);
        }

        let status_output = match execute_pipeline_with_env(
            &self.config.commands.status,
            None,
            &HashMap::new(),
            Some(root),
        ) {
            Ok(output) => output,
            Err(error) => return Err(error),
        };

        if status_output.trim().is_empty() && !status_output.contains(GIT_BRANCH_LINE_PREFIX) {
            return Ok(None);
        }

        let branches_output = execute_pipeline_with_env(
            &self.config.commands.branches,
            None,
            &HashMap::new(),
            Some(root),
        )
        .unwrap_or_default();

        Ok(Some(parse_git_status(root, &status_output, &branches_output)))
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

    };
}
