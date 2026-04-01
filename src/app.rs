fn create_pane_session_direct(
    pane_id: PaneId,
    command_line: &str,
    cwd: &Path,
    output_tx: Sender<PaneOutput>,
) -> Result<PaneSession> {
    let pty_system = NativePtySystem::default();
    let pair = pty_system.openpty(PtySize {
        rows: DEFAULT_ROWS,
        cols: DEFAULT_COLS,
        pixel_width: 0,
        pixel_height: 0,
    })?;

    let mut parts = shell_words::split(command_line)?;
    let program = parts.remove(0);
    let mut command = CommandBuilder::new(program);
    command.cwd(cwd);
    for arg in parts {
        command.arg(arg);
    }
    let child = pair.slave.spawn_command(command)?;
    let master = pair.master;
    let mut reader = master.try_clone_reader()?;
    let writer = master.take_writer()?;
    thread::spawn(move || {
        let mut bytes = [0u8; 4096];
        while let Ok(read_size) = reader.read(&mut bytes) {
            if read_size == 0 {
                break;
            }
            if output_tx
                .send(PaneOutput {
                    pane_id,
                    bytes: bytes[..read_size].to_vec(),
                })
                .is_err()
            {
                break;
            }
        }
    });
    Ok(PaneSession {
        master,
        writer,
        child,
        terminal: vt100::Parser::new(DEFAULT_ROWS, DEFAULT_COLS, 0),
        lines: VecDeque::new(),
        partial_line: String::new(),
        last_command: command_line.to_string(),
        input_buffer: String::new(),
        scroll: 0,
        horizontal_scroll: 0,
        cursor_x: 0,
        cursor_y: 0,
        log_cache: None,
    })
}
use std::{
    collections::{BTreeMap, VecDeque},
    fs, io,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton,
        MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use ratatui::{
    prelude::*,
    widgets::Wrap,
    widgets::{Block, Borders, Clear, Paragraph},
};

use crate::extensions::SidebarExtension;
use crate::{
    layout::{
        clamp_ratio, collect_leaf_ids, collect_split_boundaries, compute_layout_rects,
        set_split_ratio_by_index, split_leaf, LayoutNode, SplitDirection,
    },
    state::{AppState, PaneId, PersistedState, STATE_FILE_NAME, STATUS_HEIGHT},
};

pub const POLL_TIMEOUT_MS: u64 = 100;
pub const NAV_PANE_ID: PaneId = 1;
pub const SIDEBAR_PANE_ID: PaneId = 2;
pub const FILE_OPEN_TARGET_PANE_ID: PaneId = 3;
pub const OUTPUT_PANE_ID: PaneId = 5;
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 2000;
pub const COMMAND_NAME_LEN: usize = 4;
pub const HELP_POPUP_WIDTH: u16 = 72;
pub const HELP_POPUP_HEIGHT: u16 = 22;
pub const PANE_WIDTH_RESIZE_STEP: f32 = 0.05;
pub const PANE_HEIGHT_RESIZE_STEP: f32 = 0.05;
pub const ERROR_POPUP_WIDTH: u16 = 64;
pub const ERROR_POPUP_HEIGHT: u16 = 6;
pub const DEFAULT_NAV_RATIO: f32 = 0.1;
pub const DEFAULT_LEFT_SIDEBAR_RATIO: f32 = 1.0 / 3.0;
pub const DEFAULT_NAV_WITHIN_LEFT_RATIO: f32 = 0.3;
pub const LEGACY_SIDEBAR_RATIO: f32 = 7.0 / 27.0;
pub const LAYOUT_RATIO_TOLERANCE: f32 = 0.001;

#[derive(Clone, Copy)]
struct KeyComboEvent {
    code: KeyCode,
    modifiers: KeyModifiers,
}

pub struct App {
    pub config: crate::config::Config,
    pub state: AppState,
    state_path: PathBuf,
    cwd: PathBuf,
    shell: String,
    layout: LayoutNode,
    panes: BTreeMap<PaneId, PaneSession>,
    output_tx: Sender<PaneOutput>,
    output_rx: Receiver<PaneOutput>,
    last_area: Rect,
    status_message: String,
    show_shortcuts_help: bool,
    sidebar: crate::extensions::SidebarHost,
    output_sidebar: crate::extensions::OutputSidebar,
    pane_error: Option<PaneError>,
    drag_split_index: Option<usize>,
    pending_shortcut: Vec<KeyComboEvent>,
    extension_manager: crate::extensions::ExtensionManager,
    last_output_selected: Option<String>,
    file_search_popup: crate::extensions::file_search::FileSearchPopup,
    pub open_files: std::collections::BTreeSet<PathBuf>,
    pub roots: Vec<PathBuf>,
    pub last_log_poll: Instant,
}

#[derive(Clone)]
struct PaneError {
    pane_id: PaneId,
    message: String,
}

pub struct PaneOutput {
    pane_id: PaneId,
    bytes: Vec<u8>,
}

struct PaneSession {
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    terminal: vt100::Parser,
    lines: VecDeque<String>,
    partial_line: String,
    last_command: String,
    input_buffer: String,
    scroll: usize,
    horizontal_scroll: usize,
    cursor_x: usize,
    cursor_y: usize,
    log_cache: Option<(u16, Vec<Line<'static>>)>,
}

impl App {
    fn open_file_from_popup(&mut self, rel_path: &str) {
        let abs_path = self.cwd.join(rel_path);
        let nvim_cmd = format!("nvim {}", shell_quote(abs_path.to_string_lossy().as_ref()));
        if let Some(mut session) = self.panes.remove(&FILE_OPEN_TARGET_PANE_ID) {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
        match create_pane_session_direct(
            FILE_OPEN_TARGET_PANE_ID,
            &nvim_cmd,
            &self.cwd,
            self.output_tx.clone(),
        ) {
            Ok(new_session) => {
                self.panes.insert(FILE_OPEN_TARGET_PANE_ID, new_session);
            }
            Err(error) => {
                self.status_message = error.to_string();
            }
        }
    }

    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let config = crate::config::Config::load_or_default(&config_path);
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
                    .cloned()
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

        let mut extension_manager = crate::extensions::ExtensionManager::new();
        let sidebar = crate::extensions::SidebarHost::new(cwd, &persisted, &config);

        if let Ok(exe) = std::env::current_exe() {
            if std::env::var("RUST_TEST_THREADS").is_err() {
                let view_ids = sidebar.view_ids();

                let _ = std::fs::create_dir_all("temp");
                for id in &view_ids {
                    let _ = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(std::path::Path::new("temp").join(format!("{}.log", id)));
                    let cmd = format!("{} --extension-worker {}", exe.display(), id);
                    let _ = extension_manager.start_extension(id, &cmd);
                }
            }
        }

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
            roots: vec![cwd.to_path_buf()],
            shell,
            layout,
            panes,
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 0, 0),
            status_message: String::new(),
            show_shortcuts_help: false,
            sidebar,
            output_sidebar,
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            last_output_selected: None,
            file_search_popup: crate::extensions::file_search::FileSearchPopup::new(
                cwd.to_path_buf(),
                file_search_config,
            ),
            open_files: std::collections::BTreeSet::new(),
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
            for session in self.panes.values_mut() {
                if let Some(pid) = session.child.process_id() {
                    if let Some(cmd) = get_foreground_command(pid) {
                        if !cmd.starts_with("bash") && !cmd.starts_with("-bash") && !cmd.is_empty()
                        {
                            session.last_command = cmd;
                        }
                    }
                }
            }
            if self.cull_terminated_panes() {
                should_quit = true;
            }
            self.process_extension_events();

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
                    return false;
                }
                self.handle_normal_key(key.code, key.modifiers)
            }
            _ => false,
        }
    }

    fn handle_normal_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if self.file_search_popup.visible {
            if let Some(path) = self.file_search_popup.handle_input(code, modifiers) {
                self.open_file_from_popup(&path);
            }
            return false;
        }
        if let Some(should_quit) = self.handle_global_shortcut_key(code, modifiers) {
            return should_quit;
        }

        if self.is_nav_panel_mode(self.state.focused) {
            let effects = self
                .sidebar
                .handle_nav_key(code, modifiers, &self.config.shortcuts);

            let produced_open_file = effects
                .iter()
                .any(|e| matches!(e, crate::extensions::SidebarEffect::OpenFile { .. }));
            let triggered_nav_open =
                matches!(code, KeyCode::Enter | KeyCode::Right) && modifiers.is_empty();
            if produced_open_file || (triggered_nav_open && !effects.is_empty()) {
                self.state.focused = SIDEBAR_PANE_ID;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
            }
            self.apply_sidebar_effects(effects);
            return false;
        }

        if self.state.focused == SIDEBAR_PANE_ID {
            let effects = self
                .sidebar
                .handle_active_key(code, modifiers, &self.config);
            self.apply_sidebar_effects(effects);
            return false;
        }

        if self.state.focused == OUTPUT_PANE_ID {
            let commands = self
                .output_sidebar
                .handle_key(code, modifiers, &self.config);

            let mut effects = Vec::new();
            let mut activate_views: Vec<String> = Vec::new();
            for cmd in commands {
                match cmd {
                    crate::extensions::SidebarCommand::OpenFile {
                        path,
                        line_number,
                        focus,
                    } => {
                        effects.push(crate::extensions::SidebarEffect::OpenFile {
                            path,
                            line_number,
                            focus,
                        });
                    }
                    crate::extensions::SidebarCommand::SetStatus(msg) => {
                        effects.push(crate::extensions::SidebarEffect::SetStatus(Some(msg)));
                    }
                    crate::extensions::SidebarCommand::ClearStatus => {
                        effects.push(crate::extensions::SidebarEffect::SetStatus(None));
                    }
                    crate::extensions::SidebarCommand::SetError(msg) => {
                        effects.push(crate::extensions::SidebarEffect::SetError(Some(msg)));
                    }
                    crate::extensions::SidebarCommand::ClearError => {
                        effects.push(crate::extensions::SidebarEffect::SetError(None));
                    }
                    crate::extensions::SidebarCommand::ActivateView(id) => {
                        activate_views.push(id);
                    }
                    crate::extensions::SidebarCommand::FocusTarget => {
                        effects.push(crate::extensions::SidebarEffect::FocusTarget);
                    }
                    crate::extensions::SidebarCommand::SetWorkspacePath(path) => {
                        effects.push(crate::extensions::SidebarEffect::SetWorkspacePath(path));
                    }
                    crate::extensions::SidebarCommand::SetWorkspaceRoots(roots) => {
                        effects.push(crate::extensions::SidebarEffect::SetWorkspaceRoots(roots));
                    }
                    crate::extensions::SidebarCommand::RunCommand { pane_id, command } => {
                        effects.push(crate::extensions::SidebarEffect::RunCommand {
                            pane_id,
                            command,
                        });
                    }
                }
            }
            if !effects.is_empty() {
                self.apply_sidebar_effects(effects);
            }

            for id in activate_views {
                self.activate_extension_log_view(&id);
            }
            return false;
        }

        if self.forward_key_to_focused_pane(code, modifiers) {
            return false;
        }

        false
    }

    fn forward_key_to_focused_pane(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        let Some(bytes) = key_to_pty_bytes(code, modifiers) else {
            return false;
        };

        let mut should_clear = false;
        let mut handled_in_log_mode = false;

        if let Some(session) = self.panes.get_mut(&self.state.focused) {
            if session.last_command.starts_with("buffer-log:") {
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_up,
                ) {
                    let height = 20;
                    session.cursor_y = session.cursor_y.saturating_add(1);
                    if session.cursor_y >= session.scroll + height - 2 {
                        session.scroll = session.scroll.saturating_add(1);
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_down,
                ) {
                    if session.cursor_y > 0 {
                        session.cursor_y -= 1;
                        if session.cursor_y < session.scroll {
                            session.scroll = session.cursor_y;
                        }
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_page_up,
                ) {
                    session.scroll = session.scroll.saturating_add(20);
                    session.cursor_y = session.cursor_y.saturating_add(20);
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_page_down,
                ) {
                    if session.scroll > 20 {
                        session.scroll = session.scroll.saturating_sub(20);
                    } else {
                        session.scroll = 0;
                    }
                    session.cursor_y = session.cursor_y.saturating_sub(20);
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_right,
                ) {
                    let total_lines = session.lines.len();
                    let current_line_idx = total_lines.saturating_sub(1 + session.cursor_y);
                    let line_len = session
                        .lines
                        .get(current_line_idx)
                        .map(|l| l.len())
                        .unwrap_or(0);

                    if session.cursor_x >= line_len {
                        if session.cursor_y > 0 {
                            session.cursor_y -= 1;
                            if session.scroll > 0 {
                                session.scroll -= 1;
                            }
                            session.cursor_x = 0;
                            session.horizontal_scroll = 0;
                        }
                    } else {
                        session.cursor_x += 1;
                        if session.cursor_x >= 20 {
                            session.horizontal_scroll = session.horizontal_scroll.saturating_add(1);
                        }
                    }
                    return true;
                }
                if crate::extensions::matches_shortcut_bindings(
                    code,
                    modifiers,
                    &self.config.shortcuts.nav_left,
                ) {
                    if session.cursor_x > 0 {
                        session.cursor_x -= 1;
                        if session.cursor_x < session.horizontal_scroll {
                            session.horizontal_scroll = session.cursor_x;
                        }
                    } else {
                        let total_lines = session.lines.len();
                        if session.cursor_y + 1 < total_lines {
                            session.cursor_y += 1;
                            session.scroll += 1;
                            let prev_line_idx = total_lines.saturating_sub(1 + session.cursor_y);
                            session.cursor_x = session
                                .lines
                                .get(prev_line_idx)
                                .map(|l| l.len())
                                .unwrap_or(0);
                        }
                    }
                    return true;
                }

                match code {
                    KeyCode::Char('l') if modifiers.contains(KeyModifiers::CONTROL) => {
                        should_clear = true;
                        handled_in_log_mode = true;
                    }
                    KeyCode::Char(c) => {
                        session.input_buffer.push(c);

                        let buffer_str = session.input_buffer.as_str();
                        let mut matched = false;

                        let is_match = |bindings: &crate::config::ShortcutBindings| {
                            bindings.iter().any(|b| b.replace(" ", "") == buffer_str)
                        };
                        let is_potential_prefix = |bindings: &crate::config::ShortcutBindings| {
                            bindings.iter().any(|b| {
                                let norm = b.replace(" ", "");
                                norm.starts_with(buffer_str) && norm.len() > buffer_str.len()
                            })
                        };

                        if is_match(&self.config.shortcuts.log_clear) {
                            should_clear = true;
                            matched = true;
                        } else if is_match(&self.config.shortcuts.log_top) {
                            session.scroll = 1000000;
                            matched = true;
                        } else if is_match(&self.config.shortcuts.log_bottom) {
                            session.scroll = 0;
                            matched = true;
                        }

                        if matched {
                            let has_longer = is_potential_prefix(&self.config.shortcuts.log_clear)
                                || is_potential_prefix(&self.config.shortcuts.log_top)
                                || is_potential_prefix(&self.config.shortcuts.log_bottom);

                            if !has_longer {
                                session.input_buffer.clear();
                            }
                        } else if session.input_buffer.len() > 10 {
                            session.input_buffer.clear();
                        }
                        handled_in_log_mode = true;
                    }
                    _ => {}
                }

                if handled_in_log_mode {
                    if !should_clear {
                        return true;
                    }
                } else {
                    return true;
                }
            }
        }

        if should_clear {
            self.clear_pane_logs(self.state.focused);
            return true;
        }

        let Some(session) = self.panes.get_mut(&self.state.focused) else {
            return false;
        };

        if self.state.focused == 6 {
            return true;
        }

        match code {
            KeyCode::Char(c) if is_plain_text_input(modifiers) => {
                session.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                session.input_buffer.pop();
            }
            KeyCode::Enter => {
                let trimmed = session.input_buffer.trim();
                if !trimmed.is_empty() {
                    session.last_command = trimmed.to_string();
                }
                session.input_buffer.clear();
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::Esc => {
                session.input_buffer.clear();
            }
            _ => {}
        };

        if session.writer.write_all(&bytes).is_err() {
            self.status_message = format!(
                "Write error: {}",
                io::Error::from(io::ErrorKind::BrokenPipe)
            );
            return false;
        }
        if session.writer.flush().is_err() {
            self.status_message = format!(
                "Flush error: {}",
                io::Error::from(io::ErrorKind::BrokenPipe)
            );
            return false;
        }
        true
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> bool {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.focus_pane_at_position(mouse.column, mouse.row);

                if let Some(rect) = self.pane_rect(self.state.focused) {
                    if mouse.row == rect.y {
                        if let Some(session) = self.panes.get(&self.state.focused) {
                            if session.last_command.starts_with("buffer-log:") {
                                let clear_hint = self
                                    .config
                                    .shortcuts
                                    .log_clear
                                    .0
                                    .first()
                                    .map(|s| s.replace(" ", ""))
                                    .unwrap_or_else(|| "ggdG".to_string());
                                let hint_width = clear_hint.len() as u16 + 3;
                                let button_width = 8 + hint_width;
                                if mouse.column >= rect.x + 2
                                    && mouse.column <= rect.x + 2 + button_width
                                {
                                    self.clear_pane_logs(self.state.focused);
                                    return false;
                                }
                            }
                        }
                    }
                }

                self.drag_split_index = self.find_split_boundary_index(mouse.column, mouse.row);
                if self.drag_split_index.is_none() {
                    if self.is_nav_panel_mode(self.state.focused) {
                        if let Some(inner) = self.pane_inner_area(NAV_PANE_ID) {
                            let effects =
                                self.sidebar
                                    .handle_nav_click(inner, mouse.column, mouse.row);
                            if !effects.is_empty() {
                                self.state.focused = SIDEBAR_PANE_ID;
                                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                            }
                            self.apply_sidebar_effects(effects);
                        }
                    } else if self.state.focused == SIDEBAR_PANE_ID {
                        if let Some(inner) = self.pane_inner_area(SIDEBAR_PANE_ID) {
                            let effects =
                                self.sidebar
                                    .handle_active_click(inner, mouse.column, mouse.row);
                            self.apply_sidebar_effects(effects);
                        }
                    } else if self.state.focused == OUTPUT_PANE_ID {
                        if let Some(inner) = self.pane_inner_area(OUTPUT_PANE_ID) {
                            let commands =
                                self.output_sidebar
                                    .handle_click(inner, mouse.column, mouse.row);
                            let mut effects = Vec::new();
                            let mut activate_views: Vec<String> = Vec::new();
                            for cmd in commands {
                                match cmd {
                                    crate::extensions::SidebarCommand::OpenFile {
                                        path,
                                        line_number,
                                        focus,
                                    } => {
                                        effects.push(crate::extensions::SidebarEffect::OpenFile {
                                            path,
                                            line_number,
                                            focus,
                                        });
                                    }
                                    crate::extensions::SidebarCommand::SetStatus(msg) => {
                                        effects.push(crate::extensions::SidebarEffect::SetStatus(
                                            Some(msg),
                                        ));
                                    }
                                    crate::extensions::SidebarCommand::ClearStatus => {
                                        effects.push(crate::extensions::SidebarEffect::SetStatus(
                                            None,
                                        ));
                                    }
                                    crate::extensions::SidebarCommand::SetError(msg) => {
                                        effects.push(crate::extensions::SidebarEffect::SetError(
                                            Some(msg),
                                        ));
                                    }
                                    crate::extensions::SidebarCommand::ClearError => {
                                        effects
                                            .push(crate::extensions::SidebarEffect::SetError(None));
                                    }
                                    crate::extensions::SidebarCommand::ActivateView(id) => {
                                        activate_views.push(id);
                                    }
                                    crate::extensions::SidebarCommand::FocusTarget => {
                                        effects.push(crate::extensions::SidebarEffect::FocusTarget);
                                    }
                                    crate::extensions::SidebarCommand::SetWorkspacePath(path) => {
                                        effects.push(
                                            crate::extensions::SidebarEffect::SetWorkspacePath(
                                                path,
                                            ),
                                        );
                                    }
                                    crate::extensions::SidebarCommand::SetWorkspaceRoots(roots) => {
                                        effects.push(
                                            crate::extensions::SidebarEffect::SetWorkspaceRoots(
                                                roots,
                                            ),
                                        );
                                    }
                                    crate::extensions::SidebarCommand::RunCommand {
                                        pane_id,
                                        command,
                                    } => {
                                        effects.push(
                                            crate::extensions::SidebarEffect::RunCommand {
                                                pane_id,
                                                command,
                                            },
                                        );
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
                    }
                }
                false
            }
            MouseEventKind::Down(MouseButton::Right) => false,
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(split_index) = self.drag_split_index {
                    self.resize_split_at(split_index, mouse.column, mouse.row);
                }
                false
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag_split_index = None;
                false
            }
            _ => false,
        }
    }

    fn focus_pane_at_position(&mut self, column: u16, row: u16) {
        if let Some(pane_id) = pane_id_at_position(&self.layout, self.last_area, column, row) {
            self.state.focused = pane_id;
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
        }
    }

    fn find_split_boundary_index(&self, column: u16, row: u16) -> Option<usize> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return None;
        }
        let mut boundaries = Vec::new();
        collect_split_boundaries(&self.layout, content_area(self.last_area), &mut boundaries);
        boundaries
            .into_iter()
            .find(|boundary| contains_point(boundary.area, column, row))
            .map(|boundary| boundary.index)
    }

    fn resize_split_at(&mut self, split_index: usize, column: u16, row: u16) {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return;
        }
        let mut boundaries = Vec::new();
        collect_split_boundaries(&self.layout, content_area(self.last_area), &mut boundaries);
        let Some(boundary) = boundaries
            .into_iter()
            .find(|value| value.index == split_index)
        else {
            return;
        };

        let ratio = match boundary.direction {
            SplitDirection::Vertical => {
                let width = boundary.container.width.max(1) as f32;
                (column.saturating_sub(boundary.container.x)) as f32 / width
            }
            SplitDirection::Horizontal => {
                let height = boundary.container.height.max(1) as f32;
                (row.saturating_sub(boundary.container.y)) as f32 / height
            }
        };

        if set_split_ratio_by_index(&mut self.layout, split_index, ratio) {
            self.status_message = String::new();
            let _ = self.resize_pty_sessions();
        }
    }

    fn is_nav_panel_mode(&self, pane_id: PaneId) -> bool {
        pane_id == NAV_PANE_ID
    }

    fn split_focused(&mut self, direction: SplitDirection) {
        let target = self.state.focused;
        if !self.panes.contains_key(&target) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }
        let new_pane_id = self.allocate_pane_id();
        if !split_leaf(&mut self.layout, target, new_pane_id, direction) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }
        match create_pane_session(
            new_pane_id,
            &self.shell,
            "",
            &self.cwd,
            self.output_tx.clone(),
        ) {
            Ok(session) => {
                self.panes.insert(new_pane_id, session);
                self.state.focused = new_pane_id;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                self.status_message = String::new();
                let _ = self.resize_pty_sessions();
            }
            Err(error) => {
                self.status_message = error.to_string();
            }
        }
    }

    fn add_tab_focused(&mut self) {
        let target = self.state.focused;
        if self.is_persistent_pane(target) {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }
        if !self.panes.contains_key(&target) {
            self.status_message = std::io::Error::from(std::io::ErrorKind::NotFound).to_string();
            return;
        }
        let new_pane_id = self.allocate_pane_id();
        if !crate::layout::add_tab(&mut self.layout, target, new_pane_id) {
            self.status_message = std::io::Error::from(std::io::ErrorKind::NotFound).to_string();
            return;
        }
        match create_pane_session(
            new_pane_id,
            &self.shell,
            "",
            &self.cwd,
            self.output_tx.clone(),
        ) {
            Ok(session) => {
                self.panes.insert(new_pane_id, session);
                self.state.focused = new_pane_id;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                let _ = self.resize_pty_sessions();
            }
            Err(e) => {
                self.set_pane_error(new_pane_id, e.to_string());
            }
        }
    }

    fn close_focused_pane(&mut self) {
        self.close_pane_by_id(self.state.focused);
    }

    fn close_pane_by_id(&mut self, target: PaneId) {
        if self.is_persistent_pane(target) {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }
        let mut ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut ids);
        if ids.len() <= 1 {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }

        let mut next_focus = None;
        if self.state.focused == target {
            if let Some(panes) = crate::layout::get_tab_group(&self.layout, target) {
                if let Some(pos) = panes.iter().position(|&p| p == target) {
                    if panes.len() > 1 {
                        if pos > 0 {
                            next_focus = Some(panes[pos - 1]);
                        } else {
                            next_focus = Some(panes[pos + 1]);
                        }
                    }
                }
            }
        }

        if !crate::layout::remove_leaf(&mut self.layout, target) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }

        if let Some(mut session) = self.panes.remove(&target) {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        if self.state.focused == target {
            if let Some(next) = next_focus {
                self.state.focused = next;
            } else {
                let mut remaining = Vec::new();
                crate::layout::collect_leaf_ids(&self.layout, &mut remaining);
                if let Some(next) = remaining.first().copied() {
                    self.state.focused = next;
                }
            }
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
        }
        self.status_message = String::new();
        let _ = self.resize_pty_sessions();
    }

    fn allocate_pane_id(&mut self) -> PaneId {
        let pane_id = self.state.next_pane_id.max(1);
        self.state.next_pane_id = pane_id.saturating_add(1);
        pane_id
    }

    fn is_persistent_pane(&self, pane_id: PaneId) -> bool {
        self_managed_pane(pane_id)
    }

    fn ensure_pane(&mut self, pane_id: PaneId) {
        let mut ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut ids);
        if !ids.contains(&pane_id) {
            let split_source = if ids.contains(&SIDEBAR_PANE_ID) {
                SIDEBAR_PANE_ID
            } else if ids.contains(&NAV_PANE_ID) {
                NAV_PANE_ID
            } else {
                ids[0]
            };
            crate::layout::split_leaf(
                &mut self.layout,
                split_source,
                pane_id,
                crate::layout::SplitDirection::Vertical,
            );
        }
        crate::layout::activate_tab(&mut self.layout, pane_id);
    }

    fn apply_sidebar_effects(&mut self, effects: Vec<crate::extensions::SidebarEffect>) {
        for effect in effects {
            match effect {
                crate::extensions::SidebarEffect::OpenFile {
                    path,
                    line_number: _,
                    focus,
                } => {
                    self.open_files.insert(path.clone());
                    let nvim_cmd = format!("nvim {}", shell_quote(path.to_string_lossy().as_ref()));
                    self.run_command_in_pane(FILE_OPEN_TARGET_PANE_ID, &nvim_cmd, focus);
                    self.sidebar
                        .notify_open_files_changed(self.open_files.iter().cloned().collect());
                }
                crate::extensions::SidebarEffect::RunCommand { pane_id, command } => {
                    self.run_command_in_pane(pane_id, &command, true);
                }
                crate::extensions::SidebarEffect::SetStatus(message) => {
                    self.status_message = message.unwrap_or_default();
                }
                crate::extensions::SidebarEffect::SetError(message) => match message {
                    Some(message) => self.set_pane_error(SIDEBAR_PANE_ID, message),
                    None => self.clear_pane_error(),
                },
                crate::extensions::SidebarEffect::FocusTarget => {
                    self.state.focused = FILE_OPEN_TARGET_PANE_ID;
                    crate::layout::activate_tab(&mut self.layout, self.state.focused);
                }
                crate::extensions::SidebarEffect::SetWorkspacePath(path) => {
                    self.cwd = path.clone();
                    self.sidebar.reset(&self.cwd);
                    self.status_message = format!("Workspace set to {}", self.cwd.display());
                }
                crate::extensions::SidebarEffect::SetWorkspaceRoots(roots) => {
                    self.roots = roots.clone();
                    self.sidebar.notify_roots_changed(self.roots.clone());
                    self.status_message =
                        format!("Workspace roots updated ({} folders)", self.roots.len());
                }
            }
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

    fn render(&self, frame: &mut Frame<'_>) {
        let content = content_area(frame.area());
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);

        for (pane_id, rect) in rects {
            if pane_id == OUTPUT_PANE_ID {
                let focused = pane_id == self.state.focused;
                let border_style = if focused {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default().fg(Color::Gray)
                };

                let mut pane_title = format!("[ W{} ] ", pane_id);
                if let Some(tab_group) = crate::layout::get_tab_group(&self.layout, pane_id) {
                    for (i, &t_id) in tab_group.iter().enumerate() {
                        let display_index = i + 1;
                        let is_active = t_id == pane_id;
                        let active_marker = if is_active { "*" } else { "" };
                        let preview_source = if self.is_nav_panel_mode(t_id) {
                            self.sidebar.nav_command_label()
                        } else if t_id == SIDEBAR_PANE_ID {
                            self.sidebar.active_command_label()
                        } else if let Some(s) = self.panes.get(&t_id) {
                            s.last_command.clone()
                        } else {
                            "idle".to_string()
                        };
                        pane_title.push_str(&format!(
                            "[ T{}{}{} ] ",
                            display_index,
                            active_marker,
                            command_preview(&preview_source)
                        ));
                    }
                }
                let pane_title = format!(
                    "{} | cmd:{}",
                    pane_title.trim_end(),
                    self.output_sidebar.command_label()
                );

                let block = Block::default()
                    .title(pane_title)
                    .borders(Borders::ALL)
                    .border_style(border_style);
                let inner = block.inner(rect);
                frame.render_widget(block, rect);

                let all_lines = self.output_sidebar.list_lines();
                let total = all_lines.len() + 1;
                let height = inner.height.saturating_sub(0) as usize;
                let visible = height.max(1);
                let start = if let Some(session) = self.panes.get(&pane_id) {
                    session.scroll.min(total.saturating_sub(visible))
                } else {
                    0usize
                };
                let end = (start + visible).min(total);
                let slice = all_lines
                    .into_iter()
                    .chain(std::iter::once("".to_string()))
                    .skip(start)
                    .take(end - start)
                    .collect::<Vec<_>>();
                let body = Paragraph::new(slice.join("\n")).wrap(Wrap { trim: false });
                frame.render_widget(body, inner);
                continue;
            }

            if let Some(session) = self.panes.get(&pane_id) {
                self.render_pane(frame, rect, pane_id, session);
            }
        }

        self.render_status(frame);
        self.render_shortcuts_help(frame);
        self.file_search_popup.render(frame);
        self.render_pane_error(frame);
    }

    fn render_pane(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        pane_id: PaneId,
        session: &PaneSession,
    ) {
        let focused = pane_id == self.state.focused;
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        };

        fn contains(node: &LayoutNode, target: PaneId) -> bool {
            match node {
                LayoutNode::TabGroup { panes, .. } => panes.contains(&target),
                LayoutNode::Split { first, second, .. } => {
                    contains(first, target) || contains(second, target)
                }
            }
        }

        fn representative(node: &LayoutNode, target: PaneId) -> Option<PaneId> {
            match node {
                LayoutNode::TabGroup { panes, .. } => {
                    if panes.contains(&target) {
                        Some(panes[0])
                    } else {
                        None
                    }
                }
                LayoutNode::Split { first, second, .. } => {
                    let in_first = contains(first, target);
                    let in_second = contains(second, target);
                    if in_first && in_second {
                        let mut ids = Vec::new();
                        crate::layout::collect_leaf_ids(node, &mut ids);
                        ids.into_iter().next()
                    } else if in_first {
                        representative(first, target)
                    } else if in_second {
                        representative(second, target)
                    } else {
                        None
                    }
                }
            }
        }

        let window_rep = representative(&self.layout, pane_id).unwrap_or(pane_id);
        let mut pane_title = format!("[ W{} ] ", window_rep);
        if let Some(tab_group) = crate::layout::get_tab_group(&self.layout, pane_id) {
            for (i, &t_id) in tab_group.iter().enumerate() {
                let display_index = i + 1;
                let is_active = t_id == pane_id;
                let active_marker = if is_active { "*" } else { "" };
                let preview_source = if self.is_nav_panel_mode(t_id) {
                    self.sidebar.nav_command_label()
                } else if t_id == SIDEBAR_PANE_ID {
                    self.sidebar.active_command_label()
                } else if let Some(s) = self.panes.get(&t_id) {
                    s.last_command.clone()
                } else {
                    "idle".to_string()
                };
                pane_title.push_str(&format!(
                    "[ T{}{}{} ] ",
                    display_index,
                    active_marker,
                    command_preview(&preview_source)
                ));
            }
        }
        let pane_command = if self.is_nav_panel_mode(pane_id) {
            self.sidebar.nav_command_label()
        } else if pane_id == SIDEBAR_PANE_ID {
            self.sidebar.active_command_label()
        } else {
            session.last_command.clone()
        };

        let mut title_spans = vec![];
        if session.last_command.starts_with("buffer-log:") {
            let clear_hint = self
                .config
                .shortcuts
                .log_clear
                .0
                .first()
                .map(|s| s.replace(" ", ""))
                .unwrap_or_else(|| "ggdG".to_string());
            title_spans.push(Span::styled(
                format!(" [Clear ({})] ", clear_hint),
                Style::default().fg(Color::Yellow).bg(Color::DarkGray),
            ));
            title_spans.push(Span::raw(" "));
        }
        title_spans.push(Span::raw(format!(
            "{} | cmd:{}",
            pane_title.trim_end(),
            pane_command
        )));

        let block = Block::default()
            .title(Line::from(title_spans))
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        if self.is_nav_panel_mode(pane_id) {
            let body =
                Paragraph::new(self.sidebar.nav_lines().join("\n")).wrap(Wrap { trim: false });
            frame.render_widget(body, inner);
        } else if pane_id == SIDEBAR_PANE_ID {
            let all_lines = self.sidebar.active_lines(inner.width);
            let scroll = self.sidebar.active_scroll();
            let height = inner.height as usize;
            let visible: Vec<ratatui::text::Line<'static>> =
                all_lines.into_iter().skip(scroll).take(height).collect();
            let body = Paragraph::new(visible);
            frame.render_widget(body, inner);
        } else if session.last_command.starts_with("buffer-log:") {
            let all_rows_styled = if let Some((_, rows)) = &session.log_cache {
                rows
            } else {
                return;
            };

            let total = all_rows_styled.len();
            let height = inner.height as usize;
            let visible = height.max(1);

            let start_idx = if total <= visible {
                0usize
            } else {
                let max_scroll = total.saturating_sub(visible);
                let scroll = session.scroll.min(max_scroll);
                total.saturating_sub(visible).saturating_sub(scroll)
            };
            let end_idx = (start_idx + visible).min(total);

            let rows_to_show = all_rows_styled
                .iter()
                .skip(start_idx)
                .take(end_idx - start_idx)
                .cloned()
                .collect::<Vec<_>>();

            let body = Paragraph::new(rows_to_show).scroll((0, session.horizontal_scroll as u16));
            frame.render_widget(body, inner);
        } else {
            let lines = session
                .terminal
                .screen()
                .contents()
                .lines()
                .map(|line| line.to_string())
                .collect::<Vec<String>>();
            let body = Paragraph::new(lines.join("\n")).wrap(Wrap { trim: false });
            frame.render_widget(body, inner);
        }

        if focused {
            if let Some(position) = self.pane_cursor_position(pane_id, inner, session) {
                frame.set_cursor_position(position);
            }
        }
    }

    fn pane_cursor_position(
        &self,
        pane_id: PaneId,
        inner: Rect,
        session: &PaneSession,
    ) -> Option<Position> {
        if inner.width == 0 || inner.height == 0 || self.show_shortcuts_help {
            return None;
        }
        if self
            .pane_error
            .as_ref()
            .is_some_and(|pane_error| pane_error.pane_id == pane_id)
        {
            return None;
        }
        if self.is_nav_panel_mode(pane_id) {
            return None;
        }
        if session.last_command.starts_with("buffer-log:") {
            let mut total_rows = 0;
            for l in session.lines.iter() {
                total_rows += wrap_text_to_lines(l, inner.width as usize).len();
            }
            total_rows += 3;

            let height = inner.height as usize;
            let visible = height.max(1);

            let start_idx = if total_rows <= visible {
                0usize
            } else {
                let max_scroll = total_rows.saturating_sub(visible);
                let scroll = session.scroll.min(max_scroll);
                total_rows.saturating_sub(visible).saturating_sub(scroll)
            };

            let last_line_idx = total_rows.saturating_sub(3);
            let row_offset = (last_line_idx as i64) - (start_idx as i64);
            let _visible_row = row_offset.clamp(0, (visible as i64) - 1) as u16;

            let cx = (session.cursor_x as u16)
                .saturating_sub(session.horizontal_scroll as u16)
                .min(inner.width.saturating_sub(1));
            let cy = (inner.height.saturating_sub(1))
                .saturating_sub(session.cursor_y.saturating_sub(session.scroll) as u16)
                .min(inner.height.saturating_sub(1));
            return Some(Position::new(inner.x + cx, inner.y + cy));
        }
        if pane_id == SIDEBAR_PANE_ID {
            return None;
        }
        self.terminal_cursor_position(inner, session)
    }

    fn terminal_cursor_position(&self, inner: Rect, session: &PaneSession) -> Option<Position> {
        let screen = session.terminal.screen();
        if screen.hide_cursor() {
            return None;
        }
        let (row, column) = screen.cursor_position();
        cursor_position_in_area(inner, column as usize, row as usize, 0)
    }

    fn pane_inner_area(&self, pane_id: PaneId) -> Option<Rect> {
        let content = content_area(self.last_area);
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        rects
            .into_iter()
            .find(|(current_id, _)| *current_id == pane_id)
            .map(|(_, rect)| Block::default().borders(Borders::ALL).inner(rect))
    }

    fn focused_command_label(&self) -> String {
        if self.is_nav_panel_mode(self.state.focused) {
            self.sidebar.nav_command_label()
        } else if self.state.focused == SIDEBAR_PANE_ID {
            self.sidebar.active_command_label()
        } else {
            self.panes
                .get(&self.state.focused)
                .map(|session| session.last_command.clone())
                .unwrap_or_default()
        }
    }

    fn render_status(&self, frame: &mut Frame<'_>) {
        let area = frame.area();
        let status = Rect::new(
            area.x,
            area.y + area.height.saturating_sub(STATUS_HEIGHT),
            area.width,
            STATUS_HEIGHT,
        );
        let shortcuts = &self.config.shortcuts;
        let controls = format!(
            "{} split-v | {} split-h | {} wider | {} narrower | {} taller | {} shorter | {} focus-next | {} focus-prev | {} close | {} reset | {} help | {} quit",
            &shortcuts.split_vertical,
            &shortcuts.split_horizontal,
            &shortcuts.resize_width_increase,
            &shortcuts.resize_width_decrease,
            &shortcuts.resize_height_increase,
            &shortcuts.resize_height_decrease,
            &shortcuts.focus_next,
            &shortcuts.focus_previous,
            &shortcuts.close_pane,
            &shortcuts.reset_layout,
            &shortcuts.help,
            &shortcuts.quit
        );
        let focused_pane = self.state.focused;
        let focused_cmd = self
            .panes
            .get(&focused_pane)
            .map(|s| s.last_command.clone())
            .unwrap_or_else(|| "<none>".to_string());
        let text = format!(
            "{} | sidebar:{} | focused:W{} {} | Cmd: {} | {}",
            controls,
            self.sidebar.active_label(),
            focused_pane,
            self.focused_command_label(),
            focused_cmd,
            self.status_message
        );
        let widget = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(widget, status);
    }

    fn render_shortcuts_help(&self, frame: &mut Frame<'_>) {
        if !self.show_shortcuts_help {
            return;
        }
        let area = centered_rect(HELP_POPUP_WIDTH, HELP_POPUP_HEIGHT, frame.area());
        let block = Block::default()
            .title("Shortcuts")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        let shortcuts = &self.config.shortcuts;
        let mut lines = vec![
            format!("{} : split vertically", &shortcuts.split_vertical),
            format!("{} : split horizontally", &shortcuts.split_horizontal),
            format!("{} : focus next pane", &shortcuts.focus_next),
            format!("{} : focus previous pane", &shortcuts.focus_previous),
            format!("{} : close focused pane", &shortcuts.close_pane),
            format!("{} : reset layout", &shortcuts.reset_layout),
            format!(
                "{} : increase focused pane width",
                &shortcuts.resize_width_increase
            ),
            format!(
                "{} : decrease focused pane width",
                &shortcuts.resize_width_decrease
            ),
            format!(
                "{} : increase focused pane height",
                &shortcuts.resize_height_increase
            ),
            format!(
                "{} : decrease focused pane height",
                &shortcuts.resize_height_decrease
            ),
            format!("{} : toggle this help", &shortcuts.help),
            format!("{} : quit app", &shortcuts.quit),
        ];
        lines.extend(self.sidebar.help_lines(&self.config));
        lines.push("Mouse: drag split to resize, click to focus".to_string());
        lines.push("Mouse: native terminal selection/context menu".to_string());
        lines.push("Reference: docs/neovim-shortcuts-reference.md".to_string());
        frame.render_widget(Paragraph::new(lines.join("\n")), inner);
    }

    fn render_pane_error(&self, frame: &mut Frame<'_>) {
        let Some(pane_error) = &self.pane_error else {
            return;
        };
        let content = content_area(frame.area());
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        let Some((_, pane_area)) = rects
            .into_iter()
            .find(|(pane_id, _)| *pane_id == pane_error.pane_id)
        else {
            return;
        };

        let popup = centered_rect_within(ERROR_POPUP_WIDTH, ERROR_POPUP_HEIGHT, pane_area);
        let block = Block::default()
            .title(format!("Error P{}", pane_error.pane_id))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red));
        let inner = block.inner(popup);

        frame.render_widget(Clear, popup);
        frame.render_widget(block, popup);
        frame.render_widget(
            Paragraph::new(format!("{}\nEsc: close", pane_error.message))
                .style(Style::default().fg(Color::Red)),
            inner,
        );
    }

    fn build_persisted_state(&self) -> PersistedState {
        let mut pane_commands = BTreeMap::new();
        for (id, session) in &self.panes {
            pane_commands.insert(*id, session.last_command.clone());
        }
        self.state.to_persisted(
            self.layout.clone(),
            pane_commands,
            self.sidebar.persisted_active_view(),
            self.sidebar.persisted_extension_state(),
        )
    }

    fn handle_global_shortcut_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Option<bool> {
        let key = KeyComboEvent { code, modifiers };

        if !self.pending_shortcut.is_empty() {
            let mut candidate = self.pending_shortcut.clone();
            candidate.push(key);
            if let Some(should_quit) = self.execute_global_shortcut(&candidate) {
                self.pending_shortcut.clear();
                return Some(should_quit);
            }
            if self.global_shortcut_has_prefix(&candidate) {
                self.pending_shortcut = candidate;
                return Some(false);
            }
            self.pending_shortcut.clear();
        }

        let sequence = [key];
        if let Some(should_quit) = self.execute_global_shortcut(&sequence) {
            return Some(should_quit);
        }
        if self.global_shortcut_has_prefix(&sequence) {
            self.pending_shortcut = vec![key];
            return Some(false);
        }
        None
    }

    fn execute_global_shortcut(&mut self, sequence: &[KeyComboEvent]) -> Option<bool> {
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.file_search_popup) {
            self.file_search_popup.show();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.help) {
            self.show_shortcuts_help = !self.show_shortcuts_help;
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.split_vertical) {
            self.split_focused(SplitDirection::Vertical);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.split_horizontal) {
            self.split_focused(SplitDirection::Horizontal);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.new_tab) {
            self.add_tab_focused();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.focus_next) {
            self.cycle_focus();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.focus_previous) {
            self.cycle_focus_previous();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.close_pane) {
            self.close_focused_pane();
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.reset_layout) {
            if let Err(error) = self.reset_layout() {
                self.status_message = error.to_string();
            }
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_width_increase) {
            self.resize_focused_pane_width(PANE_WIDTH_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_width_decrease) {
            self.resize_focused_pane_width(-PANE_WIDTH_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_height_increase) {
            self.resize_focused_pane_height(PANE_HEIGHT_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_height_decrease) {
            self.resize_focused_pane_height(-PANE_HEIGHT_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.quit) {
            return Some(true);
        }
        None
    }

    fn global_shortcut_has_prefix(&self, sequence: &[KeyComboEvent]) -> bool {
        let bindings = [
            &self.config.shortcuts.help,
            &self.config.shortcuts.split_vertical,
            &self.config.shortcuts.split_horizontal,
            &self.config.shortcuts.new_tab,
            &self.config.shortcuts.focus_next,
            &self.config.shortcuts.focus_previous,
            &self.config.shortcuts.close_pane,
            &self.config.shortcuts.reset_layout,
            &self.config.shortcuts.resize_width_increase,
            &self.config.shortcuts.resize_width_decrease,
            &self.config.shortcuts.resize_height_increase,
            &self.config.shortcuts.resize_height_decrease,
            &self.config.shortcuts.quit,
        ];

        bindings
            .into_iter()
            .any(|binding| shortcut_bindings_have_prefix(sequence, binding))
    }
}

fn self_heal_state_for_default_layout(state: &mut AppState, next_id: &mut PaneId) {
    state.focused = SIDEBAR_PANE_ID;
    state.next_pane_id = state.next_pane_id.max(6);
    *next_id = (*next_id).max(6);
}

fn default_layout_tree() -> LayoutNode {
    LayoutNode::Split {
        direction: SplitDirection::Vertical,
        ratio: DEFAULT_LEFT_SIDEBAR_RATIO,
        first: Box::new(LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: DEFAULT_NAV_WITHIN_LEFT_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![NAV_PANE_ID],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![SIDEBAR_PANE_ID],
            }),
        }),
        second: Box::new(LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 2.0 / 3.0,
            first: Box::new(LayoutNode::Split {
                direction: SplitDirection::Vertical,
                ratio: 2.0 / 3.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![FILE_OPEN_TARGET_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![4],
                }),
            }),
            second: Box::new(LayoutNode::Split {
                direction: SplitDirection::Vertical,
                ratio: 1.0 / 4.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![OUTPUT_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![6],
                }),
            }),
        }),
    }
}

fn matches_legacy_default_layout(layout: &LayoutNode) -> bool {
    matches_legacy_four_pane_layout(layout) || matches_legacy_three_pane_layout(layout)
}

fn matches_legacy_four_pane_layout(layout: &LayoutNode) -> bool {
    match layout {
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio,
            first,
            second,
        } if (*ratio - DEFAULT_NAV_RATIO).abs() < LAYOUT_RATIO_TOLERANCE => {
            matches!(
                first.as_ref(),
                LayoutNode::TabGroup {
                    active: 0,
                    panes,
                } if panes == &vec![NAV_PANE_ID]
            ) && matches!(
                second.as_ref(),
                LayoutNode::Split {
                    direction: SplitDirection::Vertical,
                    ratio,
                    first,
                    second,
                } if (*ratio - LEGACY_SIDEBAR_RATIO).abs() < LAYOUT_RATIO_TOLERANCE
                    && matches!(
                        first.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![SIDEBAR_PANE_ID]
                    )
                    && matches!(
                        second.as_ref(),
                        LayoutNode::Split {
                            direction: SplitDirection::Horizontal,
                            first,
                            second,
                            ..
                        } if matches!(
                            first.as_ref(),
                            LayoutNode::TabGroup {
                                active: 0,
                                panes,
                            } if panes == &vec![FILE_OPEN_TARGET_PANE_ID]
                        ) && matches!(
                            second.as_ref(),
                            LayoutNode::TabGroup {
                                active: 0,
                                panes,
                            } if panes == &vec![4]
                        )
                    )
            )
        }
        _ => false,
    }
}

fn matches_legacy_three_pane_layout(layout: &LayoutNode) -> bool {
    match layout {
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio,
            first,
            second,
        } if (*ratio - DEFAULT_LEFT_SIDEBAR_RATIO).abs() < LAYOUT_RATIO_TOLERANCE => {
            matches!(
                first.as_ref(),
                LayoutNode::TabGroup {
                    active: 0,
                    panes,
                } if panes == &vec![NAV_PANE_ID]
            ) && matches!(
                second.as_ref(),
                LayoutNode::Split {
                    direction: SplitDirection::Horizontal,
                    ratio,
                    first,
                    second,
                } if (*ratio - (2.0 / 3.0)).abs() < LAYOUT_RATIO_TOLERANCE
                    && matches!(
                        first.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![SIDEBAR_PANE_ID]
                    )
                    && matches!(
                        second.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![FILE_OPEN_TARGET_PANE_ID]
                    )
            )
        }
        _ => false,
    }
}

fn default_command_for_pane(pane_id: PaneId, config: &crate::config::Config) -> String {
    match pane_id {
        NAV_PANE_ID => String::new(),
        SIDEBAR_PANE_ID => config.commands.pane1_left.clone(),
        FILE_OPEN_TARGET_PANE_ID => config.commands.pane2_right_top.clone(),
        4 => config.commands.pane3_right_bottom.clone(),
        OUTPUT_PANE_ID => "".to_string(),
        _ => "".to_string(),
    }
}

fn self_managed_pane(pane_id: PaneId) -> bool {
    pane_id == NAV_PANE_ID || pane_id == SIDEBAR_PANE_ID
}

fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

fn pane_id_at_position(layout: &LayoutNode, area: Rect, column: u16, row: u16) -> Option<PaneId> {
    let content = content_area(area);
    let mut rects = Vec::new();
    compute_layout_rects(layout, content, &mut rects);
    rects
        .into_iter()
        .find(|(_, rect)| contains_point(*rect, column, row))
        .map(|(pane_id, _)| pane_id)
}

fn content_area(area: Rect) -> Rect {
    let status_height = STATUS_HEIGHT.min(area.height.saturating_sub(1));
    Rect::new(
        area.x,
        area.y,
        area.width,
        area.height.saturating_sub(status_height),
    )
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2));
    let popup_height = height.min(area.height.saturating_sub(2));
    let x = area.x + area.width.saturating_sub(popup_width) / 2;
    let y = area.y + area.height.saturating_sub(popup_height) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

fn centered_rect_within(width: u16, height: u16, area: Rect) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2));
    let popup_height = height.min(area.height.saturating_sub(2));
    let x = area.x + area.width.saturating_sub(popup_width) / 2;
    let y = area.y + area.height.saturating_sub(popup_height) / 2;
    Rect::new(x, y, popup_width, popup_height)
}

fn command_preview(command: &str) -> String {
    let first = command
        .split_whitespace()
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("idle");
    first.chars().take(COMMAND_NAME_LEN).collect::<String>()
}

pub fn parse_key_combo(combo: &str) -> (KeyCode, KeyModifiers) {
    let mut modifiers = KeyModifiers::empty();
    let mut code = KeyCode::Null;

    let parts: Vec<&str> = combo.split('+').collect();
    for part in parts {
        let part_lower = part.to_lowercase();
        match part_lower.as_str() {
            "ctrl" => modifiers.insert(KeyModifiers::CONTROL),
            "alt" => modifiers.insert(KeyModifiers::ALT),
            "shift" => modifiers.insert(KeyModifiers::SHIFT),
            "enter" => code = KeyCode::Enter,
            "esc" | "escape" => code = KeyCode::Esc,
            "tab" => code = KeyCode::Tab,
            "space" => code = KeyCode::Char(' '),
            "up" => code = KeyCode::Up,
            "down" => code = KeyCode::Down,
            "left" => code = KeyCode::Left,
            "right" => code = KeyCode::Right,
            _ => {
                if part.chars().count() == 1 {
                    code = KeyCode::Char(part.chars().next().unwrap());
                }
            }
        }
    }
    (code, modifiers)
}

fn parse_shortcut_sequence(binding: &str) -> Vec<&str> {
    binding
        .split_whitespace()
        .filter(|part| !part.is_empty())
        .collect()
}

pub fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, combo: &str) -> bool {
    let mut actual_mods = modifiers;
    if let KeyCode::Char(c) = code {
        if c.is_ascii_uppercase() || c == '?' || c == '{' || c == '}' || c == '+' || c == '|' {
            actual_mods.insert(KeyModifiers::SHIFT);
        }
    }

    let (target_code, target_mods) = parse_key_combo(combo);

    let mut normalized_code = code;
    let mut normalized_target = target_code;

    if let KeyCode::Char(c) = code {
        normalized_code = KeyCode::Char(c.to_ascii_lowercase());
    }
    if let KeyCode::Char(c) = target_code {
        normalized_target = KeyCode::Char(c.to_ascii_lowercase());
    }

    if normalized_code == KeyCode::Char('/')
        && actual_mods.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char('?')
    {
        normalized_code = KeyCode::Char('?');
    }
    if normalized_code == KeyCode::Char('{')
        && actual_mods.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char('[')
    {
        normalized_code = KeyCode::Char('[');
    }
    if normalized_code == KeyCode::Char('}')
        && actual_mods.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char(']')
    {
        normalized_code = KeyCode::Char(']');
    }

    let is_match = normalized_code == normalized_target;

    if is_match {
        return actual_mods == target_mods;
    }

    false
}

fn shortcut_sequence_matches_binding(sequence: &[KeyComboEvent], binding: &str) -> bool {
    let steps = parse_shortcut_sequence(binding);
    sequence.len() == steps.len()
        && sequence
            .iter()
            .zip(steps)
            .all(|(event, step)| matches_key_combo(event.code, event.modifiers, step))
}

fn shortcut_sequence_prefix_matches_binding(sequence: &[KeyComboEvent], binding: &str) -> bool {
    let steps = parse_shortcut_sequence(binding);
    sequence.len() < steps.len()
        && sequence
            .iter()
            .zip(steps)
            .all(|(event, step)| matches_key_combo(event.code, event.modifiers, step))
}

fn matches_shortcut_sequence(
    sequence: &[KeyComboEvent],
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| shortcut_sequence_matches_binding(sequence, binding))
}

fn shortcut_bindings_have_prefix(
    sequence: &[KeyComboEvent],
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| shortcut_sequence_prefix_matches_binding(sequence, binding))
}

fn layout_contains_pane(node: &LayoutNode, pane_id: PaneId) -> bool {
    match node {
        LayoutNode::TabGroup {
            panes: current_panes,
            active: _,
        } => current_panes.contains(&pane_id),
        LayoutNode::Split { first, second, .. } => {
            layout_contains_pane(first, pane_id) || layout_contains_pane(second, pane_id)
        }
    }
}

fn resize_focused_width_in_layout(node: &mut LayoutNode, pane_id: PaneId, step: f32) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let first_contains = layout_contains_pane(first, pane_id);
            let second_contains = layout_contains_pane(second, pane_id);

            if first_contains {
                if resize_focused_width_in_layout(first, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Vertical {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio + step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let growth_factor = next_ratio / old_ratio;
                        compensate_left_side_fixed(first, pane_id, growth_factor);
                        return true;
                    }
                }
            } else if second_contains {
                if resize_focused_width_in_layout(second, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Vertical {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio - step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let old_second_ratio = 1.0 - old_ratio;
                        let next_second_ratio = 1.0 - next_ratio;
                        let growth_factor = next_second_ratio / old_second_ratio;
                        compensate_left_side_fixed(second, pane_id, growth_factor);
                        return true;
                    }
                }
            }
            false
        }
    }
}

fn resize_focused_height_in_layout(node: &mut LayoutNode, pane_id: PaneId, step: f32) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let first_contains = layout_contains_pane(first, pane_id);
            let second_contains = layout_contains_pane(second, pane_id);

            if first_contains {
                if resize_focused_height_in_layout(first, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Horizontal {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio + step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let growth_factor = next_ratio / old_ratio;
                        compensate_top_side_fixed(first, pane_id, growth_factor);
                        return true;
                    }
                }
            } else if second_contains {
                if resize_focused_height_in_layout(second, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Horizontal {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio - step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let old_second_ratio = 1.0 - old_ratio;
                        let next_second_ratio = 1.0 - next_ratio;
                        let growth_factor = next_second_ratio / old_second_ratio;
                        compensate_top_side_fixed(second, pane_id, growth_factor);
                        return true;
                    }
                }
            }
            false
        }
    }
}

fn compensate_left_side_fixed(node: &mut LayoutNode, pane_id: PaneId, growth_factor: f32) {
    if (growth_factor - 1.0).abs() < 1e-6 {
        return;
    }
    if let LayoutNode::Split {
        direction,
        ratio,
        first,
        second,
    } = node
    {
        if *direction == SplitDirection::Vertical {
            if layout_contains_pane(second, pane_id) {
                let old_ratio = *ratio;
                let next_ratio = clamp_ratio(old_ratio / growth_factor);
                *ratio = next_ratio;

                let second_growth = growth_factor * (1.0 - next_ratio) / (1.0 - old_ratio);
                compensate_left_side_fixed(second, pane_id, second_growth);
            } else if layout_contains_pane(first, pane_id) {
                compensate_left_side_fixed(first, pane_id, growth_factor);
            }
        } else {
            compensate_left_side_fixed(first, pane_id, growth_factor);
            compensate_left_side_fixed(second, pane_id, growth_factor);
        }
    }
}

fn compensate_top_side_fixed(node: &mut LayoutNode, pane_id: PaneId, growth_factor: f32) {
    if (growth_factor - 1.0).abs() < 1e-6 {
        return;
    }
    if let LayoutNode::Split {
        direction,
        ratio,
        first,
        second,
    } = node
    {
        if *direction == SplitDirection::Horizontal {
            if layout_contains_pane(second, pane_id) {
                let old_ratio = *ratio;
                let next_ratio = clamp_ratio(old_ratio / growth_factor);
                *ratio = next_ratio;
                let second_growth = growth_factor * (1.0 - next_ratio) / (1.0 - old_ratio);
                compensate_top_side_fixed(second, pane_id, second_growth);
            } else if layout_contains_pane(first, pane_id) {
                compensate_top_side_fixed(first, pane_id, growth_factor);
            }
        } else {
            compensate_top_side_fixed(first, pane_id, growth_factor);
            compensate_top_side_fixed(second, pane_id, growth_factor);
        }
    }
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

fn shell_quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }
    let escaped = value.replace('\'', "'\\''");
    format!("'{}'", escaped)
}

fn cursor_position_in_area(
    area: Rect,
    column: usize,
    row: usize,
    scroll: usize,
) -> Option<Position> {
    if area.width == 0 || area.height == 0 || row < scroll {
        return None;
    }

    let visible_row = row - scroll;
    if visible_row >= area.height as usize {
        return None;
    }

    let max_column = area.width.saturating_sub(1) as usize;
    Some(Position::new(
        area.x.saturating_add(column.min(max_column) as u16),
        area.y.saturating_add(visible_row as u16),
    ))
}

fn resolve_shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| DEFAULT_SHELL.to_string())
}

fn create_pane_session(
    pane_id: PaneId,
    shell: &str,
    startup_command: &str,
    cwd: &Path,
    output_tx: Sender<PaneOutput>,
) -> Result<PaneSession> {
    let pty_system = NativePtySystem::default();
    let pair = pty_system.openpty(PtySize {
        rows: DEFAULT_ROWS,
        cols: DEFAULT_COLS,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let mut command = CommandBuilder::new(shell);
    command.cwd(cwd);
    let child = pair.slave.spawn_command(command)?;
    let master = pair.master;
    let mut reader = master.try_clone_reader()?;
    let mut writer = master.take_writer()?;
    thread::spawn(move || {
        let mut bytes = [0u8; 4096];
        while let Ok(read_size) = reader.read(&mut bytes) {
            if read_size == 0 {
                break;
            }
            if output_tx
                .send(PaneOutput {
                    pane_id,
                    bytes: bytes[..read_size].to_vec(),
                })
                .is_err()
            {
                break;
            }
        }
    });

    if !startup_command.is_empty() {
        writer.write_all(startup_command.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }

    Ok(PaneSession {
        master,
        writer,
        child,
        terminal: vt100::Parser::new(DEFAULT_ROWS, DEFAULT_COLS, 0),
        lines: VecDeque::new(),
        partial_line: String::new(),
        last_command: startup_command.to_string(),
        input_buffer: String::new(),
        scroll: 0,
        horizontal_scroll: 0,
        cursor_x: 0,
        cursor_y: 0,
        log_cache: None,
    })
}

fn resize_session_to_rect(session: &mut PaneSession, pane_rect: Rect) -> Result<()> {
    let cols = pane_rect.width.saturating_sub(2).max(1);
    let rows = pane_rect.height.saturating_sub(2).max(1);
    session.terminal.set_size(rows, cols);
    session.master.resize(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    Ok(())
}

fn append_output(lines: &mut VecDeque<String>, partial_line: &mut String, chunk: &str) {
    for character in chunk.chars() {
        if character == '\r' {
            continue;
        }
        if character == '\n' {
            lines.push_back(partial_line.clone());
            partial_line.clear();
            while lines.len() > MAX_BUFFER_LINES {
                lines.pop_front();
            }
            continue;
        }
        partial_line.push(character);
    }
}

fn write_line_to_pane(session: &mut PaneSession, line: &str) -> Result<()> {
    if line.is_empty() {
        return Ok(());
    }
    session.writer.write_all(line.as_bytes())?;
    session.writer.write_all(b"\n")?;
    session.writer.flush()?;
    session.last_command = line.to_string();
    Ok(())
}

fn key_to_pty_bytes(code: KeyCode, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    match code {
        KeyCode::Enter => output.push(b'\n'),
        KeyCode::Tab => output.push(b'\t'),
        KeyCode::Backspace => output.push(0x7f),
        KeyCode::Esc => output.push(0x1b),
        KeyCode::Left => output.extend_from_slice(b"\x1b[D"),
        KeyCode::Right => output.extend_from_slice(b"\x1b[C"),
        KeyCode::Up => output.extend_from_slice(b"\x1b[A"),
        KeyCode::Down => output.extend_from_slice(b"\x1b[B"),
        KeyCode::Home => output.extend_from_slice(b"\x1b[H"),
        KeyCode::End => output.extend_from_slice(b"\x1b[F"),
        KeyCode::Delete => output.extend_from_slice(b"\x1b[3~"),
        KeyCode::PageUp => output.extend_from_slice(b"\x1b[5~"),
        KeyCode::PageDown => output.extend_from_slice(b"\x1b[6~"),
        KeyCode::Char(character) => {
            if modifiers.contains(KeyModifiers::CONTROL) {
                let lowered = character.to_ascii_lowercase();
                if lowered.is_ascii_lowercase() {
                    output.push((lowered as u8) - b'a' + 1);
                } else if lowered == ' ' {
                    output.push(0);
                } else {
                    return None;
                }
            } else {
                if modifiers.contains(KeyModifiers::ALT) {
                    output.push(0x1b);
                }
                output.extend_from_slice(character.to_string().as_bytes());
            }
        }
        _ => return None,
    }
    Some(output)
}

fn read_persisted_state(path: &Path) -> Option<PersistedState> {
    let file_content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedState>(&file_content).ok()
}

fn load_persisted_state_for_config(path: &Path, load_state_file: bool) -> PersistedState {
    if !load_state_file {
        return PersistedState::default();
    }
    read_persisted_state(path).unwrap_or_default()
}

fn write_persisted_state(path: &Path, state: &PersistedState) -> Result<()> {
    let json = serde_json::to_string_pretty(state)?;
    fs::write(path, json)?;
    Ok(())
}

fn write_persisted_state_for_config(
    path: &Path,
    state: &PersistedState,
    load_state_file: bool,
) -> Result<()> {
    if !load_state_file {
        return Ok(());
    }
    write_persisted_state(path, state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::extensions::search::SearchSidebar;

    fn create_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let dir = std::env::current_dir()
            .expect("current dir should be available")
            .join("target")
            .join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    fn create_test_app(root: &Path) -> App {
        let (output_tx, _) = mpsc::channel();
        let (_, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();

        let test_toml = r#"
            [shortcuts]
            base_shortcut = ""
            nav_up = ["k", "up"]
            nav_down = ["j", "down"]
            nav_open = ["enter", "right"]
            tree_up = ["k", "up"]
            tree_down = ["j", "down"]
            tree_open = ["enter", "right"]
            tree_parent = ["esc", "left"]
            tree_create_dir_prefix = "n"
            tree_create_dir = "d"
            tree_create_file = "f"
        "#;
        let config = toml::from_str::<crate::config::Config>(test_toml).unwrap_or_default();

        let mut app = App {
            config,
            state: AppState::new(persisted.clone(), root),
            state_path: PathBuf::new(),
            cwd: root.to_path_buf(),
            shell: String::new(),
            layout: default_layout_tree(),
            panes: BTreeMap::new(),
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 100, 40),
            status_message: String::new(),
            show_shortcuts_help: false,
            sidebar: crate::extensions::SidebarHost::new(root, &persisted, &config),
            output_sidebar: crate::extensions::OutputSidebar::new_with_view_order(&[], None),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
            last_output_selected: None,
            file_search_popup: crate::extensions::file_search::FileSearchPopup::new(
                root.to_path_buf(),
            ),
            open_files: std::collections::BTreeSet::new(),
            last_log_poll: Instant::now(),
        };
        app.state.focused = SIDEBAR_PANE_ID;
        app
    }

    #[test]
    fn command_preview_uses_first_word() {
        assert_eq!(command_preview("nvim main.rs"), "nvim");
        assert_eq!(command_preview("python app.py"), "pyth");
    }

    #[test]
    fn command_preview_defaults_to_idle() {
        assert_eq!(command_preview(""), "idle");
    }

    #[test]
    fn append_output_splits_lines() {
        let mut lines = VecDeque::new();
        let mut partial_line = String::new();
        append_output(&mut lines, &mut partial_line, "abc\ndef");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "abc");
        assert_eq!(partial_line, "def");
    }

    #[test]
    fn default_layout_contains_four_panes() {
        let mut ids = Vec::new();
        let layout = default_layout_tree();
        collect_leaf_ids(&layout, &mut ids);

        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn matches_legacy_default_layout_recognizes_three_pane_state_layout() {
        let layout = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: DEFAULT_LEFT_SIDEBAR_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![NAV_PANE_ID],
            }),
            second: Box::new(LayoutNode::Split {
                direction: SplitDirection::Horizontal,
                ratio: 2.0 / 3.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![SIDEBAR_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![FILE_OPEN_TARGET_PANE_ID],
                }),
            }),
        };

        assert!(matches_legacy_default_layout(&layout));
    }

    #[test]
    fn resize_focused_height_in_layout_only_resizes_first_child() {
        let mut layout = LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };

        assert!(resize_focused_height_in_layout(
            &mut layout,
            1,
            PANE_HEIGHT_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio > 0.5);
        } else {
            panic!("Expected split");
        }
    }

    #[test]
    fn resize_focused_height_in_layout_resizes_second_child() {
        let mut layout = LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };

        assert!(resize_focused_height_in_layout(
            &mut layout,
            2,
            PANE_HEIGHT_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio < 0.5);
        } else {
            panic!("Expected split");
        }
    }

    #[test]
    fn contains_point_observes_edges() {
        let area = Rect::new(10, 5, 4, 3);
        assert!(contains_point(area, 10, 5));
        assert!(contains_point(area, 13, 7));
        assert!(!contains_point(area, 14, 7));
        assert!(!contains_point(area, 13, 8));
    }

    #[test]
    fn pane_id_at_position_maps_default_layout() {
        let layout = default_layout_tree();
        let area = Rect::new(0, 0, 120, 40);
        let mut rects = Vec::new();
        compute_layout_rects(&layout, area, &mut rects);

        for (pane_id, rect) in rects {
            let cx = rect.x + rect.width / 2;
            let cy = rect.y + rect.height / 2;
            assert_eq!(pane_id_at_position(&layout, area, cx, cy), Some(pane_id));
        }
    }

    #[test]
    fn content_area_reserves_status_line() {
        let area = Rect::new(0, 0, 100, 20);
        assert_eq!(content_area(area), Rect::new(0, 0, 100, 19));
    }

    #[test]
    fn centered_rect_keeps_requested_size_when_possible() {
        let centered = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
        assert_eq!(centered.width, 20);
        assert_eq!(centered.height, 10);
        assert_eq!(centered.x, 40);
        assert_eq!(centered.y, 15);
    }

    #[test]
    fn ctrl_backslash_matches_expected_modifiers() {
        let modifiers = KeyModifiers::CONTROL;
        assert!(matches_key_combo(KeyCode::Char('\\'), modifiers, "ctrl+\\"));
        assert!(!matches_key_combo(KeyCode::Char('x'), modifiers, "ctrl+\\"));
        assert!(!matches_key_combo(
            KeyCode::Char('\\'),
            KeyModifiers::ALT,
            "ctrl+\\"
        ));
    }

    #[test]
    fn resize_focused_width_in_layout_returns_false_without_vertical_split() {
        let mut layout = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        assert!(!resize_focused_width_in_layout(
            &mut layout,
            1,
            PANE_WIDTH_RESIZE_STEP
        ));
    }

    #[test]
    fn resize_focused_width_in_layout_only_resizes_first_child() {
        let mut layout = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };

        assert!(resize_focused_width_in_layout(
            &mut layout,
            1,
            PANE_WIDTH_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!(ratio > 0.5);
        } else {
            panic!("Expected split");
        }

        let mut layout2 = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![2],
            }),
        };
        assert!(!resize_focused_width_in_layout(
            &mut layout2,
            2,
            PANE_WIDTH_RESIZE_STEP
        ));
        if let LayoutNode::Split { ratio, .. } = layout2 {
            assert_eq!(ratio, 0.5);
        }
    }

    #[test]
    fn sidebar_host_defaults_to_explorer() {
        let app = create_test_app(Path::new("/"));
        assert_eq!(app.sidebar.active_view_id(), "explorer");
        assert_eq!(app.sidebar.nav_selected_view_id(), "explorer");
    }

    #[test]
    fn nav_panel_jk_and_enter_activate_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE));
        assert_eq!(
            app.sidebar.nav_selected_view_id(),
            SEARCH_SIDEBAR_EXTENSION_ID
        );

        assert!(!app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.sidebar.active_view_id(), SEARCH_SIDEBAR_EXTENSION_ID);
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn output_navigation_does_not_change_nav_selection() {
        let mut app = create_test_app(Path::new("/"));

        let before = app.sidebar.nav_selected_view_id().to_string();

        app.state.focused = OUTPUT_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE));
        assert!(!app.handle_normal_key(KeyCode::Char('k'), KeyModifiers::NONE));

        let after = app.sidebar.nav_selected_view_id().to_string();
        assert_eq!(before, after);
    }

    #[test]
    fn nav_panel_click_switches_to_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 2,
            modifiers: KeyModifiers::NONE,
        });

        assert_eq!(app.sidebar.active_view_id(), SEARCH_SIDEBAR_EXTENSION_ID);
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn search_sidebar_typing_populates_results() {
        let root = create_test_dir("search-sidebar-typing");
        fs::write(root.join("main.rs"), "fn app_main() {}\n").expect("fixture should exist");
        let mut app = create_test_app(&root);
        app.state.focused = NAV_PANE_ID;
        app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE);
        app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE);

        assert!(!app.handle_normal_key(KeyCode::Char('a'), KeyModifiers::NONE));
        let search = app
            .sidebar
            .extension::<SearchSidebar>(SEARCH_SIDEBAR_EXTENSION_ID)
            .expect("search sidebar should exist");
        assert_eq!(search.state.query, "a");
        assert!(!search.state.results.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_persisted_state_uses_generic_sidebar_fields() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;
        app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE);
        app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE);

        let persisted = app.build_persisted_state();
        assert_eq!(persisted.sidebar_active_view, SEARCH_SIDEBAR_EXTENSION_ID);
        assert!(persisted.sidebar_extension_state.contains_key("explorer"));
        assert!(persisted
            .sidebar_extension_state
            .contains_key(SEARCH_SIDEBAR_EXTENSION_ID));
    }

    #[test]
    fn focused_command_label_uses_sidebar_host_labels() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;
        assert_eq!(app.focused_command_label(), "nav explorer");

        app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE);
        app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.focused_command_label(), "search");
    }

    #[test]
    fn handle_mouse_event_focuses_pane_on_left_click() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 75,
            row: 10,
            modifiers: KeyModifiers::NONE,
        });

        assert_eq!(app.state.focused, FILE_OPEN_TARGET_PANE_ID);
    }

    #[test]
    fn handle_mouse_event_drags_split_to_resize() {
        let mut app = create_test_app(Path::new("/"));
        let boundary_column = (0..app.last_area.width)
            .find(|column| app.find_split_boundary_index(*column, 15).is_some())
            .expect("default layout should expose a draggable split boundary");

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: boundary_column,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_some());

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Drag(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });

        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_none());
    }

    #[test]
    fn handle_mouse_event_ignores_right_click() {
        let mut app = create_test_app(Path::new("/"));
        app.drag_split_index = Some(5);

        let handled = app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: 10,
            row: 10,
            modifiers: KeyModifiers::NONE,
        });

        assert!(!handled);
        assert_eq!(app.drag_split_index, Some(5));
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_quote("plain"), "'plain'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }

    #[test]
    fn build_nvim_open_command_quotes_paths() {}

    #[test]
    fn key_to_pty_bytes_maps_enter_and_arrows() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Enter, KeyModifiers::NONE),
            Some(vec![b'\n'])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Up, KeyModifiers::NONE),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Left, KeyModifiers::NONE),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn key_to_pty_bytes_maps_ctrl_and_alt_chars() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(vec![3])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('x'), KeyModifiers::ALT),
            Some(vec![0x1b, b'x'])
        );
    }

    #[test]
    fn read_persisted_state_returns_none_for_invalid_json() {
        let root = create_test_dir("persisted-invalid");
        let state_path = root.join("state.json");
        fs::write(&state_path, "{invalid-json").expect("invalid json fixture should be written");
        assert!(read_persisted_state(&state_path).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn persisted_state_roundtrip_helpers_work() {
        let root = create_test_dir("persisted-state");
        let state_path = root.join("state.json");
        let state = PersistedState::default();

        write_persisted_state(&state_path, &state).expect("state should be written");
        let loaded = read_persisted_state(&state_path).expect("state should load");
        assert_eq!(loaded.next_pane_id, state.next_pane_id);
        assert_eq!(loaded.focused, state.focused);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_persisted_state_for_config_skips_files_when_disabled() {
        let root = create_test_dir("persisted-disabled-write");
        let state_path = root.join("state.json");

        write_persisted_state_for_config(&state_path, &PersistedState::default(), false)
            .expect("disabled state writing should succeed");

        assert!(!state_path.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn self_heal_state_resets_focus_and_next_id() {
        let persisted = PersistedState {
            focused: 9,
            next_pane_id: 1,
            ..PersistedState::default()
        };
        let mut state = AppState::new(
            persisted,
            std::env::current_dir().expect("cwd should exist").as_path(),
        );
        let mut next_id = 1;
        self_heal_state_for_default_layout(&mut state, &mut next_id);
        assert_eq!(state.focused, SIDEBAR_PANE_ID);
        assert_eq!(state.next_pane_id, 6);
        assert_eq!(next_id, 6);
    }

    #[test]
    fn parse_key_combo_parses_modifiers_and_char() {
        let (code, mods) = parse_key_combo("ctrl+a");
        assert_eq!(code, KeyCode::Char('a'));
        assert!(mods.contains(KeyModifiers::CONTROL));

        let (code2, mods2) = parse_key_combo("shift+?");
        assert_eq!(code2, KeyCode::Char('?'));
        assert!(mods2.contains(KeyModifiers::SHIFT));
    }

    #[test]
    fn parse_shortcut_sequence_splits_steps() {
        let steps = parse_shortcut_sequence("ctrl+x  y");
        assert_eq!(steps, vec!["ctrl+x", "y"]);
    }

    #[test]
    fn shortcut_sequence_matching_and_prefix() {
        let seq = [
            KeyComboEvent {
                code: KeyCode::Char('x'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char('y'),
                modifiers: KeyModifiers::NONE,
            },
        ];
        assert!(shortcut_sequence_matches_binding(&seq, "ctrl+x y"));

        let prefix = [KeyComboEvent {
            code: KeyCode::Char('x'),
            modifiers: KeyModifiers::CONTROL,
        }];
        assert!(shortcut_sequence_prefix_matches_binding(
            &prefix, "ctrl+x y"
        ));
    }

    #[test]
    fn matches_shortcut_sequence_and_bindings_prefix_helpers() {
        let bindings = crate::config::ShortcutBindings::new(&["ctrl+x y", "a"]);
        let seq = [
            KeyComboEvent {
                code: KeyCode::Char('x'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char('y'),
                modifiers: KeyModifiers::NONE,
            },
        ];
        assert!(matches_shortcut_sequence(&seq, &bindings));

        let prefix = [KeyComboEvent {
            code: KeyCode::Char('x'),
            modifiers: KeyModifiers::CONTROL,
        }];
        assert!(shortcut_bindings_have_prefix(&prefix, &bindings));
    }

    #[test]
    fn is_plain_text_input_behaviour() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }

    #[test]
    fn cursor_position_in_area_basic_cases() {
        let area = Rect::new(10, 5, 4, 3);

        assert!(cursor_position_in_area(area, 0, 0, 1).is_none());

        assert!(cursor_position_in_area(area, 0, 3, 0).is_none());

        let pos = cursor_position_in_area(area, 1, 1, 0).expect("should have position");
        assert_eq!(pos, Position::new(area.x + 1, area.y + 1));
    }

    #[test]
    fn layout_contains_pane_checks_recursive() {
        let tab = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1, 2],
        };
        assert!(layout_contains_pane(&tab, 1));
        assert!(!layout_contains_pane(&tab, 3));

        let split = LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 0.5,
            first: Box::new(tab),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![3],
            }),
        };
        assert!(layout_contains_pane(&split, 3));
        assert!(layout_contains_pane(&split, 2));
    }

    #[test]
    fn wrap_text_to_lines_basic_behaviour() {
        let text = "hello world this is a test";
        let lines = wrap_text_to_lines(text, 10);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "hello ");
        assert_eq!(lines[1], "world ");
        assert_eq!(lines[2], "this is a test");
    }

    #[test]
    fn read_last_n_lines_from_file_basics() {
        let path = Path::new("temp").join("test_read.log");
        let _ = fs::write(&path, "1\n2\n3\n4\n5\n");
        let lines = read_last_n_lines_from_file(&path, 3);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "3");
        assert_eq!(lines[1], "4");
        assert_eq!(lines[2], "5");
        let _ = fs::remove_file(&path);
    }
}

fn get_foreground_command(shell_pid: u32) -> Option<String> {
    let stat_path = format!("/proc/{}/stat", shell_pid);
    let stat_content = std::fs::read_to_string(&stat_path).ok()?;
    let parts: Vec<&str> = stat_content.split_whitespace().collect();
    if parts.len() < 8 {
        return None;
    }

    let pgrp = parts[4];
    let tpgid = parts[7];

    if pgrp == tpgid || tpgid == "-1" {
        return None;
    }

    let cmdline_path = format!("/proc/{}/cmdline", tpgid);
    let cmdline_content = std::fs::read(&cmdline_path).ok()?;

    let mut cmd = String::new();
    for &b in &cmdline_content {
        if b == 0 {
            cmd.push(' ');
        } else {
            cmd.push(b as char);
        }
    }
    let cmd = cmd.trim().to_string();
    if cmd.is_empty() {
        return None;
    }
    Some(cmd)
}

fn wrap_text_to_lines(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    if text.is_empty() {
        return vec![String::new()];
    }

    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_len = 0;

    for word in text.split_inclusive(char::is_whitespace) {
        let w_len = word.chars().count();
        if current_len + w_len > width {
            if current_len > 0 {
                lines.push(current_line);
            }
            if w_len > width {
                let mut chunk = String::new();
                let mut chunk_len = 0;
                for ch in word.chars() {
                    if chunk_len == width {
                        lines.push(chunk);
                        chunk = String::new();
                        chunk_len = 0;
                    }
                    chunk.push(ch);
                    chunk_len += 1;
                }
                current_line = chunk;
                current_len = chunk_len;
            } else {
                current_line = word.to_string();
                current_len = w_len;
            }
        } else {
            current_line.push_str(word);
            current_len += w_len;
        }
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    lines
}

fn read_last_n_lines_from_file(path: &Path, n: usize) -> VecDeque<String> {
    use std::io::{BufRead, BufReader};
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return VecDeque::new(),
    };
    let metadata = match file.metadata() {
        Ok(m) => m,
        Err(_) => return VecDeque::new(),
    };
    let size = metadata.len();

    let mut file = file;
    if size > 1_000_000 {
        let _ = file.seek(SeekFrom::End(-1_000_000));
    }

    let reader = BufReader::new(file);
    let mut lines = VecDeque::new();

    let iter = if size > 1_000_000 {
        Box::new(reader.lines().skip(1)) as Box<dyn Iterator<Item = _>>
    } else {
        Box::new(reader.lines()) as Box<dyn Iterator<Item = _>>
    };

    for line in iter {
        if let Ok(l) = line {
            lines.push_back(l);
            if lines.len() > n {
                lines.pop_front();
            }
        }
    }
    lines
}
