macro_rules! app_pane_runtime {
    () => {
    fn reset_layout(&mut self) -> Result<()> {
        let mut old_panes = std::mem::take(&mut self.panes);
        for session in old_panes.values_mut() {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        self.layout = default_layout_tree();
        self.state.focused = SIDEBAR_PANE_ID;

        self.state.next_pane_id = 7;
        self.sidebar.reset(&self.cwd);
        self.pane_error = None;
        self.pending_shortcut.clear();
        self.drag_split_index = None;

        let mut panes = BTreeMap::new();

        for pane_id in [
            NAV_PANE_ID,
            SIDEBAR_PANE_ID,
            FILE_OPEN_TARGET_PANE_ID,
            4,
            OUTPUT_PANE_ID,
            6,
        ] {
            let startup = default_command_for_pane(pane_id, &self.config);
            let session = create_pane_session(
                pane_id,
                &self.shell,
                &startup,
                &self.cwd,
                self.output_tx.clone(),
            )?;
            panes.insert(pane_id, session);
        }
        self.panes = panes;
        self.status_message = String::new();
        let _ = self.resize_pty_sessions();
        Ok(())
    }

    fn resize_focused_pane_width(&mut self, step: f32) {
        if resize_focused_width_in_layout(&mut self.layout, self.state.focused, step) {
            self.status_message = String::new();
            let _ = self.resize_pty_sessions();
        } else {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
        }
    }

    fn resize_focused_pane_height(&mut self, step: f32) {
        if resize_focused_height_in_layout(&mut self.layout, self.state.focused, step) {
            self.status_message = String::new();
            let _ = self.resize_pty_sessions();
        } else {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
        }
    }

    fn cycle_focus(&mut self) {
        let mut ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut ids);
        if ids.is_empty() {
            return;
        }
        let current_index = ids
            .iter()
            .position(|pane_id| *pane_id == self.state.focused)
            .unwrap_or(0);
        let next_index = (current_index + 1) % ids.len();
        self.state.focused = ids[next_index];
        crate::layout::activate_tab(&mut self.layout, self.state.focused);
    }

    fn cycle_focus_previous(&mut self) {
        let mut ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut ids);
        if ids.is_empty() {
            return;
        }
        let current_index = ids
            .iter()
            .position(|pane_id| *pane_id == self.state.focused)
            .unwrap_or(0);
        let previous_index = (current_index + ids.len() - 1) % ids.len();
        self.state.focused = ids[previous_index];
        crate::layout::activate_tab(&mut self.layout, self.state.focused);
    }

    fn cull_terminated_panes(&mut self) -> bool {
        let mut to_close = Vec::new();
        for (pane_id, session) in &mut self.panes {
            if let Ok(Some(_)) = session.child.try_wait() {
                to_close.push(*pane_id);
            }
        }
        for pane_id in to_close {
            let mut ids = Vec::new();
            crate::layout::collect_leaf_ids(&self.layout, &mut ids);
            if ids.len() <= 1 {
                return true;
            }
            self.close_pane_by_id(pane_id);
        }
        false
    }

    fn drain_output(&mut self) {
        while let Ok(output) = self.output_rx.try_recv() {
            if let Some(session) = self.panes.get_mut(&output.pane_id) {
                session.terminal.process(&output.bytes);
                let stripped = strip_ansi_escapes::strip(&output.bytes);
                let text = String::from_utf8_lossy(&stripped).to_string();
                append_output(&mut session.lines, &mut session.partial_line, &text);

                self.extension_manager
                    .broadcast_notification(&crate::rpc::RpcNotification {
                        jsonrpc: "2.0".to_string(),
                        method: "on_pane_output".to_string(),
                        params: Some(serde_json::json!({
                            "pane_id": output.pane_id,
                            "text": text,
                        })),
                    });
            }
        }
    }

    fn process_extension_events(&mut self) {
        while let Ok(event) = self.extension_manager.rx.try_recv() {
            match event.message {
                crate::extensions::ExtensionEventMessage::Rpc(msg) => match msg {
                    crate::rpc::RpcMessage::Request(req) => {
                        self.status_message = format!("Ext Req {}: {}", event.name, req.method);
                    }
                    crate::rpc::RpcMessage::Notification(notif) => {
                        if notif.method == "vimai.pane.write" {
                            if let Some(params) = notif.params {
                                if let (Some(pane_id), Some(text)) = (
                                    params.get("pane_id").and_then(|v| v.as_u64()),
                                    params.get("text").and_then(|v| v.as_str()),
                                ) {
                                    if let Some(session) = self.panes.get_mut(&(pane_id as u32)) {
                                        let _ = write_line_to_pane(session, text);
                                    }
                                }
                            }
                        } else if notif.method == "vimai.pane.split" {
                            if let Some(params) = notif.params {
                                if let Some(direction) =
                                    params.get("direction").and_then(|v| v.as_str())
                                {
                                    let dir = if direction == "horizontal" {
                                        crate::layout::SplitDirection::Horizontal
                                    } else {
                                        crate::layout::SplitDirection::Vertical
                                    };
                                    self.split_focused(dir);
                                }
                            }
                        } else if notif.method == "vimai.show_status_message" {
                            if let Some(params) = notif.params {
                                if let Some(msg) = params.get("message").and_then(|v| v.as_str()) {
                                    self.status_message = msg.to_string();
                                }
                            }
                        }
                    }
                    _ => {}
                },
                crate::extensions::ExtensionEventMessage::Stdout(text)
                | crate::extensions::ExtensionEventMessage::Stderr(text) => {
                    let needle_path = format!("temp/{}.log", event.name);
                    let needle_buffer = format!("buffer-log:{}", event.name);
                    for session in self.panes.values_mut() {
                        if session.last_command.contains(&needle_path)
                            || session.last_command == needle_buffer
                        {
                            session.lines.push_back(text.clone());
                            session.log_cache = None;
                            while session.lines.len() > MAX_BUFFER_LINES {
                                session.lines.pop_front();
                            }
                        }
                    }
                }
            }
        }
    }

    fn poll_log_files(&mut self) {
        for session in self.panes.values_mut() {
            if session.last_command.starts_with("buffer-log:") {
                let id = &session.last_command["buffer-log:".len()..];
                let path = std::path::Path::new("temp").join(format!("{}.log", id));
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let new_lines: VecDeque<String> =
                        content.lines().map(|l| l.to_string()).collect();

                    if session.lines.len() != new_lines.len()
                        || (new_lines.back() != session.lines.back() && !new_lines.is_empty())
                    {
                        session.lines = new_lines;
                        session.log_cache = None;
                        while session.lines.len() > MAX_BUFFER_LINES {
                            session.lines.pop_front();
                        }
                    }
                }
            }
        }
    }

    fn shutdown_panes(&mut self) {
        for session in self.panes.values_mut() {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
    }

    fn open_file_in_target_pane(
        &mut self,
        path: &Path,
        focus: bool,
        add_to_open_editors: bool,
    ) {
        self.ensure_pane(FILE_OPEN_TARGET_PANE_ID);
        if focus {
            self.state.focused = FILE_OPEN_TARGET_PANE_ID;
        }

        let active_command = self
            .panes
            .get(&FILE_OPEN_TARGET_PANE_ID)
            .and_then(|session| {
                let remembered_command =
                    (!session.last_command.is_empty()).then(|| session.last_command.clone());
                if remembered_command
                    .as_deref()
                    .is_some_and(|command| {
                        command_looks_like_nvim(command)
                            || command_matches_shell(command, &self.shell)
                    })
                {
                    return remembered_command;
                }

                session
                    .child
                    .process_id()
                    .and_then(|process_id| {
                        get_foreground_command(process_id)
                            .or_else(|| get_process_command(process_id))
                    })
                    .or(remembered_command)
            });

        if let Some(command) = active_command.as_deref() {
            if command_looks_like_nvim(command) {
                if let Some(session) = self.panes.get_mut(&FILE_OPEN_TARGET_PANE_ID) {
                    if write_nvim_open_to_pane(session, path, add_to_open_editors).is_ok() {
                        return;
                    }
                }
            }

            if command_matches_shell(command, &self.shell) {
                if let Some(session) = self.panes.get_mut(&FILE_OPEN_TARGET_PANE_ID) {
                    let nvim_command = build_nvim_open_command(path);
                    if write_line_to_pane(session, &nvim_command).is_ok() {
                        return;
                    }
                }
            }
        }

        let nvim_command = build_nvim_open_command(path);
        self.run_command_in_pane(FILE_OPEN_TARGET_PANE_ID, &nvim_command, focus);
    }

    fn run_command_in_pane(&mut self, pane_id: PaneId, command: &str, focus: bool) {
        self.ensure_pane(pane_id);
        if focus {
            self.state.focused = pane_id;
        }

        if let Some(mut session) = self.panes.remove(&pane_id) {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        match create_pane_session_direct(pane_id, command, &self.cwd, self.output_tx.clone()) {
            Ok(new_session) => {
                self.panes.insert(pane_id, new_session);
                let _ = self.resize_pty_sessions();
            }
            Err(error) => {
                self.status_message = error.to_string();
            }
        }
    }

    fn resize_pty_sessions(&mut self) -> Result<()> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return Ok(());
        }
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content_area(self.last_area), &mut rects);
        for (pane_id, rect) in rects {
            if let Some(session) = self.panes.get_mut(&pane_id) {
                resize_session_to_rect(session, rect)?;
            }
        }
        Ok(())
    }

    };
}
