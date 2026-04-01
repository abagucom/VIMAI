impl ExplorerSidebar {
    pub fn new(
        cwd: &Path,
        persisted: Option<&Value>,
        config: ExplorerConfig,
    ) -> Self {
        let mut sidebar = Self {
            config,
            roots: Vec::new(),
            open_files: Vec::new(),
            git_statuses: HashMap::new(),
            ai_commit_rx: None,
            ai_commit_logs: VecDeque::new(),
            ai_commit_in_progress: false,
            spinner_frame: 0,
            selected: 0,
            scroll: 0,
            expanded: BTreeSet::new(),
            create_mode: None,
            create_name: String::new(),
            new_prefix_pending: false,
        };
        if let Ok(abs_root) = execute_pipeline(&sidebar.config.commands.realpath, Some(cwd.to_string_lossy().to_string())) {
            sidebar.roots = vec![PathBuf::from(abs_root.trim())];
        } else {
            sidebar.roots = vec![cwd.to_path_buf()];
        }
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
        self.git_statuses = build_explorer_git_statuses(&self.roots, &self.open_files);
    }
    fn build_entries(&self) -> Vec<ExplorerEntry> {
        build_explorer_entries_with_commit_ui(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            self.ai_commit_in_progress,
            &self.ai_commit_logs,
            &self.config,
        )
    }
    fn push_ai_commit_log(&mut self, kind: ExplorerAiCommitLogKind, message: impl Into<String>) {
        self.ai_commit_logs.push_back(ExplorerAiCommitLogEntry {
            kind,
            message: message.into(),
        });
        while self.ai_commit_logs.len() > EXPLORER_AI_LOG_LIMIT {
            self.ai_commit_logs.pop_front();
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
            self.refresh_git_statuses();
            match result {
                Ok(messages) if messages.is_empty() => {
                    self.push_ai_commit_log(
                        ExplorerAiCommitLogKind::Info,
                        EXPLORER_NO_CHANGES_STATUS,
                    );
                    explorer_log(EXPLORER_NO_CHANGES_STATUS);
                }
                Ok(messages) if messages.len() == 1 => {
                    let status = format!("{EXPLORER_COMMIT_SUCCESS_PREFIX}{}", messages[0]);
                    self.push_ai_commit_log(ExplorerAiCommitLogKind::Info, status.clone());
                    explorer_log(&status);
                }
                Ok(messages) => {
                    let status = format!(
                        "{EXPLORER_COMMIT_SUCCESS_PREFIX}{} repositories",
                        messages.len()
                    );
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
            self.push_ai_commit_log(
                ExplorerAiCommitLogKind::Error,
                EXPLORER_AI_COMMIT_WORKER_DISCONNECTED_ERROR,
            );
            explorer_log(EXPLORER_AI_COMMIT_WORKER_DISCONNECTED_ERROR);
        }
    }
    fn stage_all_and_commit(&mut self) -> Vec<SidebarCommand> {
        if self.ai_commit_in_progress {
            return vec![SidebarCommand::SetStatus(
                EXPLORER_AI_ALREADY_RUNNING_STATUS.to_string(),
            )];
        }
        if !explorer_has_pending_git_changes(&self.git_statuses) {
            return vec![
                SidebarCommand::ClearError,
                SidebarCommand::SetStatus(EXPLORER_NO_CHANGES_STATUS.to_string()),
            ];
        }
        let repo_roots = collect_explorer_git_repo_roots(&self.roots, &self.open_files);
        if repo_roots.is_empty() {
            return vec![SidebarCommand::SetError(
                EXPLORER_NO_GIT_REPOSITORY_ERROR.to_string(),
            )];
        }
        if self.config.ai_commit.endpoint.trim().is_empty()
            || self.config.ai_commit.model.trim().is_empty()
        {
            return vec![SidebarCommand::SetError(
                EXPLORER_AI_COMMIT_CONFIG_ERROR.to_string(),
            )];
        }
        explorer_log(&format!("stage_all_and_commit roots={}", repo_roots.len()));
        self.ai_commit_logs.clear();
        self.ai_commit_in_progress = true;
        self.spinner_frame = 0;
        self.push_ai_commit_log(
            ExplorerAiCommitLogKind::Info,
            EXPLORER_AI_COMMIT_STARTED_STATUS,
        );
        let (tx, rx) = std::sync::mpsc::channel();
        self.ai_commit_rx = Some(rx);
        let ai_commit = self.config.ai_commit.clone();
        std::thread::spawn(move || {
            let result = commit_all_explorer_repositories(&repo_roots, &ai_commit, Some(&tx))
                .map_err(|error| error.to_string());
            let _ = tx.send(ExplorerAiCommitEvent::Finished(result));
        });
        vec![
            SidebarCommand::ClearError,
            SidebarCommand::SetStatus(EXPLORER_AI_COMMIT_STARTED_STATUS.to_string()),
        ]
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
                self.create_mode = None;
                self.create_name.clear();
                self.new_prefix_pending = false;
                vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }
    fn reveal_path(&mut self, path: &Path) {
        if let Ok(abs_path_str) = execute_pipeline(&self.config.commands.realpath, Some(path.to_string_lossy().to_string())) {
            let abs_path = PathBuf::from(abs_path_str.trim());
            if let Some(target_root) = self.roots.iter().find(|root| abs_path.starts_with(root)) {
                let mut current = abs_path.parent();
                while let Some(parent) = current {
                    if parent == target_root || !parent.starts_with(target_root) {
                        break;
                    }
                    self.expanded.insert(parent.to_path_buf());
                    current = parent.parent();
                }
                let entries = build_explorer_entries(
                    &self.roots,
                    &self.open_files,
                    MAX_EXPLORER_ITEMS,
                    &self.expanded,
                    &self.config,
                );
                if let Some(index) = entries.iter().position(|entry| match &entry.kind {
                    ExplorerEntryKind::Directory { item, .. } | ExplorerEntryKind::File { item, .. } => item.path == abs_path,
                    _ => false,
                }) {
                    self.selected = index;
                }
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
                        if let Ok(abs_parent_str) = execute_pipeline(&self.config.commands.realpath, Some(parent.to_string_lossy().to_string())) {
                            self.roots[root_idx] = PathBuf::from(abs_parent_str.trim());
                        } else {
                            self.roots[root_idx] = parent;
                        }
                        self.retain_expanded_in_root();
                        return vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone())];
                    }
                } else if let Some(parent) = item.path.parent() {
                    if let Some(p_idx) = entries.iter().position(|e| match &e.kind {
                        ExplorerEntryKind::Directory { item: d_item, root_index: d_root_index, .. } => d_item.path == parent && *d_root_index == root_idx,
                        _ => false,
                    }) {
                        self.selected = p_idx;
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
                vec![
                    SidebarCommand::SetWorkspaceRoots(self.roots.clone()),
                    SidebarCommand::ClearStatus,
                ]
            }
            ExplorerEntryKind::File { item, .. } => {
                self.open_path(item.path.clone(), true, true)
            }
            ExplorerEntryKind::AddRoot { root_index } => {
                let new_root = self.roots[*root_index].clone();
                self.roots.insert(root_index + 1, new_root);
                vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone()), SidebarCommand::ClearStatus]
            }
            ExplorerEntryKind::RemoveRoot { root_index } => {
                let root_idx = *root_index;
                // Capture current visual position as much as possible
                // When we remove a root, we want to stay at the same index if possible (points to the next tree)
                // or move to the previous tree if we were at the end.
                self.roots.remove(root_idx);
                
                // Build entries to see how many we have now
                let entries = self.build_entries();
                if !entries.is_empty() {
                    self.selected = self.selected.min(entries.len().saturating_sub(1));
                }
                
                vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone()), SidebarCommand::ClearStatus]
            }
                            ExplorerEntryKind::StageAllAndCommit => self.stage_all_and_commit(),
                            ExplorerEntryKind::Section { .. }
                            | ExplorerEntryKind::Spacer
                            | ExplorerEntryKind::AiCommitStatus
                            | ExplorerEntryKind::AiCommitLog { .. } => Vec::new(),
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
