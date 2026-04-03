impl ExplorerSidebar {
    pub fn new(
        cwd: &Path,
        persisted: Option<&Value>,
        config: ExplorerConfig,
    ) -> Self {
        let (refresh_tx, refresh_rx) = mpsc::channel();
        let mut sidebar = Self {
            config,
            roots: Vec::new(),
            open_files: Vec::new(),
            cached_entries: Vec::new(),
            git_statuses: HashMap::new(),
            ai_commit_rx: None,
            refresh_tx,
            refresh_rx,
            next_refresh_id: 1,
            active_refresh_id: 0,
            refresh_in_progress: false,
            ai_commit_logs: VecDeque::new(),
            ai_commit_in_progress: false,
            background_action_label: EXPLORER_AI_PROCESSING_LABEL.to_string(),
            spinner_frame: 0,
            action_root_index: 0,
            selected: 0,
            scroll: 0,
            expanded: BTreeSet::new(),
            expanded_git_actions: BTreeSet::new(),
            confirmation: None,
            create_mode: None,
            create_name: String::new(),
            new_prefix_pending: false,
        };
        sidebar.roots = vec![canonicalize_explorer_path(cwd)];
        if let Some(value) = persisted {
            sidebar.restore_state(cwd, Some(value));
        } else {
            let root = sidebar.roots[0].clone();
            sidebar.expanded.insert(root);
            sidebar.retain_expanded_in_root();
            sidebar.refresh_git_statuses();
        }
        sidebar
    }
    fn refresh_git_statuses(&mut self) {
        self.schedule_refresh();
    }
    fn build_entries(&self) -> Vec<ExplorerEntry> {
        build_explorer_entries_from_cache(
            &self.cached_entries,
            &self.roots,
            &self.expanded_git_actions,
            self.ai_commit_in_progress,
            &self.ai_commit_logs,
        )
    }
    fn update_action_root_index(&mut self) {
        if self.roots.is_empty() {
            self.action_root_index = 0;
            return;
        }
        let next_root_index = {
            let entries = self.build_entries();
            if entries.is_empty() {
                None
            } else {
                let selected = self.selected.min(entries.len().saturating_sub(1));
                match &entries[selected].kind {
                    ExplorerEntryKind::Directory { root_index, .. }
                    | ExplorerEntryKind::File { root_index, .. }
                    | ExplorerEntryKind::GitActionsToggle { root_index }
                    | ExplorerEntryKind::AddRoot { root_index }
                    | ExplorerEntryKind::RemoveRoot { root_index }
                    | ExplorerEntryKind::StageAllAndCommit { root_index }
                    | ExplorerEntryKind::UndoLastCommit { root_index }
                    | ExplorerEntryKind::UndoLastCommitAndUnstageAll { root_index }
                    | ExplorerEntryKind::UndoLastCommitHard { root_index }
                    | ExplorerEntryKind::RevertToLastCommit { root_index }
                    | ExplorerEntryKind::FetchAndMergeMainOrMaster { root_index } => Some(*root_index),
                    ExplorerEntryKind::OpenEditor { path, .. } => self
                        .roots
                        .iter()
                        .enumerate()
                        .filter(|(_, root)| path.starts_with(root.as_path()))
                        .max_by_key(|(_, root)| root.components().count())
                        .map(|(index, _)| index),
                    ExplorerEntryKind::Section { .. }
                    | ExplorerEntryKind::Spacer => None,
                }
            }
        };
        self.action_root_index = next_root_index
            .unwrap_or(self.action_root_index)
            .min(self.roots.len().saturating_sub(1));
    }
    fn toggle_git_actions(&mut self, root_index: usize) -> Vec<SidebarCommand> {
        if self.expanded_git_actions.contains(&root_index) {
            self.expanded_git_actions.remove(&root_index);
        } else {
            self.expanded_git_actions.insert(root_index);
        }
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }
    fn current_action_scope_root(&self) -> Option<PathBuf> {
        self.roots
            .get(self.action_root_index)
            .cloned()
            .or_else(|| self.roots.first().cloned())
    }
    fn current_action_repo_roots(&self) -> BTreeSet<PathBuf> {
        let Some(scope_root) = self.current_action_scope_root() else {
            return BTreeSet::new();
        };
        let scoped_open_files = self
            .open_files
            .iter()
            .filter(|path| path.starts_with(scope_root.as_path()))
            .cloned()
            .collect::<Vec<PathBuf>>();
        collect_explorer_git_repo_roots(std::slice::from_ref(&scope_root), &scoped_open_files)
    }
    fn request_confirmation(&mut self, action: ExplorerConfirmationAction) -> Vec<SidebarCommand> {
        if self.ai_commit_in_progress {
            return vec![SidebarCommand::SetStatus(
                EXPLORER_BACKGROUND_ACTION_ALREADY_RUNNING_STATUS.to_string(),
            )];
        }
        self.confirmation = Some(ExplorerConfirmationState {
            action,
            root_index: self.action_root_index,
        });
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }
    fn cancel_confirmation(&mut self) -> Vec<SidebarCommand> {
        self.confirmation = None;
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }
    fn confirm_pending_action(&mut self) -> Vec<SidebarCommand> {
        let Some(confirmation) = self.confirmation.take() else {
            return Vec::new();
        };
        self.action_root_index = confirmation.root_index.min(self.roots.len().saturating_sub(1));
        match confirmation.action {
            ExplorerConfirmationAction::UndoLastCommit => self.execute_undo_last_commit(),
            ExplorerConfirmationAction::UndoLastCommitAndUnstageAll => {
                self.execute_undo_last_commit_and_unstage_all()
            }
            ExplorerConfirmationAction::UndoLastCommitHard => {
                self.execute_undo_last_commit_hard()
            }
            ExplorerConfirmationAction::RevertToLastCommit => self.execute_revert_to_last_commit(),
        }
    }
    fn push_ai_commit_log(&mut self, kind: ExplorerAiCommitLogKind, message: impl Into<String>) {
        self.ai_commit_logs.push_back(ExplorerAiCommitLogEntry {
            kind,
            message: message.into(),
        });
        if EXPLORER_AI_LOG_LIMIT > 0 {
            while self.ai_commit_logs.len() > EXPLORER_AI_LOG_LIMIT {
                self.ai_commit_logs.pop_front();
            }
        }
    }
    fn drain_ai_commit_events(&mut self) {
        let mut pending_logs = Vec::new();
        let mut finished = None;
        let mut disconnected = false;
        if let Some(rx) = &self.ai_commit_rx {
            loop {
                match rx.try_recv() {
                    Ok(ExplorerAiCommitEvent::Log(log)) => {
                        pending_logs.push(log);
                    }
                    Ok(ExplorerAiCommitEvent::Finished(result)) => {
                        finished = Some(result);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for log in pending_logs {
            self.push_ai_commit_log(log.kind, log.message);
        }
        if let Some(result) = finished {
            self.ai_commit_in_progress = false;
            self.ai_commit_rx = None;
            self.background_action_label = EXPLORER_AI_PROCESSING_LABEL.to_string();
            self.schedule_refresh();
            match result {
                Ok(status) => {
                    self.push_ai_commit_log(ExplorerAiCommitLogKind::Info, status.clone());
                    explorer_log(&status);
                }
                Err(error) => {
                    self.push_ai_commit_log(ExplorerAiCommitLogKind::Error, error.clone());
                    explorer_log(&format!("background commit error: {error}"));
                }
            }
            return;
        }
        if disconnected && self.ai_commit_in_progress {
            self.ai_commit_in_progress = false;
            self.ai_commit_rx = None;
            self.background_action_label = EXPLORER_AI_PROCESSING_LABEL.to_string();
            self.push_ai_commit_log(
                ExplorerAiCommitLogKind::Error,
                EXPLORER_AI_COMMIT_WORKER_DISCONNECTED_ERROR,
            );
            explorer_log(EXPLORER_AI_COMMIT_WORKER_DISCONNECTED_ERROR);
        }
    }

    fn schedule_refresh(&mut self) {
        let request_id = self.next_refresh_id;
        self.next_refresh_id = self.next_refresh_id.saturating_add(1);
        self.active_refresh_id = request_id;
        self.refresh_in_progress = true;

        let roots = self.roots.clone();
        let open_files = self.open_files.clone();
        let expanded = self.expanded.clone();
        let config = self.config.clone();
        let tx = self.refresh_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.handle_refresh_event(run_explorer_refresh_job(
                request_id,
                roots,
                open_files,
                expanded,
                config,
            ));
            return;
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_explorer_refresh_job(
                request_id,
                roots,
                open_files,
                expanded,
                config,
            ));
        });
    }

    fn drain_refresh_events(&mut self) {
        while let Ok(event) = self.refresh_rx.try_recv() {
            self.handle_refresh_event(event);
        }
    }

    fn handle_refresh_event(&mut self, event: ExplorerRefreshEvent) {
        match event {
            ExplorerRefreshEvent::Refreshed {
                request_id,
                entries,
                git_statuses,
            } => {
                if request_id < self.active_refresh_id {
                    return;
                }
                self.refresh_in_progress = false;
                self.active_refresh_id = request_id;
                self.cached_entries = entries;
                self.git_statuses = git_statuses;
                if !self.cached_entries.is_empty() {
                    self.selected = self.selected.min(self.cached_entries.len().saturating_sub(1));
                } else {
                    self.selected = 0;
                }
                self.update_action_root_index();
            }
        }
    }
    fn start_background_action<F>(
        &mut self,
        started_status: &'static str,
        processing_label: &'static str,
        action_name: &'static str,
        work: F,
    ) -> Vec<SidebarCommand>
    where
        F: FnOnce(&std::sync::mpsc::Sender<ExplorerAiCommitEvent>) -> io::Result<String>
            + Send
            + 'static,
    {
        if self.ai_commit_in_progress {
            return vec![SidebarCommand::SetStatus(
                EXPLORER_BACKGROUND_ACTION_ALREADY_RUNNING_STATUS.to_string(),
            )];
        }
        explorer_log(&format!("{action_name} started"));
        self.ai_commit_logs.clear();
        self.ai_commit_in_progress = true;
        self.background_action_label = processing_label.to_string();
        self.spinner_frame = 0;
        self.push_ai_commit_log(ExplorerAiCommitLogKind::Info, started_status);
        let (tx, rx) = std::sync::mpsc::channel();
        self.ai_commit_rx = Some(rx);
        std::thread::spawn(move || {
            let result = work(&tx).map_err(|error| error.to_string());
            let _ = tx.send(ExplorerAiCommitEvent::Finished(result));
        });
        vec![
            SidebarCommand::ClearError,
            SidebarCommand::SetStatus(started_status.to_string()),
        ]
    }
    fn stage_all_and_commit(&mut self) -> Vec<SidebarCommand> {
        if !explorer_has_pending_git_changes(&self.git_statuses) {
            return vec![
                SidebarCommand::ClearError,
                SidebarCommand::SetStatus(EXPLORER_NO_CHANGES_STATUS.to_string()),
            ];
        }
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        if self.config.ai_commit.endpoint.trim().is_empty()
            || self.config.ai_commit.model.trim().is_empty()
        {
            return vec![SidebarCommand::SetError(
                EXPLORER_AI_COMMIT_CONFIG_ERROR.to_string(),
            )];
        }
        let ai_commit = self.config.ai_commit.clone();
        self.start_background_action(
            EXPLORER_AI_COMMIT_STARTED_STATUS,
            EXPLORER_AI_PROCESSING_LABEL,
            "stage_all_and_commit",
            move |tx| commit_all_explorer_repositories(&repo_roots, &ai_commit, Some(tx)),
        )
    }
    fn undo_last_commit(&mut self) -> Vec<SidebarCommand> {
        self.request_confirmation(ExplorerConfirmationAction::UndoLastCommit)
    }
    fn execute_undo_last_commit(&mut self) -> Vec<SidebarCommand> {
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        self.start_background_action(
            EXPLORER_UNDO_LAST_COMMIT_STARTED_STATUS,
            EXPLORER_UNDO_LAST_COMMIT_PROCESSING_LABEL,
            "undo_last_commit",
            move |tx| undo_last_commit_for_explorer_repositories(
                &repo_roots,
                ExplorerUndoLastCommitMode::Soft,
                Some(tx),
            ),
        )
    }
    fn undo_last_commit_and_unstage_all(&mut self) -> Vec<SidebarCommand> {
        self.request_confirmation(ExplorerConfirmationAction::UndoLastCommitAndUnstageAll)
    }
    fn execute_undo_last_commit_and_unstage_all(&mut self) -> Vec<SidebarCommand> {
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        self.start_background_action(
            EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_STARTED_STATUS,
            EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_PROCESSING_LABEL,
            "undo_last_commit_and_unstage_all",
            move |tx| undo_last_commit_for_explorer_repositories(
                &repo_roots,
                ExplorerUndoLastCommitMode::Mixed,
                Some(tx),
            ),
        )
    }
    fn undo_last_commit_hard(&mut self) -> Vec<SidebarCommand> {
        self.request_confirmation(ExplorerConfirmationAction::UndoLastCommitHard)
    }
    fn execute_undo_last_commit_hard(&mut self) -> Vec<SidebarCommand> {
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        self.start_background_action(
            EXPLORER_UNDO_LAST_COMMIT_HARD_STARTED_STATUS,
            EXPLORER_UNDO_LAST_COMMIT_HARD_PROCESSING_LABEL,
            "undo_last_commit_hard",
            move |tx| undo_last_commit_for_explorer_repositories(
                &repo_roots,
                ExplorerUndoLastCommitMode::Hard,
                Some(tx),
            ),
        )
    }
    fn revert_to_last_commit(&mut self) -> Vec<SidebarCommand> {
        self.request_confirmation(ExplorerConfirmationAction::RevertToLastCommit)
    }
    fn execute_revert_to_last_commit(&mut self) -> Vec<SidebarCommand> {
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        self.start_background_action(
            EXPLORER_REVERT_TO_LAST_COMMIT_STARTED_STATUS,
            EXPLORER_REVERT_TO_LAST_COMMIT_PROCESSING_LABEL,
            "revert_to_last_commit",
            move |tx| revert_explorer_repositories_to_last_commit(&repo_roots, Some(tx)),
        )
    }
    fn fetch_and_merge_main_or_master(&mut self) -> Vec<SidebarCommand> {
        let repo_roots = self.current_action_repo_roots();
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_IN_SELECTED_TREE_ERROR.to_string(),
            )];
        }
        self.start_background_action(
            EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_STARTED_STATUS,
            EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_PROCESSING_LABEL,
            "fetch_and_merge_main_or_master",
            move |tx| fetch_and_merge_main_or_master_for_explorer_repositories(&repo_roots, Some(tx)),
        )
    }
    fn start_create(&mut self, mode: ExplorerCreateMode) -> Vec<SidebarCommand> {
        self.new_prefix_pending = false;
        self.create_mode = Some(mode);
        self.create_name.clear();
        match self.create_target_directory() {
            Ok(_) => vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError],
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }
    fn cancel_create(&mut self) -> Vec<SidebarCommand> {
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }
    fn create_target_directory(&self) -> io::Result<PathBuf> {
        let entries = self.build_entries();
        if entries.is_empty() {
            return self.roots.first().cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound));
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::Directory { item, .. } => Ok(item.path.clone()),
            ExplorerEntryKind::File { item, .. } => {
                item.path.parent().map(Path::to_path_buf).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            }
            _ => {
                self.roots.first().cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            }
        }
    }
    fn submit_create(&mut self) -> Vec<SidebarCommand> {
        let Some(mode) = self.create_mode else {
            return Vec::new();
        };
        let target_directory = match self.create_target_directory() {
            Ok(path) => path,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };
        match create_explorer_entry(&target_directory, mode, &self.create_name, &self.config) {
            Ok(_) => {
                self.reveal_path(&target_directory.join(&self.create_name));
                self.schedule_refresh();
                self.create_mode = None;
                self.create_name.clear();
                self.new_prefix_pending = false;
                vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }
    fn reveal_path(&mut self, path: &Path) {
        let abs_path = canonicalize_explorer_path(path);
        if let Some(target_root) = self.roots.iter().find(|root| abs_path.starts_with(root)) {
            let mut current = abs_path.parent();
            while let Some(parent) = current {
                if parent == target_root || !parent.starts_with(target_root) {
                    break;
                }
                self.expanded.insert(parent.to_path_buf());
                current = parent.parent();
            }
        }
    }
    fn move_selection(&mut self, delta: isize) {
        let entries = self.build_entries();
        if entries.is_empty() {
            self.selected = 0;
            return;
        }
        let max_index = entries.len().saturating_sub(1) as isize;
        self.selected = (self.selected as isize + delta).clamp(0, max_index) as usize;
        self.update_action_root_index();
    }
    fn open_parent_directory(&mut self) -> Vec<SidebarCommand> {
        let entries = self.build_entries();
        if entries.is_empty() {
            return Vec::new();
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::Directory { item, root_index, .. } | ExplorerEntryKind::File { item, root_index, .. } => {
                let root_idx = *root_index;
                if &item.path == &self.roots[root_idx] {
                    if let Some(parent) = self.roots[root_idx].parent().map(Path::to_path_buf) {
                        self.roots[root_idx] = canonicalize_explorer_path(&parent);
                        self.retain_expanded_in_root();
                        self.expanded_git_actions.clear();
                        self.schedule_refresh();
                        return vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone())];
                    }
                } else if let Some(parent) = item.path.parent() {
                    if let Some(p_idx) = entries.iter().position(|e| match &e.kind {
                        ExplorerEntryKind::Directory { item: d_item, root_index: d_root_index, .. } => d_item.path == parent && *d_root_index == root_idx,
                        _ => false,
                    }) {
                        self.selected = p_idx;
                        self.update_action_root_index();
                    }
                }
            }
            _ => {}
        }
        vec![SidebarCommand::ClearStatus]
    }
    fn open_selected_item(&mut self) -> Vec<SidebarCommand> {
        let entries = self.build_entries();
        if entries.is_empty() {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::OpenEditor { path, .. } => {
                self.open_path(path.clone(), true, true)
            }
            ExplorerEntryKind::Directory { item, root_index, .. } => {
                let root_idx = *root_index;
                self.roots[root_idx] = item.path.clone();
                self.expanded.insert(item.path.clone());
                // self.selected = 0; // Don't reset selection when updating one root? Or reset to the root's index?
                self.retain_expanded_in_root();
                self.expanded_git_actions.clear();
                vec![
                    SidebarCommand::SetWorkspaceRoots(self.roots.clone()),
                    SidebarCommand::ClearStatus,
                ]
            }
            ExplorerEntryKind::File { item, .. } => {
                self.open_path(item.path.clone(), true, true)
            }
            ExplorerEntryKind::GitActionsToggle { root_index } => {
                self.action_root_index = *root_index;
                self.toggle_git_actions(*root_index)
            }
            ExplorerEntryKind::AddRoot { root_index } => {
                let new_root = self.roots[*root_index].clone();
                self.roots.insert(root_index + 1, new_root);
                self.expanded_git_actions.clear();
                vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone()), SidebarCommand::ClearStatus]
            }
            ExplorerEntryKind::RemoveRoot { root_index } => {
                let root_idx = *root_index;
                // Capture current visual position as much as possible
                // When we remove a root, we want to stay at the same index if possible (points to the next tree)
                // or move to the previous tree if we were at the end.
                self.roots.remove(root_idx);
                self.expanded_git_actions.clear();
                
                // Build entries to see how many we have now
                let entries = self.build_entries();
                if !entries.is_empty() {
                    self.selected = self.selected.min(entries.len().saturating_sub(1));
                }
                
                vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone()), SidebarCommand::ClearStatus]
            }
                            ExplorerEntryKind::StageAllAndCommit { root_index } => {
                                self.action_root_index = *root_index;
                                self.stage_all_and_commit()
                            }
                            ExplorerEntryKind::UndoLastCommit { root_index } => {
                                self.action_root_index = *root_index;
                                self.undo_last_commit()
                            }
                            ExplorerEntryKind::UndoLastCommitAndUnstageAll { root_index } => {
                                self.action_root_index = *root_index;
                                self.undo_last_commit_and_unstage_all()
                            }
                            ExplorerEntryKind::UndoLastCommitHard { root_index } => {
                                self.action_root_index = *root_index;
                                self.undo_last_commit_hard()
                            }
                            ExplorerEntryKind::RevertToLastCommit { root_index } => {
                                self.action_root_index = *root_index;
                                self.revert_to_last_commit()
                            }
                            ExplorerEntryKind::FetchAndMergeMainOrMaster { root_index } => {
                                self.action_root_index = *root_index;
                                self.fetch_and_merge_main_or_master()
                            }
                            ExplorerEntryKind::Section { .. }
                            | ExplorerEntryKind::Spacer => Vec::new(),
        }
    }
    fn open_selected_item_without_focus(&mut self) -> Vec<SidebarCommand> {
                        let entries = self.build_entries();
        if entries.is_empty() {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::OpenEditor { path, .. } => self.open_path(path.clone(), false, true),
            ExplorerEntryKind::Directory { .. } => self.expand_selected_directory(),
            ExplorerEntryKind::File { item, .. } => self.open_path(item.path.clone(), false, true),
            _ => Vec::new(),
        }
    }
    fn preview_selected_item(&self) -> Vec<SidebarCommand> {
        let entries = self.build_entries();
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match entries.get(selected).map(|entry| &entry.kind) {
            Some(ExplorerEntryKind::OpenEditor { path, .. }) => {
                self.open_path(path.clone(), false, false)
            }
            Some(ExplorerEntryKind::File { item, .. }) => {
                self.open_path(item.path.clone(), false, false)
            }
            _ => vec![SidebarCommand::ClearStatus],
        }
    }
    fn open_path(&self, path: PathBuf, focus: bool, add_to_open_editors: bool) -> Vec<SidebarCommand> {
        vec![
            SidebarCommand::OpenFile {
                path,
                line_number: None,
                focus,
                add_to_open_editors,
            },
            SidebarCommand::ClearStatus,
        ]
    }
    fn toggle_directory(&mut self) -> Vec<SidebarCommand> {
        let entries = self.build_entries();
        if entries.is_empty() { return Vec::new(); }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        if let ExplorerEntryKind::Directory { item, .. } = &entries[selected].kind {
            if self.expanded.contains(&item.path) {
                self.expanded.remove(&item.path);
            } else {
                self.expanded.insert(item.path.clone());
            }
            self.schedule_refresh();
        }
        vec![SidebarCommand::ClearStatus]
    }
    fn expand_selected_directory(&mut self) -> Vec<SidebarCommand> {
        let entries = self.build_entries();
        if entries.is_empty() {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        if let ExplorerEntryKind::Directory { item, .. } = &entries[selected].kind {
            self.expanded.insert(item.path.clone());
            self.schedule_refresh();
        }
        vec![SidebarCommand::ClearStatus]
    }
    fn open_or_expand_selected_item(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &ExplorerShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        if matches_key_combo(code, modifiers, "enter") {
            return self.open_selected_item();
        }
        if !matches_key_combo(code, modifiers, "right")
            && !matches_shortcut_bindings(code, modifiers, &shortcuts.tree_open)
        {
            return Vec::new();
        }
        self.open_selected_item_without_focus()
    }
    fn retain_expanded_in_root(&mut self) {
        self.expanded.retain(|path| self.roots.iter().any(|root| path.starts_with(root)));
    }
}

fn run_explorer_refresh_job(
    request_id: u64,
    roots: Vec<PathBuf>,
    open_files: Vec<PathBuf>,
    expanded: BTreeSet<PathBuf>,
    config: ExplorerConfig,
) -> ExplorerRefreshEvent {
    let git_statuses = build_explorer_git_statuses(&roots, &open_files);
    let entries = build_explorer_base_entries(
        &roots,
        &open_files,
        MAX_EXPLORER_ITEMS,
        &expanded,
        &config,
    );
    ExplorerRefreshEvent::Refreshed {
        request_id,
        entries,
        git_statuses,
    }
}
