macro_rules! aicoder_sidebar_state {
    () => {
    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        aicoder_log("[on_activated] extension became active");
        vec![SidebarCommand::ClearError, SidebarCommand::SetStatus(CODER_READY_STATUS.to_string())]
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedCoderState {
            draft: self.draft.clone(),
            attachments: self
                .attachments
                .iter()
                .map(|path| self.display_path(path))
                .collect(),
            options: self.options.clone(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        aicoder_log(&format!("[restore_state] cwd: {:?}, state present: {}", cwd, state.is_some()));
        self.cwd = cwd.to_path_buf();
        self.roots = vec![cwd.to_path_buf()];
        self.draft.clear();
        self.attachments.clear();
        self.transcript.clear();
        self.scroll = 0;
        let Some(value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedCoderState>(value.clone()) else {
            aicoder_log("[restore_state] failed to deserialize state");
            return;
        };
        self.draft = persisted.draft;
        if !persisted.options.is_empty() {
            self.options = persisted.options;
            self.options.insert("thinking".to_string(), Value::Bool(self.use_thinking_model));
        }
        self.update_model_specific_options();
        self.attachments = persisted
            .attachments
            .into_iter()
            .filter_map(|path| self.resolve_workspace_path(&path, CODER_ATTACH_ERROR).ok())
            .filter(|path| path.is_file())
            .collect();
        aicoder_log(&format!("[restore_state] restored draft ({} chars) and {} attachments", self.draft.len(), self.attachments.len()));
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        if !roots.is_empty() {
            aicoder_log(&format!("[on_roots_changed] roots={:?}", roots));
            self.roots = roots;
        }
    }
    };
}
