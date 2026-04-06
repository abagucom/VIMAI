macro_rules! app_sidebar_effects {
    () => {
    fn apply_sidebar_effects(&mut self, effects: Vec<crate::plugins::SidebarEffect>) {
        for effect in effects {
            match effect {
                crate::plugins::SidebarEffect::OpenFile {
                    path,
                    line_number: _,
                    focus,
                    add_to_open_editors,
                } => {
                    self.sidebar.track_open_file(&path, add_to_open_editors);
                    self.open_file_in_target_pane(&path, focus, add_to_open_editors);
                }
                crate::plugins::SidebarEffect::RunCommand { pane_id, command } => {
                    self.run_command_in_pane(pane_id, &command, true);
                }
                crate::plugins::SidebarEffect::SetStatus(message) => {
                    self.status_message = message.unwrap_or_default();
                }
                crate::plugins::SidebarEffect::SetError(message) => match message {
                    Some(message) => self.set_pane_error(SIDEBAR_PANE_ID, message),
                    None => self.clear_pane_error(),
                },
                crate::plugins::SidebarEffect::FocusTarget => {
                    self.state.focused = FILE_OPEN_TARGET_PANE_ID;
                    crate::layout::activate_tab(&mut self.layout, self.state.focused);
                }
                crate::plugins::SidebarEffect::SetWorkspacePath(path) => {
                    self.cwd = path.clone();
                    self.sidebar.reset(&self.cwd);
                    self.status_message = format!("Workspace set to {}", self.cwd.display());
                }
                crate::plugins::SidebarEffect::SetWorkspaceRoots(roots) => {
                    self.sidebar.set_workspace_roots(roots);
                    self.status_message = format!(
                        "Workspace roots updated ({} folders)",
                        self.sidebar.workspace_root_count()
                    );
                }
            }
        }
    }

    fn handle_output_sidebar_commands(&mut self, commands: Vec<crate::plugins::SidebarCommand>) {
        let mut effects = Vec::new();
        let mut activate_views = Vec::new();

        for command in commands {
            match command {
                crate::plugins::SidebarCommand::ActivateView(id) => activate_views.push(id),
                crate::plugins::SidebarCommand::OpenFile {
                    path,
                    line_number,
                    focus,
                    add_to_open_editors,
                } => effects.push(crate::plugins::SidebarEffect::OpenFile {
                    path,
                    line_number,
                    focus,
                    add_to_open_editors,
                }),
                crate::plugins::SidebarCommand::RunCommand { pane_id, command } => {
                    effects.push(crate::plugins::SidebarEffect::RunCommand { pane_id, command })
                }
                crate::plugins::SidebarCommand::SetStatus(message) => {
                    effects.push(crate::plugins::SidebarEffect::SetStatus(Some(message)))
                }
                crate::plugins::SidebarCommand::ClearStatus => {
                    effects.push(crate::plugins::SidebarEffect::SetStatus(None))
                }
                crate::plugins::SidebarCommand::SetError(message) => {
                    effects.push(crate::plugins::SidebarEffect::SetError(Some(message)))
                }
                crate::plugins::SidebarCommand::ClearError => {
                    effects.push(crate::plugins::SidebarEffect::SetError(None))
                }
                crate::plugins::SidebarCommand::FocusTarget => {
                    effects.push(crate::plugins::SidebarEffect::FocusTarget)
                }
                crate::plugins::SidebarCommand::SetWorkspacePath(path) => {
                    effects.push(crate::plugins::SidebarEffect::SetWorkspacePath(path))
                }
                crate::plugins::SidebarCommand::SetWorkspaceRoots(roots) => {
                    effects.push(crate::plugins::SidebarEffect::SetWorkspaceRoots(roots))
                }
            }
        }

        if !effects.is_empty() {
            self.apply_sidebar_effects(effects);
        }

        for id in activate_views {
            self.activate_extension_log_view(&id);
        }
    }

    fn activate_extension_log_view(&mut self, id: &str) {
        let mut tail_pane_id = None;
        for (pane_id, session) in &self.panes {
            if session.last_command.contains("tail -n +1 -F temp/")
                || session.last_command.starts_with("buffer-log:")
            {
                tail_pane_id = Some(*pane_id);
                break;
            }
        }
        if let Some(pane_id) = tail_pane_id {
            self.update_tail_panes_for_selected(id);
            self.state.focused = pane_id;
        } else {
            let new_id = self.allocate_pane_id();
            if split_leaf(
                &mut self.layout,
                OUTPUT_PANE_ID,
                new_id,
                SplitDirection::Vertical,
            ) {
                if self.restart_pane_with_tail(new_id, id).is_ok() {
                    self.state.focused = new_id;
                }
            }
        }
        crate::layout::activate_tab(&mut self.layout, self.state.focused);
    }

    fn update_tail_panes_for_selected(&mut self, id: &str) {
        if self.panes.contains_key(&6) {
            if let Err(e) = self.restart_pane_with_tail(6, id) {
                self.status_message = format!("failed to restart p6: {}", e);
            }
        }

        for (_pane_id, session) in self.panes.iter_mut() {
            if session.last_command.starts_with("buffer-log:") {
                session.last_command = format!("buffer-log:{}", id);
                session.lines.clear();
                session.scroll = 0;
                session.log_cache = None;
                let path = std::path::Path::new("temp").join(format!("{}.log", id));
                session.lines = read_last_n_lines_from_file(&path, MAX_BUFFER_LINES);
            }
        }
    }

    fn restart_pane_with_tail(&mut self, pane_id: PaneId, id: &str) -> Result<()> {
        if let Some(mut old) = self.panes.remove(&pane_id) {
            let _ = old.writer.flush();
            let _ = old.child.kill();
            let _ = old.child.wait();
        }

        let mut session =
            create_pane_session(pane_id, &self.shell, "", &self.cwd, self.output_tx.clone())?;
        session.last_command = format!("buffer-log:{}", id);
        session.log_cache = None;
        let path = std::path::Path::new("temp").join(format!("{}.log", id));
        session.lines = read_last_n_lines_from_file(&path, MAX_BUFFER_LINES);
        session.scroll = 0;
        session.horizontal_scroll = 0;
        session.cursor_x = 0;
        session.cursor_y = 0;
        self.panes.insert(pane_id, session);
        Ok(())
    }

    fn set_pane_error(&mut self, pane_id: PaneId, message: String) {
        self.status_message = message.clone();
        self.pane_error = Some(PaneError { pane_id, message });
    }

    fn clear_pane_error(&mut self) {
        self.pane_error = None;
    }

    fn clear_pane_logs(&mut self, pane_id: PaneId) {
        if let Some(session) = self.panes.get_mut(&pane_id) {
            if session.last_command.starts_with("buffer-log:") {
                let extension_id = session.last_command.trim_start_matches("buffer-log:");
                let path = std::path::Path::new("temp").join(format!("{}.log", extension_id));
                let _ = std::fs::write(&path, "");
                session.lines.clear();
                session.log_cache = None;
                session.scroll = 0;
                self.status_message = format!("Cleared logs for {}", extension_id);
            }
        }
    }

    fn pane_rect(&self, pane_id: PaneId) -> Option<Rect> {
        let content = content_area(self.last_area);
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        rects
            .into_iter()
            .find(|(id, _)| *id == pane_id)
            .map(|(_, r)| r)
    }

    };
}
