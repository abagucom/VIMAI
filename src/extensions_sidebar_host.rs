impl SidebarHost {
    pub fn new(
        cwd: &Path,
        persisted: &crate::state::PersistedState,
        config: &crate::config::Config,
    ) -> Self {
        let mut host = Self {
            active_view: normalize_sidebar_view_id(&persisted.sidebar_active_view),
            nav_selected_view: normalize_sidebar_view_id(&persisted.sidebar_active_view),
            view_order: Vec::new(),
            views: BTreeMap::new(),
            open_files: BTreeSet::new(),
            workspace_roots: vec![cwd.to_path_buf()],
        };

        register_generated_extensions(&mut host, cwd, persisted, config);

        if host.active_view.is_empty() {
            host.active_view = normalize_sidebar_view_id(&config.commands.sidebar_default);
        }

        if !host.views.contains_key(&host.active_view) {
            host.active_view = host.view_order.first().cloned().unwrap_or_default();
        }
        if !host.views.contains_key(&host.nav_selected_view) || host.nav_selected_view.is_empty() {
            host.nav_selected_view = host.active_view.clone();
        }
        host
    }

    fn register(&mut self, extension: Box<dyn SidebarExtension>) {
        let id = extension.id().to_string();
        if !self.view_order.iter().any(|value| value == &id) {
            self.view_order.push(id.clone());
        }
        self.views.insert(id, extension);
    }

    pub fn notify_open_files_changed(&mut self, files: Vec<PathBuf>) {
        for extension in self.views.values_mut() {
            extension.on_open_files_changed(files.clone());
        }
    }

    pub fn notify_roots_changed(&mut self, roots: Vec<PathBuf>) {
        for extension in self.views.values_mut() {
            extension.on_roots_changed(roots.clone());
        }
    }

    pub fn reset(&mut self, cwd: &Path) {
        for extension in self.views.values_mut() {
            extension.restore_state(cwd, None);
        }
        self.active_view = self.view_order.first().cloned().unwrap_or_default();
        self.nav_selected_view = self.active_view.clone();
        self.open_files.clear();
        self.workspace_roots = vec![cwd.to_path_buf()];
        self.notify_open_files_changed(Vec::new());
        self.notify_roots_changed(self.workspace_roots.clone());
    }

    pub fn track_open_file(&mut self, path: &Path, add_to_open_editors: bool) {
        if !add_to_open_editors {
            return;
        }

        self.open_files.insert(path.to_path_buf());
        self.notify_open_files_changed(self.open_file_paths());
    }

    pub fn has_open_file(&self, path: &Path) -> bool {
        self.open_files.contains(path)
    }

    pub fn set_workspace_roots(&mut self, roots: Vec<PathBuf>) {
        self.workspace_roots = roots;
        self.notify_roots_changed(self.workspace_roots.clone());
    }

    pub fn workspace_roots(&self) -> &[PathBuf] {
        &self.workspace_roots
    }

    pub fn workspace_root_count(&self) -> usize {
        self.workspace_roots.len()
    }

    pub fn active_view_id(&self) -> &str {
        &self.active_view
    }

    pub fn nav_selected_view_id(&self) -> &str {
        &self.nav_selected_view
    }

    pub fn active_label(&self) -> &str {
        self.current_extension()
            .map(|extension| extension.label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.label())
            })
            .unwrap_or("")
    }

    pub fn nav_command_label(&self) -> String {
        let label = self
            .views
            .get(&self.nav_selected_view)
            .map(|extension| extension.label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.label())
            })
            .unwrap_or("");
        format!("nav {label}")
    }

    pub fn active_command_label(&self) -> String {
        self.current_extension()
            .map(|extension| extension.command_label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.command_label())
            })
            .unwrap_or_default()
    }

    pub fn nav_lines(&self) -> Vec<String> {
        self.view_order
            .iter()
            .filter_map(|view_id| {
                self.views.get(view_id).map(|extension| {
                    let selected_marker = if view_id == &self.nav_selected_view {
                        ">"
                    } else {
                        " "
                    };
                    let active_marker = if view_id == &self.active_view {
                        "*"
                    } else {
                        " "
                    };
                    format!("{selected_marker}{active_marker} {}", extension.label())
                })
            })
            .collect()
    }

    pub fn active_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.current_extension()
            .map(|extension| extension.render_lines(width))
            .unwrap_or_default()
    }

    pub fn active_scroll(&self) -> usize {
        self.current_extension()
            .map(|extension| extension.scroll())
            .unwrap_or(0)
    }

    pub fn update_active_viewport(&mut self, inner: Rect) {
        if let Some(extension) = self.current_extension_mut() {
            extension.update_viewport(inner);
        }
    }

    pub fn active_cursor_position(&self, inner: Rect) -> Option<Position> {
        self.current_extension()
            .and_then(|extension| extension.cursor_position(inner))
    }

    pub fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &config.shortcuts;
        let mut lines = vec![format!(
            "Nav pane: {} up | {} down | {} opens selected sidebar",
            &shortcuts.nav_up, &shortcuts.nav_down, &shortcuts.nav_open
        )];
        for view_id in &self.view_order {
            if let Some(extension) = self.views.get(view_id) {
                lines.extend(extension.help_lines(config));
            }
        }
        lines
    }

    pub fn handle_nav_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarEffect> {
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            self.move_nav_selection(-1);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            self.move_nav_selection(1);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_page_up) {
            self.move_nav_selection(-5);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_page_down) {
            self.move_nav_selection(5);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_open) {
            return self.activate_selected_view();
        }
        Vec::new()
    }

    pub fn handle_active_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarEffect> {
        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.handle_key(code, modifiers, config);
        self.resolve_commands(commands)
    }

    pub fn handle_nav_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarEffect> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }

        let selected = row.saturating_sub(inner.y) as usize;
        if let Some(view_id) = self.view_order.get(selected) {
            self.nav_selected_view = view_id.clone();
            return self.activate_selected_view();
        }
        Vec::new()
    }

    pub fn handle_active_click(
        &mut self,
        inner: Rect,
        column: u16,
        row: u16,
    ) -> Vec<SidebarEffect> {
        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.handle_click(inner, column, row);
        self.resolve_commands(commands)
    }

    pub fn persisted_active_view(&self) -> String {
        self.active_view.clone()
    }

    pub fn persisted_extension_state(&self) -> BTreeMap<String, Value> {
        self.view_order
            .iter()
            .filter_map(|view_id| {
                self.views.get(view_id).and_then(|extension| {
                    extension
                        .persist_state()
                        .map(|state| (view_id.clone(), state))
                })
            })
            .collect()
    }

    pub fn view_ids(&self) -> Vec<String> {
        self.view_order.clone()
    }

    pub fn extension<T: 'static>(&self, id: &str) -> Option<&T> {
        self.views
            .get(id)
            .and_then(|extension| extension.as_any().downcast_ref::<T>())
    }

    pub fn extension_mut<T: 'static>(&mut self, id: &str) -> Option<&mut T> {
        self.views
            .get_mut(id)
            .and_then(|extension| extension.as_any_mut().downcast_mut::<T>())
    }

    fn move_nav_selection(&mut self, delta: isize) {
        if self.view_order.is_empty() {
            return;
        }

        let current_index = self
            .view_order
            .iter()
            .position(|view_id| view_id == &self.nav_selected_view)
            .unwrap_or(0) as isize;
        let next_index = (current_index + delta)
            .clamp(0, self.view_order.len().saturating_sub(1) as isize)
            as usize;
        self.nav_selected_view = self.view_order[next_index].clone();
    }

    fn activate_selected_view(&mut self) -> Vec<SidebarEffect> {
        let view_id = self.nav_selected_view.clone();
        self.activate_view(&view_id)
    }

    fn open_file_paths(&self) -> Vec<PathBuf> {
        self.open_files.iter().cloned().collect()
    }

    fn activate_view(&mut self, view_id: &str) -> Vec<SidebarEffect> {
        if !self.views.contains_key(view_id) {
            return Vec::new();
        }

        self.active_view = view_id.to_string();
        self.nav_selected_view = self.active_view.clone();

        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.on_activated();
        self.resolve_commands(commands)
    }

    fn resolve_commands(&mut self, commands: Vec<SidebarCommand>) -> Vec<SidebarEffect> {
        let mut effects = Vec::new();
        let mut pending = commands;

        while let Some(command) = pending.pop() {
            match command {
                SidebarCommand::ActivateView(view_id) => {
                    let mut activation_effects = self.activate_view(&view_id);
                    pending.extend(activation_effects.drain(..).map(sidebar_effect_to_command));
                }
                SidebarCommand::OpenFile {
                    path,
                    line_number,
                    focus,
                    add_to_open_editors,
                } => {
                    effects.push(SidebarEffect::OpenFile {
                        path,
                        line_number,
                        focus,
                        add_to_open_editors,
                    });
                }
                SidebarCommand::SetStatus(message) => {
                    effects.push(SidebarEffect::SetStatus(Some(message)));
                }
                SidebarCommand::ClearStatus => effects.push(SidebarEffect::SetStatus(None)),
                SidebarCommand::SetError(message) => {
                    effects.push(SidebarEffect::SetError(Some(message)));
                }
                SidebarCommand::ClearError => effects.push(SidebarEffect::SetError(None)),
                SidebarCommand::FocusTarget => effects.push(SidebarEffect::FocusTarget),
                SidebarCommand::SetWorkspacePath(path) => {
                    effects.push(SidebarEffect::SetWorkspacePath(path));
                }
                SidebarCommand::SetWorkspaceRoots(roots) => {
                    effects.push(SidebarEffect::SetWorkspaceRoots(roots));
                }
                SidebarCommand::RunCommand { pane_id, command } => {
                    effects.push(SidebarEffect::RunCommand { pane_id, command });
                }
            }
        }

        effects
    }

    fn current_extension(&self) -> Option<&dyn SidebarExtension> {
        self.views.get(&self.active_view).map(Box::as_ref)
    }

    fn current_extension_mut(&mut self) -> Option<&mut (dyn SidebarExtension + '_)> {
        match self.views.get_mut(&self.active_view) {
            Some(extension) => Some(extension.as_mut()),
            None => None,
        }
    }
}

fn sidebar_effect_to_command(effect: SidebarEffect) -> SidebarCommand {
    match effect {
        SidebarEffect::OpenFile {
            path,
            line_number,
            focus,
            add_to_open_editors,
        } => SidebarCommand::OpenFile {
            path,
            line_number,
            focus,
            add_to_open_editors,
        },
        SidebarEffect::SetStatus(message) => match message {
            Some(message) => SidebarCommand::SetStatus(message),
            None => SidebarCommand::ClearStatus,
        },
        SidebarEffect::SetError(message) => match message {
            Some(message) => SidebarCommand::SetError(message),
            None => SidebarCommand::ClearError,
        },
        SidebarEffect::FocusTarget => SidebarCommand::FocusTarget,
        SidebarEffect::SetWorkspacePath(path) => SidebarCommand::SetWorkspacePath(path),
        SidebarEffect::SetWorkspaceRoots(roots) => SidebarCommand::SetWorkspaceRoots(roots),
        SidebarEffect::RunCommand { pane_id, command } => {
            SidebarCommand::RunCommand { pane_id, command }
        }
    }
}

fn normalize_sidebar_view_id(value: &str) -> String {
    let normalized = value.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" => String::new(),
        _ => normalized,
    }
}

