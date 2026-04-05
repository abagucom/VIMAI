macro_rules! app_bootstrap_and_events {
    () => {
    fn open_file_from_popup(&mut self, rel_path: &str) {
        let abs_path = self.cwd.join(rel_path);
        self.open_file_in_target_pane(&abs_path, true, true);
    }

    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let mut config = crate::config::Config::load(&config_path);
        config.finalize_for_workspace(cwd);
        crate::neovim::ensure_runtime(cwd, &config.neovim)?;
        let state_path = cwd.join(STATE_FILE_NAME);
        let persisted = load_persisted_state_for_config(&state_path, config.state.load_state_file);
        let mut state = AppState::new(persisted.clone(), cwd);
        let (output_tx, output_rx) = mpsc::channel::<PaneOutput>();
        let shell = resolve_shell();

        let initial_cwd = if !config.git.default_path.is_empty() {
            let p = PathBuf::from(&config.git.default_path);
            if p.exists() {
                p
            } else {
                cwd.to_path_buf()
            }
        } else {
            cwd.to_path_buf()
        };
        let cwd = &initial_cwd;

        let mut next_id = state.next_pane_id.max(6);
        let mut layout = persisted.layout.clone().unwrap_or_else(default_layout_tree);
        let mut pane_ids = Vec::new();
        collect_leaf_ids(&layout, &mut pane_ids);
        if pane_ids.is_empty() {
            pane_ids = vec![NAV_PANE_ID, SIDEBAR_PANE_ID];
        }
        if matches_legacy_default_layout(&layout)
            || !pane_ids.contains(&NAV_PANE_ID)
            || !pane_ids.contains(&SIDEBAR_PANE_ID)
        {
            layout = default_layout_tree();
            pane_ids.clear();
            collect_leaf_ids(&layout, &mut pane_ids);
            self_heal_state_for_default_layout(&mut state, &mut next_id);
        }

        let mut panes = BTreeMap::new();
        for pane_id in pane_ids.iter().copied() {
            next_id = next_id.max(pane_id.saturating_add(1));
            let default_cmd = default_command_for_pane(pane_id, &config);

            let startup_owned = if pane_id == OUTPUT_PANE_ID {
                String::new()
            } else if self_managed_pane(pane_id) {
                default_cmd.to_string()
            } else {
                persisted
                    .pane_commands
                    .get(&pane_id)
                    .map(|command| {
                        if pane_id == FILE_OPEN_TARGET_PANE_ID {
                            config.neovim.rewrite_command_for_workspace(cwd, command)
                        } else {
                            command.clone()
                        }
                    })
                    .unwrap_or_else(|| default_cmd.to_string())
            };
            let startup = startup_owned.as_str();
            let session = create_pane_session(pane_id, &shell, startup, cwd, output_tx.clone())?;
            panes.insert(pane_id, session);
        }

        if !panes.contains_key(&6) {
            if let std::collections::btree_map::Entry::Vacant(e) = panes.entry(6) {
                if split_leaf(&mut layout, OUTPUT_PANE_ID, 6, SplitDirection::Vertical) {
                    let default_cmd = default_command_for_pane(6, &config);
                    let startup = persisted
                        .pane_commands
                        .get(&6)
                        .map(|s| s.as_str())
                        .unwrap_or_else(|| default_cmd.as_str());
                    if let Ok(session) =
                        create_pane_session(6, &shell, startup, cwd, output_tx.clone())
                    {
                        e.insert(session);
                    }
                }
            }
        }

        if !panes.contains_key(&state.focused) {
            state.focused = SIDEBAR_PANE_ID;
        }
        state.next_pane_id = next_id;
        crate::layout::activate_tab(&mut layout, state.focused);

        let extension_manager = crate::extensions::ExtensionManager::new();
        let sidebar = crate::extensions::SidebarHost::new(cwd, &persisted, &config);

        let output_sidebar = crate::extensions::OutputSidebar::new_with_view_order(
            &sidebar.view_ids(),
            Some(&config.commands.output_default),
        );

        let file_search_config =
            if let Some(config_val) = config.extension_configs.get("file_search") {
                serde_json::from_value(config_val.clone()).unwrap_or_default()
            } else {
                crate::extensions::file_search::FileSearchConfig::default()
            };

        let mut app = Self {
            extension_manager,
            config,
            state,
            state_path,
            cwd: cwd.to_path_buf(),
            shell,
            layout,
            panes,
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 0, 0),
            status_message: String::new(),
            show_shortcuts_help: false,
            shortcuts_help_selected: 0,
            sidebar,
            output_sidebar,
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            last_output_selected: None,
            file_search_popup: crate::extensions::file_search::FileSearchPopup::new_with_config(
                cwd.to_path_buf(),
                file_search_config,
            ),
            last_log_poll: Instant::now(),
        };

        if let Some(sel) = app.output_sidebar.get_selected_id() {
            if let Some(session) = app.panes.get_mut(&6) {
                session.last_command = format!("buffer-log:{}", sel);

                let path = std::path::Path::new("temp").join(format!("{}.log", sel));
                if let Ok(content) = std::fs::read_to_string(&path) {
                    session.lines = content.lines().map(|l| l.to_string()).collect();
                    session.scroll = 0;
                }
            }
        }

        Ok(app)
    }

    pub fn run(&mut self) -> Result<()> {
        let extensions = self.config.extensions.clone();
        for (name, cmd) in extensions {
            if let Err(e) = self.extension_manager.start_extension(&name, &cmd) {
                self.status_message = format!("Extension failed: {}", e);
            }
        }

        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        let mut should_quit = false;

        while !should_quit {
            let view_ids = self.sidebar.view_ids();
            self.output_sidebar.set_view_order(&view_ids);

            if std::env::var("VIMAI_DEMO_UNLINKED").is_ok() {
                let _ = std::fs::create_dir_all("temp");

                self.state.focused = OUTPUT_PANE_ID;
                for _ in 0..3 {
                    let _ = self.handle_normal_key(KeyCode::Down, KeyModifiers::NONE);
                }
                let nav_after_output = self.sidebar.nav_selected_view_id().to_string();
                let out_sel = self.output_sidebar.get_selected_id().unwrap_or_default();
                crate::extensions::extension_log(
                    "trace",
                    &format!(
                        "after_output_nav: nav={} output={}",
                        nav_after_output, out_sel
                    ),
                );

                self.state.focused = NAV_PANE_ID;
                for _ in 0..2 {
                    let _ = self.handle_normal_key(KeyCode::Down, KeyModifiers::NONE);
                }
                let nav_after_nav = self.sidebar.nav_selected_view_id().to_string();
                let out_sel_after_nav = self.output_sidebar.get_selected_id().unwrap_or_default();
                crate::extensions::extension_log(
                    "trace",
                    &format!(
                        "after_nav_nav: nav={} output={}",
                        nav_after_nav, out_sel_after_nav
                    ),
                );

                crate::extensions::extension_log("trace", "demo_complete");
                should_quit = true;
            }
            let size = terminal.size()?;
            self.last_area = Rect::new(0, 0, size.width, size.height);
            self.resize_pty_sessions()?;
            self.drain_output();
            for (pane_id, session) in self.panes.iter_mut() {
                if *pane_id == OUTPUT_PANE_ID
                    || self_managed_pane(*pane_id)
                    || session.last_command.starts_with("buffer-log:")
                {
                    continue;
                }

                if let Some(command) = resolve_active_pane_command(session) {
                    session.last_command = command;
                }
            }
            if self.cull_terminated_panes() {
                should_quit = true;
            }
            self.process_extension_events();
            let sidebar_effects = self.sidebar.poll_background_effects();
            if !sidebar_effects.is_empty() {
                self.apply_sidebar_effects(sidebar_effects);
            }
            self.file_search_popup.poll_background();

            if self.last_log_poll.elapsed() >= Duration::from_secs(1) {
                self.poll_log_files();
                self.last_log_poll = Instant::now();
            }

            if let Some(current_sel) = self.output_sidebar.get_selected_id() {
                if self.last_output_selected.as_deref() != Some(current_sel.as_str()) {
                    self.update_tail_panes_for_selected(&current_sel);
                    self.last_output_selected = Some(current_sel);
                }
            } else if self.last_output_selected.is_some() {
                self.last_output_selected = None;
            }

            let content = content_area(self.last_area);
            let mut rects = Vec::new();
            compute_layout_rects(&self.layout, content, &mut rects);
            for (pane_id, rect) in &rects {
                if *pane_id == SIDEBAR_PANE_ID {
                    let inner = Block::default().borders(Borders::ALL).inner(*rect);
                    self.sidebar.update_active_viewport(inner);
                }
                if let Some(session) = self.panes.get_mut(pane_id) {
                    if session.last_command.starts_with("buffer-log:") {
                        let width = rect.width.saturating_sub(2).max(1);
                        if session
                            .log_cache
                            .as_ref()
                            .map(|(w, _)| *w != width)
                            .unwrap_or(true)
                        {
                            let mut all_rows: Vec<Line<'static>> = Vec::new();
                            for l in session.lines.iter() {
                                let wrapped = wrap_text_to_lines(l, width as usize);
                                for w in wrapped {
                                    if l.starts_with("[stderr] ") {
                                        all_rows.push(Line::from(vec![
                                            ratatui::text::Span::styled(
                                                w.trim_start_matches("[stderr] ").to_string(),
                                                Style::default().fg(Color::Red),
                                            ),
                                        ]));
                                    } else {
                                        all_rows.push(Line::from(w));
                                    }
                                }
                            }
                            all_rows.push(Line::from(""));
                            all_rows.push(Line::from(""));
                            all_rows.push(Line::from(""));
                            session.log_cache = Some((width, all_rows));
                        }
                    }
                }
            }

            terminal.draw(|frame| self.render(frame))?;
            if event::poll(Duration::from_millis(POLL_TIMEOUT_MS))? {
                should_quit = self.handle_event(event::read()?);
            }
        }

        self.shutdown_panes();
        write_persisted_state_for_config(
            &self.state_path,
            &self.build_persisted_state(),
            self.config.state.load_state_file,
        )?;
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()?;
        Ok(())
    }

    fn handle_event(&mut self, event_value: Event) -> bool {
        match event_value {
            Event::Resize(_, _) => {
                self.pending_shortcut.clear();
                let _ = self.resize_pty_sessions();
                false
            }
            Event::Mouse(mouse) => {
                self.pending_shortcut.clear();
                self.handle_mouse_event(mouse)
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                self.extension_manager
                    .broadcast_notification(&crate::rpc::RpcNotification {
                        jsonrpc: "2.0".to_string(),
                        method: "on_key_press".to_string(),
                        params: Some(serde_json::json!({
                            "code": format!("{:?}", key.code),
                            "modifiers": format!("{:?}", key.modifiers),
                            "focused_pane_id": self.state.focused,
                        })),
                    });

                if self.pane_error.is_some() && matches!(key.code, KeyCode::Esc) {
                    self.pending_shortcut.clear();
                    self.clear_pane_error();
                    return false;
                }
                if self.show_shortcuts_help {
                    if matches!(key.code, KeyCode::Esc) {
                        self.pending_shortcut.clear();
                        self.show_shortcuts_help = false;
                        return false;
                    }
                    if let Some(should_quit) =
                        self.handle_global_shortcut_key(key.code, key.modifiers)
                    {
                        return should_quit;
                    }
                    if crate::extensions::matches_shortcut_bindings(key.code, key.modifiers, &self.config.shortcuts.nav_down) {
                        let max = self.get_shortcuts_help_lines().len().saturating_sub(1);
                        self.shortcuts_help_selected = self.shortcuts_help_selected.saturating_add(1).min(max);
                        return false;
                    } else if crate::extensions::matches_shortcut_bindings(key.code, key.modifiers, &self.config.shortcuts.nav_up) {
                        self.shortcuts_help_selected = self.shortcuts_help_selected.saturating_sub(1);
                        return false;
                    } else if crate::extensions::matches_shortcut_bindings(key.code, key.modifiers, &self.config.shortcuts.nav_open) {
                        if let Some(should_quit) = self.execute_shortcuts_help_action(self.shortcuts_help_selected) {
                            return should_quit;
                        }
                        return false;
                    }
                    return false;
                }
                self.handle_normal_key(key.code, key.modifiers)
            }
            _ => false,
        }
    }

    };
}
