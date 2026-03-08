use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs, io,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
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
pub const EXPLORER_OPEN_TARGET_PANE_ID: PaneId = 3;
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 250;
pub const MIN_PTY_COLS: u16 = 20;
pub const MIN_PTY_ROWS: u16 = 5;
pub const COMMAND_NAME_LEN: usize = 4;
pub const MAX_EXPLORER_ITEMS: usize = 5000;
pub const HELP_POPUP_WIDTH: u16 = 72;
pub const HELP_POPUP_HEIGHT: u16 = 22;
pub const PANE_WIDTH_RESIZE_STEP: f32 = 0.05;
pub const ERROR_POPUP_WIDTH: u16 = 64;
pub const ERROR_POPUP_HEIGHT: u16 = 6;
pub const DEFAULT_NAV_RATIO: f32 = 0.1;
pub const DEFAULT_LEFT_SIDEBAR_RATIO: f32 = 1.0 / 3.0;
pub const DEFAULT_NAV_WITHIN_LEFT_RATIO: f32 = 0.2;
pub const LEGACY_SIDEBAR_RATIO: f32 = 7.0 / 27.0;
pub const LAYOUT_RATIO_TOLERANCE: f32 = 0.001;
pub const EXPLORER_CREATE_PROMPT_PREFIX: &str = "new ";
pub const EXPLORER_CREATE_PROMPT_SEPARATOR: &str = ": ";
pub const EXPLORER_CREATE_PROMPT_SUFFIX: &str = "_ (Enter create, Esc cancel)";
pub const EXPLORER_CREATE_PROMPT_ROW: usize = 1;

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
    explorer_selected: usize,
    explorer_scroll: usize,
    explorer_expanded: BTreeSet<PathBuf>,
    explorer_new_prefix_pending: bool,
    explorer_create_mode: Option<ExplorerCreateMode>,
    explorer_create_name: String,
    nav_selected_view: crate::extensions::search::SidebarView,
    sidebar_view: crate::extensions::search::SidebarView,
    search_state: crate::extensions::search::SearchState,
    pane_error: Option<PaneError>,
    drag_split_index: Option<usize>,
    pending_shortcut: Vec<KeyComboEvent>,
    extension_manager: crate::extensions::ExtensionManager,
}

#[derive(Clone)]
struct ExplorerItem {
    is_dir: bool,
    name: String,
    path: PathBuf,
}

#[derive(Clone)]
struct ExplorerEntry {
    item: ExplorerItem,
    depth: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExplorerCreateMode {
    Directory,
    File,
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
    pane_id: PaneId,
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    terminal: vt100::Parser,
    lines: VecDeque<String>,
    partial_line: String,
    last_command: String,
    input_buffer: String,
}

impl App {
    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let config = crate::config::Config::load_or_default(&config_path);
        let state_path = cwd.join(STATE_FILE_NAME);
        let persisted = load_persisted_state_for_config(&state_path, config.state.load_state_file);
        let mut state = AppState::new(persisted.clone(), cwd);
        let (output_tx, output_rx) = mpsc::channel::<PaneOutput>();
        let shell = resolve_shell();

        let mut next_id = state.next_pane_id.max(5);
        let mut layout = persisted.layout.unwrap_or_else(default_layout_tree);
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
            let startup = if self_managed_pane(pane_id) {
                default_cmd.as_str()
            } else {
                persisted
                    .pane_commands
                    .get(&pane_id)
                    .map(|s| s.as_str())
                    .unwrap_or_else(|| default_cmd.as_str())
            };
            let session = create_pane_session(pane_id, &shell, startup, cwd, output_tx.clone())?;
            panes.insert(pane_id, session);
        }

        if !panes.contains_key(&state.focused) {
            state.focused = SIDEBAR_PANE_ID;
        }
        state.next_pane_id = next_id;
        crate::layout::activate_tab(&mut layout, state.focused);

        Ok(Self {
            extension_manager: crate::extensions::ExtensionManager::new(),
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
            explorer_selected: 0,
            explorer_scroll: 0,
            explorer_expanded: persisted
                .explorer_expanded
                .into_iter()
                .map(PathBuf::from)
                .collect(),
            explorer_new_prefix_pending: false,
            explorer_create_mode: None,
            explorer_create_name: String::new(),
            nav_selected_view: persisted.sidebar_view,
            sidebar_view: persisted.sidebar_view,
            search_state: crate::extensions::search::SearchState::default(),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
        })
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
                // Broadcast to extensions
                let _ =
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
        if let Some(should_quit) = self.handle_global_shortcut_key(code, modifiers) {
            return should_quit;
        }

        if self.is_nav_panel_mode(self.state.focused) {
            self.handle_nav_key(code, modifiers);
            return false;
        }

        if self.is_search_sidebar_mode(self.state.focused) {
            self.handle_search_key(code, modifiers);
            return false;
        }

        if self.is_tree_explorer_mode(self.state.focused) {
            self.handle_tree_explorer_key(code, modifiers);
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
        let Some(session) = self.panes.get_mut(&self.state.focused) else {
            return false;
        };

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
            self.status_message = io::Error::from(io::ErrorKind::BrokenPipe).to_string();
            return false;
        }
        if session.writer.flush().is_err() {
            self.status_message = io::Error::from(io::ErrorKind::BrokenPipe).to_string();
            return false;
        }
        true
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> bool {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.focus_pane_at_position(mouse.column, mouse.row);
                self.drag_split_index = self.find_split_boundary_index(mouse.column, mouse.row);
                if self.drag_split_index.is_none() {
                    if self.is_nav_panel_mode(self.state.focused) {
                        self.open_nav_item_at_position(mouse.column, mouse.row);
                    } else if self.is_search_sidebar_mode(self.state.focused) {
                        self.open_search_result_at_position(mouse.column, mouse.row);
                    } else if self.is_tree_explorer_mode(self.state.focused) {
                        self.open_explorer_item_at_position(mouse.column, mouse.row);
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

    fn is_tree_explorer_mode(&self, pane_id: PaneId) -> bool {
        if self.sidebar_view != crate::extensions::search::SidebarView::Explorer {
            return false;
        }
        if pane_id != SIDEBAR_PANE_ID {
            return false;
        }
        let Some(session) = self.panes.get(&pane_id) else {
            return false;
        };
        session.last_command.trim().starts_with("tree")
    }

    fn is_search_sidebar_mode(&self, pane_id: PaneId) -> bool {
        pane_id == SIDEBAR_PANE_ID
            && self.sidebar_view == crate::extensions::search::SidebarView::Search
    }

    fn handle_nav_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.nav_up) {
            self.move_nav_selection(-1);
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.nav_down) {
            self.move_nav_selection(1);
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.nav_open) {
            self.open_selected_nav_item();
            return false;
        }
        false
    }

    fn handle_tree_explorer_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if self.explorer_create_mode.is_some() {
            match code {
                KeyCode::Esc => {
                    self.cancel_explorer_create();
                    return false;
                }
                KeyCode::Enter => {
                    self.submit_explorer_create();
                    return false;
                }
                KeyCode::Backspace => {
                    self.explorer_create_name.pop();
                    return false;
                }
                KeyCode::Char(value) if is_plain_text_input(modifiers) => {
                    if is_valid_new_entry_char(value) {
                        self.explorer_create_name.push(value);
                    }
                    return false;
                }
                _ => return true,
            }
        }

        if self.explorer_new_prefix_pending {
            if matches_key_combo(code, modifiers, "esc") {
                self.cancel_explorer_create();
                return false;
            }
            if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_create_dir) {
                self.start_explorer_create(ExplorerCreateMode::Directory);
                return false;
            }
            if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_create_file) {
                self.start_explorer_create(ExplorerCreateMode::File);
                return false;
            }
            self.cancel_explorer_create();
            return false;
        }

        if matches_shortcut_bindings(
            code,
            modifiers,
            &self.config.shortcuts.tree_create_dir_prefix,
        ) {
            self.explorer_new_prefix_pending = true;
            self.status_message = String::new();
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_down) {
            self.move_explorer_selection(1);
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_up) {
            self.move_explorer_selection(-1);
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_parent) {
            self.open_explorer_parent_directory();
            return false;
        }
        if matches_shortcut_bindings(code, modifiers, &self.config.shortcuts.tree_open) {
            self.open_selected_explorer_item();
            return false;
        }
        false
    }

    fn handle_search_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        match code {
            KeyCode::Esc => {
                if self.search_state.query.trim().is_empty() {
                    self.activate_sidebar_view(crate::extensions::search::SidebarView::Explorer);
                } else {
                    self.search_state.query.clear();
                    self.search_state.clear_results();
                    self.status_message = String::new();
                }
            }
            KeyCode::Enter => self.open_selected_search_result(),
            KeyCode::Up => self.move_search_selection(-1),
            KeyCode::Down => self.move_search_selection(1),
            KeyCode::Char('k') if modifiers.is_empty() => self.move_search_selection(-1),
            KeyCode::Char('j') if modifiers.is_empty() => self.move_search_selection(1),
            KeyCode::Backspace => {
                self.search_state.query.pop();
                self.refresh_search_results();
            }
            KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                self.search_state.query.push(value);
                self.refresh_search_results();
            }
            _ => {}
        }
        false
    }

    fn move_nav_selection(&mut self, delta: isize) {
        let views = sidebar_views();
        let current_index = views
            .iter()
            .position(|view| *view == self.nav_selected_view)
            .unwrap_or(0) as isize;
        let next_index = (current_index + delta).clamp(0, views.len().saturating_sub(1) as isize);
        self.nav_selected_view = views[next_index as usize];
    }

    fn open_selected_nav_item(&mut self) {
        self.activate_sidebar_view(self.nav_selected_view);
        self.state.focused = SIDEBAR_PANE_ID;
        crate::layout::activate_tab(&mut self.layout, self.state.focused);
    }

    fn activate_sidebar_view(&mut self, view: crate::extensions::search::SidebarView) {
        self.nav_selected_view = view;
        self.sidebar_view = view;
        self.restore_sidebar_mode();
        self.status_message = String::new();
        self.clear_pane_error();
    }

    fn refresh_search_results(&mut self) {
        crate::extensions::search::refresh_search(&self.cwd, &mut self.search_state);
        if self.search_state.query.trim().is_empty() {
            self.status_message = String::new();
            return;
        }

        self.status_message = format!(
            "search: {} result(s) for '{}'",
            self.search_state.results.len(),
            self.search_state.query.trim()
        );
    }

    fn move_search_selection(&mut self, delta: isize) {
        if self.search_state.results.is_empty() {
            self.search_state.selected = 0;
            return;
        }
        let max_index = self.search_state.results.len().saturating_sub(1) as isize;
        self.search_state.selected =
            (self.search_state.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_selected_search_result(&mut self) {
        if self.search_state.results.is_empty() {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }

        let selected = self
            .search_state
            .selected
            .min(self.search_state.results.len().saturating_sub(1));
        let result = &self.search_state.results[selected];
        let open_command = build_nvim_open_command_at_line(&result.path, result.line_number);
        if let Some(session) = self.panes.get_mut(&EXPLORER_OPEN_TARGET_PANE_ID) {
            if let Err(error) = write_line_to_pane(session, &open_command) {
                self.status_message = error.to_string();
                return;
            }
            self.state.focused = EXPLORER_OPEN_TARGET_PANE_ID;
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
            self.status_message = format!("opened {}:{}", result.relative_path, result.line_number);
            return;
        }

        self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
    }

    fn start_explorer_create(&mut self, mode: ExplorerCreateMode) {
        self.explorer_new_prefix_pending = false;
        self.explorer_create_mode = Some(mode);
        self.explorer_create_name.clear();
        match self.explorer_create_target_directory() {
            Ok(_) => self.status_message = String::new(),
            Err(error) => {
                self.set_pane_error(SIDEBAR_PANE_ID, error.to_string());
            }
        }
    }

    fn cancel_explorer_create(&mut self) {
        self.explorer_new_prefix_pending = false;
        self.explorer_create_mode = None;
        self.explorer_create_name.clear();
        self.status_message = String::new();
        self.clear_pane_error();
    }

    fn explorer_create_target_directory(&self) -> io::Result<PathBuf> {
        let entries = build_explorer_entries(
            &self.state.explorer_root,
            MAX_EXPLORER_ITEMS,
            &self.explorer_expanded,
        );
        if entries.is_empty() {
            return Ok(self.state.explorer_root.clone());
        }
        let selected = self.explorer_selected.min(entries.len().saturating_sub(1));
        let item = &entries[selected].item;
        if item.is_dir {
            return Ok(item.path.clone());
        }
        let Some(parent) = item.path.parent() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        Ok(parent.to_path_buf())
    }

    fn submit_explorer_create(&mut self) {
        let Some(mode) = self.explorer_create_mode else {
            return;
        };
        let target_directory = match self.explorer_create_target_directory() {
            Ok(path) => path,
            Err(error) => {
                self.set_pane_error(SIDEBAR_PANE_ID, error.to_string());
                return;
            }
        };
        match create_explorer_entry(&target_directory, mode, &self.explorer_create_name) {
            Ok(path) => {
                self.reveal_explorer_path(&path);
                self.explorer_create_mode = None;
                self.explorer_create_name.clear();
                self.explorer_new_prefix_pending = false;
                self.clear_pane_error();
                self.status_message = String::new();
            }
            Err(error) => {
                self.set_pane_error(SIDEBAR_PANE_ID, error.to_string());
            }
        }
    }

    fn reveal_explorer_path(&mut self, path: &Path) {
        if !path.starts_with(&self.state.explorer_root) {
            return;
        }

        let mut current = path.parent();
        while let Some(parent) = current {
            if parent == self.state.explorer_root {
                break;
            }
            if !parent.starts_with(&self.state.explorer_root) {
                break;
            }
            self.explorer_expanded.insert(parent.to_path_buf());
            current = parent.parent();
        }

        let entries = build_explorer_entries(
            &self.state.explorer_root,
            MAX_EXPLORER_ITEMS,
            &self.explorer_expanded,
        );
        if let Some(index) = entries.iter().position(|entry| entry.item.path == path) {
            self.explorer_selected = index;
        }
    }

    fn set_pane_error(&mut self, pane_id: PaneId, message: String) {
        self.status_message = message.clone();
        self.pane_error = Some(PaneError { pane_id, message });
    }

    fn clear_pane_error(&mut self) {
        self.pane_error = None;
    }

    fn move_explorer_selection(&mut self, delta: isize) {
        let entries = build_explorer_entries(
            &self.state.explorer_root,
            MAX_EXPLORER_ITEMS,
            &self.explorer_expanded,
        );
        if entries.is_empty() {
            self.explorer_selected = 0;
            return;
        }
        let max_index = entries.len().saturating_sub(1) as isize;
        self.explorer_selected =
            (self.explorer_selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_explorer_parent_directory(&mut self) {
        let Some(parent) = explorer_parent_directory(&self.state.explorer_root) else {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        };
        self.state.explorer_root = parent;
        self.retain_explorer_expanded_in_root();
        self.explorer_selected = 0;
        self.status_message = String::new();
    }

    fn open_selected_explorer_item(&mut self) {
        let entries = build_explorer_entries(
            &self.state.explorer_root,
            MAX_EXPLORER_ITEMS,
            &self.explorer_expanded,
        );
        if entries.is_empty() {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }
        let selected = self.explorer_selected.min(entries.len().saturating_sub(1));
        let item = &entries[selected].item;
        if item.is_dir {
            if self.explorer_expanded.contains(&item.path) {
                self.explorer_expanded.remove(&item.path);
            } else {
                self.explorer_expanded.insert(item.path.clone());
            }
            self.status_message = String::new();
            return;
        }
        let open_command = build_nvim_open_command(&item.path);
        if let Some(session) = self.panes.get_mut(&EXPLORER_OPEN_TARGET_PANE_ID) {
            if let Err(error) = write_line_to_pane(session, &open_command) {
                self.status_message = error.to_string();
                return;
            }
            self.state.focused = EXPLORER_OPEN_TARGET_PANE_ID;
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
            self.status_message = String::new();
            return;
        }
        self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
    }

    fn retain_explorer_expanded_in_root(&mut self) {
        self.explorer_expanded
            .retain(|path| path.starts_with(&self.state.explorer_root));
    }

    fn open_explorer_item_at_position(&mut self, column: u16, row: u16) {
        let Some(selection) = explorer_selection_at_position(
            &self.layout,
            self.last_area,
            &self.state.explorer_root,
            MAX_EXPLORER_ITEMS,
            &self.explorer_expanded,
            self.explorer_scroll,
            column,
            row,
        ) else {
            return;
        };
        self.explorer_selected = selection;
        self.open_selected_explorer_item();
    }

    fn open_search_result_at_position(&mut self, column: u16, row: u16) {
        let Some(selection) = search_selection_at_position(
            &self.layout,
            self.last_area,
            self.search_state.scroll,
            self.search_state.results.len(),
            column,
            row,
        ) else {
            return;
        };
        self.search_state.selected = selection;
        self.open_selected_search_result();
    }

    fn open_nav_item_at_position(&mut self, column: u16, row: u16) {
        let Some(view) = nav_selection_at_position(&self.layout, self.last_area, column, row)
        else {
            return;
        };
        self.nav_selected_view = view;
        self.open_selected_nav_item();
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

    fn restore_sidebar_mode(&mut self) {
        let Some(session) = self.panes.get_mut(&SIDEBAR_PANE_ID) else {
            return;
        };

        if self.sidebar_view == crate::extensions::search::SidebarView::Explorer {
            session.last_command = default_command_for_pane(SIDEBAR_PANE_ID, &self.config);
        }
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
        self.state.next_pane_id = 5;
        self.state.explorer_root = self.cwd.clone();
        self.explorer_selected = 0;
        self.explorer_scroll = 0;
        self.explorer_expanded.clear();
        self.explorer_new_prefix_pending = false;
        self.explorer_create_mode = None;
        self.explorer_create_name.clear();
        self.nav_selected_view = crate::extensions::search::SidebarView::Explorer;
        self.sidebar_view = crate::extensions::search::SidebarView::Explorer;
        self.search_state = crate::extensions::search::SearchState::default();
        self.pane_error = None;
        self.pending_shortcut.clear();

        let mut panes = BTreeMap::new();
        for pane_id in [NAV_PANE_ID, SIDEBAR_PANE_ID, 3, 4] {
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

                let _ =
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

    fn render(&mut self, frame: &mut Frame<'_>) {
        self.last_area = frame.area();
        let content = content_area(frame.area());
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);

        for &(pane_id, rect) in &rects {
            if self.is_tree_explorer_mode(pane_id) {
                let inner_height =
                    Block::default().borders(Borders::ALL).inner(rect).height as usize;
                let mut target_line = self.explorer_selected + 1;
                if build_explorer_create_prompt(
                    self.explorer_new_prefix_pending,
                    self.explorer_create_mode,
                    &self.explorer_create_name,
                )
                .is_some()
                {
                    target_line += 1;
                }
                let scrolloff = 2;
                if target_line < self.explorer_scroll + scrolloff {
                    self.explorer_scroll = target_line.saturating_sub(scrolloff);
                } else if inner_height > 0
                    && target_line >= self.explorer_scroll + inner_height.saturating_sub(scrolloff)
                {
                    self.explorer_scroll =
                        target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
                }
            } else if self.is_search_sidebar_mode(pane_id) {
                let inner_height =
                    Block::default().borders(Borders::ALL).inner(rect).height as usize;
                if self.search_state.results.is_empty() {
                    self.search_state.scroll = 0;
                } else {
                    let target_line =
                        self.search_state.selected + crate::extensions::search::SEARCH_HEADER_LINES;
                    let scrolloff = 1;
                    if target_line < self.search_state.scroll + scrolloff {
                        self.search_state.scroll = target_line.saturating_sub(scrolloff);
                    } else if inner_height > 0
                        && target_line
                            >= self.search_state.scroll + inner_height.saturating_sub(scrolloff)
                    {
                        self.search_state.scroll =
                            target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
                    }
                }
            }
        }

        for (pane_id, rect) in rects {
            if let Some(session) = self.panes.get(&pane_id) {
                self.render_pane(frame, rect, pane_id, session);
            }
        }

        self.render_status(frame);
        self.render_shortcuts_help(frame);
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

        let mut pane_title = String::new();
        if let Some(tab_group) = crate::layout::get_tab_group(&self.layout, pane_id) {
            for &t_id in tab_group {
                let is_active = t_id == pane_id;
                let active_marker = if is_active { "*" } else { "" };
                let cmd_preview = if self.is_nav_panel_mode(t_id) {
                    "nav".to_string()
                } else if self.is_search_sidebar_mode(t_id) {
                    "srch".to_string()
                } else if let Some(s) = self.panes.get(&t_id) {
                    command_preview(&s.last_command)
                } else {
                    "idle".to_string()
                };
                pane_title.push_str(&format!("[ P{}{}{} ] ", t_id, active_marker, cmd_preview));
            }
        }
        let pane_command = if self.is_nav_panel_mode(pane_id) {
            format!("nav {}", sidebar_view_label(self.nav_selected_view))
        } else if self.is_search_sidebar_mode(pane_id) {
            if self.search_state.query.trim().is_empty() {
                "search".to_string()
            } else {
                format!("search {}", self.search_state.query.trim())
            }
        } else {
            session.last_command.clone()
        };
        let pane_title = format!("{} | cmd:{}", pane_title.trim_end(), pane_command);

        let block = Block::default()
            .title(pane_title)
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let lines = if self.is_nav_panel_mode(pane_id) {
            build_nav_lines(self.nav_selected_view, self.sidebar_view)
        } else if self.is_search_sidebar_mode(pane_id) {
            crate::extensions::search::build_search_lines(&self.search_state)
        } else if self.is_tree_explorer_mode(pane_id) {
            let mut explorer_lines = build_explorer_lines(
                &self.state.explorer_root,
                MAX_EXPLORER_ITEMS,
                self.explorer_selected,
                &self.explorer_expanded,
            );
            if let Some(prompt) = build_explorer_create_prompt(
                self.explorer_new_prefix_pending,
                self.explorer_create_mode,
                &self.explorer_create_name,
            ) {
                explorer_lines.insert(1, prompt);
            }
            explorer_lines
        } else {
            session
                .terminal
                .screen()
                .contents()
                .lines()
                .map(|line| line.to_string())
                .collect::<Vec<String>>()
        };
        let mut body = Paragraph::new(lines.join("\n"));
        if self.is_nav_panel_mode(pane_id) {
            body = body.wrap(Wrap { trim: false });
        } else if self.is_search_sidebar_mode(pane_id) {
            body = body.scroll((self.search_state.scroll as u16, 0));
        } else if self.is_tree_explorer_mode(pane_id) {
            body = body.scroll((self.explorer_scroll as u16, 0));
        } else {
            body = body.wrap(Wrap { trim: false });
        }
        frame.render_widget(body, inner);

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
        if self.is_search_sidebar_mode(pane_id) {
            return self.search_cursor_position(inner);
        }
        if self.is_tree_explorer_mode(pane_id) {
            return self.explorer_cursor_position(inner);
        }
        self.terminal_cursor_position(inner, session)
    }

    fn search_cursor_position(&self, inner: Rect) -> Option<Position> {
        let column = crate::extensions::search::SEARCH_PROMPT_PREFIX
            .chars()
            .count()
            + self.search_state.query.chars().count();
        cursor_position_in_area(inner, column, 0, self.search_state.scroll)
    }

    fn explorer_cursor_position(&self, inner: Rect) -> Option<Position> {
        let mode = self.explorer_create_mode?;
        let column = EXPLORER_CREATE_PROMPT_PREFIX.chars().count()
            + explorer_create_mode_label(mode).chars().count()
            + EXPLORER_CREATE_PROMPT_SEPARATOR.chars().count()
            + self.explorer_create_name.chars().count();
        cursor_position_in_area(
            inner,
            column,
            EXPLORER_CREATE_PROMPT_ROW,
            self.explorer_scroll,
        )
    }

    fn terminal_cursor_position(&self, inner: Rect, session: &PaneSession) -> Option<Position> {
        let screen = session.terminal.screen();
        if screen.hide_cursor() {
            return None;
        }
        let (row, column) = screen.cursor_position();
        cursor_position_in_area(inner, column as usize, row as usize, 0)
    }

    fn render_status(&self, frame: &mut Frame<'_>) {
        let area = frame.area();
        let status = Rect::new(
            area.x,
            area.y + area.height.saturating_sub(STATUS_HEIGHT),
            area.width,
            STATUS_HEIGHT,
        );
        let focused_command = self
            .panes
            .get(&self.state.focused)
            .map(|session| session.last_command.as_str())
            .unwrap_or("");
        let shortcuts = &self.config.shortcuts;
        let controls = format!(
            "{} split-v | {} split-h | {} wider | {} narrower | {} focus-next | {} focus-prev | {} close | {} reset | {} help | {} quit",
            &shortcuts.split_vertical,
            &shortcuts.split_horizontal,
            &shortcuts.resize_increase,
            &shortcuts.resize_decrease,
            &shortcuts.focus_next,
            &shortcuts.focus_previous,
            &shortcuts.close_pane,
            &shortcuts.reset_layout,
            &shortcuts.help,
            &shortcuts.quit
        );
        let text = format!(
            "{} | sidebar:{} | focused:P{} {} | {}",
            controls,
            sidebar_view_label(self.sidebar_view),
            self.state.focused,
            focused_command,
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
        let lines = vec![
            format!("{} : split vertically", &shortcuts.split_vertical),
            format!("{} : split horizontally", &shortcuts.split_horizontal),
            format!("{} : focus next pane", &shortcuts.focus_next),
            format!("{} : focus previous pane", &shortcuts.focus_previous),
            format!("{} : close focused pane", &shortcuts.close_pane),
            format!("{} : reset layout", &shortcuts.reset_layout),
            format!(
                "{} : increase focused pane width",
                &shortcuts.resize_increase
            ),
            format!(
                "{} : decrease focused pane width",
                &shortcuts.resize_decrease
            ),
            format!("{} : toggle this help", &shortcuts.help),
            format!("{} : quit app", &shortcuts.quit),
            format!(
                "Nav pane: {} up | {} down | {} opens selected sidebar",
                &shortcuts.nav_up, &shortcuts.nav_down, &shortcuts.nav_open
            ),
            format!(
                "Tree pane: {} up | {} down",
                &shortcuts.tree_up, &shortcuts.tree_down
            ),
            format!(
                "Tree pane: {} parent/cancel | {} open/toggle",
                &shortcuts.tree_parent, &shortcuts.tree_open
            ),
            format!(
                "Tree pane: {} then {} new directory, {} then {} new file",
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_dir,
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_file
            ),
            "Tree pane: Backspace deletes char during creation".to_string(),
            "Search: type to search, j/k or arrows move, Enter opens in P3".to_string(),
            "Mouse: drag split to resize, click to focus".to_string(),
            "Mouse: native terminal selection/context menu".to_string(),
            "Reference: docs/neovim-shortcuts-reference.md".to_string(),
        ];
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
        let explorer_expanded = self
            .explorer_expanded
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        self.state.to_persisted(
            self.layout.clone(),
            pane_commands,
            explorer_expanded,
            self.sidebar_view,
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
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_increase) {
            self.resize_focused_pane_width(PANE_WIDTH_RESIZE_STEP);
            return Some(false);
        }
        if matches_shortcut_sequence(sequence, &self.config.shortcuts.resize_decrease) {
            self.resize_focused_pane_width(-PANE_WIDTH_RESIZE_STEP);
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
            &self.config.shortcuts.resize_increase,
            &self.config.shortcuts.resize_decrease,
            &self.config.shortcuts.quit,
        ];

        bindings
            .into_iter()
            .any(|binding| shortcut_bindings_have_prefix(sequence, binding))
    }
}

fn self_heal_state_for_default_layout(state: &mut AppState, next_id: &mut PaneId) {
    state.focused = SIDEBAR_PANE_ID;
    state.next_pane_id = state.next_pane_id.max(5);
    *next_id = (*next_id).max(5);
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
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![EXPLORER_OPEN_TARGET_PANE_ID],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![4],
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
                            } if panes == &vec![EXPLORER_OPEN_TARGET_PANE_ID]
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
                        } if panes == &vec![EXPLORER_OPEN_TARGET_PANE_ID]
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
        EXPLORER_OPEN_TARGET_PANE_ID => config.commands.pane2_right_top.clone(),
        4 => config.commands.pane3_right_bottom.clone(),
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

fn build_nav_lines(
    selected: crate::extensions::search::SidebarView,
    active: crate::extensions::search::SidebarView,
) -> Vec<String> {
    sidebar_views()
        .iter()
        .map(|view| {
            let selected_marker = if *view == selected { ">" } else { " " };
            let active_marker = if *view == active { "*" } else { " " };
            format!(
                "{selected_marker}{active_marker} {}",
                sidebar_view_label(*view)
            )
        })
        .collect()
}

fn nav_selection_at_position(
    layout: &LayoutNode,
    area: Rect,
    column: u16,
    row: u16,
) -> Option<crate::extensions::search::SidebarView> {
    let content = content_area(area);
    let mut rects = Vec::new();
    compute_layout_rects(layout, content, &mut rects);
    let pane_rect = rects
        .into_iter()
        .find(|(pane_id, _)| *pane_id == NAV_PANE_ID)
        .map(|(_, rect)| rect)?;
    let inner = Block::default().borders(Borders::ALL).inner(pane_rect);
    if !contains_point(inner, column, row) {
        return None;
    }

    sidebar_views()
        .get(row.saturating_sub(inner.y) as usize)
        .copied()
}

fn sidebar_views() -> [crate::extensions::search::SidebarView; 2] {
    [
        crate::extensions::search::SidebarView::Explorer,
        crate::extensions::search::SidebarView::Search,
    ]
}

fn sidebar_view_label(view: crate::extensions::search::SidebarView) -> &'static str {
    match view {
        crate::extensions::search::SidebarView::Explorer => "explorer",
        crate::extensions::search::SidebarView::Search => "search",
    }
}

fn command_preview(command: &str) -> String {
    let first = command
        .split_whitespace()
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("idle");
    first.chars().take(COMMAND_NAME_LEN).collect::<String>()
}

fn parse_key_combo(combo: &str) -> (KeyCode, KeyModifiers) {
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

fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, combo: &str) -> bool {
    let mut actual_mods = modifiers;
    if let KeyCode::Char(c) = code {
        // Terminals often consume the Shift key when producing uppercase letters or shift-punctuation.
        // We reinstate it here so it matches the expected combo if the user typed "alt+shift+?".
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

fn matches_shortcut_bindings(
    code: KeyCode,
    modifiers: KeyModifiers,
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| matches_key_combo(code, modifiers, binding))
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
            if !first_contains && !second_contains {
                return false;
            }

            if resize_focused_width_in_layout(first, pane_id, step)
                || resize_focused_width_in_layout(second, pane_id, step)
            {
                return true;
            }

            if *direction != SplitDirection::Vertical {
                return false;
            }

            let next_ratio = if first_contains {
                *ratio + step
            } else {
                *ratio - step
            };
            *ratio = clamp_ratio(next_ratio);
            true
        }
    }
}

fn build_explorer_items(root: &Path, max_items: usize) -> Vec<ExplorerItem> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut items = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            Some(ExplorerItem {
                is_dir: file_type.is_dir(),
                name,
                path,
            })
        })
        .collect::<Vec<ExplorerItem>>();
    items.sort_by(|left, right| {
        right
            .is_dir
            .cmp(&left.is_dir)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    items
        .into_iter()
        .take(max_items)
        .collect::<Vec<ExplorerItem>>()
}

fn build_explorer_entries(
    root: &Path,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
) -> Vec<ExplorerEntry> {
    let mut entries = Vec::new();
    append_explorer_entries(root, 0, max_items.saturating_add(1), expanded, &mut entries);
    entries
}

fn append_explorer_entries(
    root: &Path,
    depth: usize,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    entries: &mut Vec<ExplorerEntry>,
) {
    if entries.len() >= max_items {
        return;
    }
    let items = build_explorer_items(root, max_items.saturating_sub(entries.len()));
    for item in items {
        if entries.len() >= max_items {
            return;
        }
        let next_root = item.path.clone();
        let is_dir = item.is_dir;
        entries.push(ExplorerEntry { item, depth });
        if is_dir && expanded.contains(&next_root) {
            append_explorer_entries(
                &next_root,
                depth.saturating_add(1),
                max_items,
                expanded,
                entries,
            );
        }
    }
}

fn build_explorer_lines(
    root: &Path,
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
) -> Vec<String> {
    let mut lines = vec![format!("root: {}", root.display())];
    let entries = build_explorer_entries(root, max_items, expanded);
    if entries.is_empty() {
        lines.push("empty directory".to_string());
        return lines;
    }
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        let item = &entry.item;
        let marker = if index == selected { ">" } else { " " };
        let indent = "  ".repeat(entry.depth);
        if item.is_dir {
            let expand_marker = if expanded.contains(&item.path) {
                "[-]"
            } else {
                "[+]"
            };
            lines.push(format!(
                "{marker} {indent}[D]{expand_marker} {}/",
                item.name
            ));
        } else {
            lines.push(format!("{marker} {indent}[F] {}", item.name));
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
}

fn explorer_selection_at_position(
    layout: &LayoutNode,
    area: Rect,
    root: &Path,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    scroll: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    let content = content_area(area);
    let mut rects = Vec::new();
    compute_layout_rects(layout, content, &mut rects);
    let pane_rect = rects
        .into_iter()
        .find(|(pane_id, _)| *pane_id == SIDEBAR_PANE_ID)
        .map(|(_, rect)| rect)?;
    let inner = Block::default().borders(Borders::ALL).inner(pane_rect);
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    if line_index == 0 {
        return None;
    }

    let entries = build_explorer_entries(root, max_items, expanded);
    if entries.is_empty() {
        return None;
    }

    let selected = line_index.saturating_sub(1);
    if selected >= entries.len().min(max_items) {
        return None;
    }
    Some(selected)
}

fn search_selection_at_position(
    layout: &LayoutNode,
    area: Rect,
    scroll: usize,
    result_count: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    let content = content_area(area);
    let mut rects = Vec::new();
    compute_layout_rects(layout, content, &mut rects);
    let pane_rect = rects
        .into_iter()
        .find(|(pane_id, _)| *pane_id == SIDEBAR_PANE_ID)
        .map(|(_, rect)| rect)?;
    let inner = Block::default().borders(Borders::ALL).inner(pane_rect);
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    crate::extensions::search::search_selection_from_line(line_index, result_count)
}

fn explorer_parent_directory(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

fn is_valid_new_entry_char(character: char) -> bool {
    !character.is_control() && character != '/'
}

fn explorer_create_mode_label(mode: ExplorerCreateMode) -> &'static str {
    match mode {
        ExplorerCreateMode::Directory => "directory",
        ExplorerCreateMode::File => "file",
    }
}

fn build_explorer_create_prompt(
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
) -> Option<String> {
    if let Some(mode) = create_mode {
        return Some(format!(
            "{EXPLORER_CREATE_PROMPT_PREFIX}{}{EXPLORER_CREATE_PROMPT_SEPARATOR}{}{EXPLORER_CREATE_PROMPT_SUFFIX}",
            explorer_create_mode_label(mode),
            create_name
        ));
    }
    if prefix_pending {
        return Some("new> d:directory | f:file | Esc:cancel".to_string());
    }
    None
}

fn create_explorer_entry(root: &Path, mode: ExplorerCreateMode, name: &str) -> io::Result<PathBuf> {
    let path = root.join(name.trim());
    match mode {
        ExplorerCreateMode::Directory => fs::create_dir(&path)?,
        ExplorerCreateMode::File => {
            let _ = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
        }
    }
    Ok(path)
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

fn build_nvim_open_command(path: &Path) -> String {
    let quoted_path = shell_quote(path.to_string_lossy().as_ref());
    format!("nvim -p {quoted_path}")
}

fn build_nvim_open_command_at_line(path: &Path, line_number: usize) -> String {
    let quoted_path = shell_quote(path.to_string_lossy().as_ref());
    format!("nvim +{line_number} -p {quoted_path}")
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
        pane_id,
        master,
        writer,
        child,
        terminal: vt100::Parser::new(DEFAULT_ROWS, DEFAULT_COLS, 0),
        lines: VecDeque::new(),
        partial_line: String::new(),
        last_command: startup_command.to_string(),
        input_buffer: String::new(),
    })
}

fn resize_session_to_rect(session: &mut PaneSession, pane_rect: Rect) -> Result<()> {
    let cols = pane_rect.width.saturating_sub(2).max(MIN_PTY_COLS);
    let rows = pane_rect.height.saturating_sub(2).max(MIN_PTY_ROWS);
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
        os::unix::fs::PermissionsExt,
        time::{SystemTime, UNIX_EPOCH},
    };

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
        let mut app = App {
            config: crate::config::Config::default(),
            state: AppState::new(persisted, root),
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
            explorer_selected: 0,
            explorer_scroll: 0,
            explorer_expanded: BTreeSet::new(),
            explorer_new_prefix_pending: false,
            explorer_create_mode: None,
            explorer_create_name: String::new(),
            nav_selected_view: crate::extensions::search::SidebarView::Explorer,
            sidebar_view: crate::extensions::search::SidebarView::Explorer,
            search_state: crate::extensions::search::SearchState::default(),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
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
        assert_eq!(ids, vec![1, 2, 3, 4]);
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
                    panes: vec![EXPLORER_OPEN_TARGET_PANE_ID],
                }),
            }),
        };

        assert!(matches_legacy_default_layout(&layout));
    }

    #[test]
    fn default_command_for_pane_maps_startup_commands() {
        let config = crate::config::Config::default();
        assert_eq!(default_command_for_pane(1, &config), "");
        assert_eq!(
            default_command_for_pane(2, &config),
            config.commands.pane1_left
        );
        assert_eq!(
            default_command_for_pane(3, &config),
            config.commands.pane2_right_top
        );
        assert_eq!(
            default_command_for_pane(4, &config),
            config.commands.pane3_right_bottom
        );
        assert_eq!(default_command_for_pane(99, &config), "");
    }

    #[test]
    fn explorer_open_target_pane_is_p2() {
        assert_eq!(EXPLORER_OPEN_TARGET_PANE_ID, 3);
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
        assert_eq!(pane_id_at_position(&layout, area, 5, 5), Some(1));
        assert_eq!(pane_id_at_position(&layout, area, 24, 5), Some(2));
        assert_eq!(pane_id_at_position(&layout, area, 70, 5), Some(3));
        assert_eq!(pane_id_at_position(&layout, area, 70, 35), Some(4));
    }

    #[test]
    fn pane_id_at_position_ignores_status_bar_area() {
        let layout = default_layout_tree();
        let area = Rect::new(0, 0, 120, 40);
        assert_eq!(pane_id_at_position(&layout, area, 10, 39), None);
    }

    #[test]
    fn pane_id_at_position_supports_right_click_targeting() {
        let layout = default_layout_tree();
        let area = Rect::new(0, 0, 120, 40);
        let right_pane = pane_id_at_position(&layout, area, 90, 8);
        assert_eq!(right_pane, Some(3));
    }

    #[test]
    fn content_area_reserves_status_line() {
        let area = Rect::new(0, 0, 100, 20);
        let content = content_area(area);
        assert_eq!(content, Rect::new(0, 0, 100, 19));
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
            KeyModifiers::empty(),
            "ctrl+\\"
        ));
    }

    #[test]
    fn ctrl_k_chord_prefix_matches_expected_keys() {
        let shortcut = &crate::config::Config::default().shortcuts.help;
        let prefix = [KeyComboEvent {
            code: KeyCode::Char('k'),
            modifiers: KeyModifiers::CONTROL,
        }];

        assert!(shortcut_bindings_have_prefix(&prefix, shortcut));
        assert!(!matches_shortcut_sequence(&prefix, shortcut));
    }

    #[test]
    fn ctrl_k_help_chord_matches_expected_keys() {
        let shortcut = &crate::config::Config::default().shortcuts.help;
        let sequence = [
            KeyComboEvent {
                code: KeyCode::Char('k'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char('s'),
                modifiers: KeyModifiers::CONTROL,
            },
        ];

        assert!(matches_shortcut_sequence(&sequence, shortcut));
    }

    #[test]
    fn ctrl_k_resize_chords_match_brackets_only() {
        let shortcut = &crate::config::Config::default().shortcuts.resize_increase;
        let matching = [
            KeyComboEvent {
                code: KeyCode::Char('k'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Char(']'),
                modifiers: KeyModifiers::CONTROL,
            },
        ];
        let non_matching = [
            KeyComboEvent {
                code: KeyCode::Char('k'),
                modifiers: KeyModifiers::CONTROL,
            },
            KeyComboEvent {
                code: KeyCode::Right,
                modifiers: KeyModifiers::CONTROL,
            },
        ];

        assert!(matches_shortcut_sequence(&matching, shortcut));
        assert!(!matches_shortcut_sequence(&non_matching, shortcut));
    }

    #[test]
    fn handle_normal_key_ctrl_k_focus_shortcuts_cycle_both_directions() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;

        app.state.focused = NAV_PANE_ID;
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Right, modifiers));
        assert_eq!(app.state.focused, 2);

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Left, modifiers));
        assert_eq!(app.state.focused, 1);
    }

    #[test]
    fn handle_normal_key_ctrl_k_previous_works_during_explorer_create_mode() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;

        app.state.focused = 2;
        app.explorer_create_mode = Some(ExplorerCreateMode::File);
        app.explorer_create_name = "draft.txt".to_string();

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Left, modifiers));
        assert_eq!(app.state.focused, 1);
        assert_eq!(app.explorer_create_mode, Some(ExplorerCreateMode::File));
    }

    #[test]
    fn handle_normal_key_ctrl_k_help_toggles_and_quit_returns_true() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;

        assert!(!app.show_shortcuts_help);
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('s'), modifiers));
        assert!(app.show_shortcuts_help);

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('s'), modifiers));
        assert!(!app.show_shortcuts_help);

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(app.handle_normal_key(KeyCode::Char('q'), modifiers));
    }

    #[test]
    fn handle_normal_key_ctrl_k_close_removes_focused_leaf() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;

        app.state.focused = EXPLORER_OPEN_TARGET_PANE_ID;
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('w'), modifiers));

        let mut ids = Vec::new();
        collect_leaf_ids(&app.layout, &mut ids);
        assert_eq!(ids, vec![1, 2, 4]);
        assert_eq!(app.state.focused, 1);
    }

    #[test]
    fn handle_normal_key_ctrl_k_close_keeps_nav_pane_visible() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;
        let expected_unsupported = io::Error::from(io::ErrorKind::Unsupported).to_string();

        app.state.focused = NAV_PANE_ID;
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('w'), modifiers));

        let mut ids = Vec::new();
        collect_leaf_ids(&app.layout, &mut ids);
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(app.status_message, expected_unsupported);
        assert_eq!(app.state.focused, NAV_PANE_ID);
    }

    #[test]
    fn handle_normal_key_ctrl_k_new_tab_keeps_nav_pane_visible() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;
        let expected_unsupported = io::Error::from(io::ErrorKind::Unsupported).to_string();

        app.state.focused = NAV_PANE_ID;
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('t'), modifiers));

        let mut ids = Vec::new();
        collect_leaf_ids(&app.layout, &mut ids);
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(app.status_message, expected_unsupported);
        assert_eq!(app.state.focused, NAV_PANE_ID);
    }

    #[test]
    fn handle_normal_key_ctrl_k_close_keeps_sidebar_pane_visible() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;
        let expected_unsupported = io::Error::from(io::ErrorKind::Unsupported).to_string();

        app.state.focused = SIDEBAR_PANE_ID;
        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('w'), modifiers));

        let mut ids = Vec::new();
        collect_leaf_ids(&app.layout, &mut ids);
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(app.status_message, expected_unsupported);
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn handle_normal_key_ctrl_k_resize_shortcuts_adjust_root_ratio() {
        let mut app = create_test_app(Path::new("/"));
        let modifiers = KeyModifiers::CONTROL;
        app.state.focused = EXPLORER_OPEN_TARGET_PANE_ID;

        let before = match app.layout {
            LayoutNode::Split { ratio, .. } => ratio,
            _ => panic!("expected root split"),
        };

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char(']'), modifiers));
        let grown = match app.layout {
            LayoutNode::Split { ratio, .. } => ratio,
            _ => panic!("expected root split"),
        };
        assert!(grown < before);

        assert!(!app.handle_normal_key(KeyCode::Char('k'), modifiers));
        assert!(!app.handle_normal_key(KeyCode::Char('['), modifiers));
        let restored = match app.layout {
            LayoutNode::Split { ratio, .. } => ratio,
            _ => panic!("expected root split"),
        };
        assert!((restored - before).abs() < 0.001);
    }

    #[test]
    fn handle_normal_key_vscode_split_shortcuts_keep_signal_when_no_pane_exists() {
        let mut app = create_test_app(Path::new("/"));
        app.panes.clear();
        app.state.focused = 99;
        let expected_not_found = io::Error::from(io::ErrorKind::NotFound).to_string();

        assert!(!app.handle_normal_key(KeyCode::Char('\\'), KeyModifiers::CONTROL));
        assert_eq!(app.status_message, expected_not_found);

        assert!(!app.handle_normal_key(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert!(!app.handle_normal_key(KeyCode::Down, KeyModifiers::CONTROL));
        assert_eq!(app.status_message, expected_not_found);
    }

    #[test]
    fn resize_focused_width_in_layout_grows_left_pane_with_greater_shortcut() {
        let mut layout = default_layout_tree();
        let changed =
            resize_focused_width_in_layout(&mut layout, NAV_PANE_ID, PANE_WIDTH_RESIZE_STEP);
        assert!(changed);
        if let LayoutNode::Split { first, .. } = layout {
            if let LayoutNode::Split { ratio, .. } = *first {
                assert!(
                    (ratio - (DEFAULT_NAV_WITHIN_LEFT_RATIO + PANE_WIDTH_RESIZE_STEP)).abs()
                        < 0.001
                );
            } else {
                panic!("expected nested left split");
            }
        } else {
            panic!("expected root split");
        }
    }

    #[test]
    fn resize_focused_width_in_layout_grows_right_pane_with_greater_shortcut() {
        let mut layout = default_layout_tree();
        let changed =
            resize_focused_width_in_layout(&mut layout, SIDEBAR_PANE_ID, PANE_WIDTH_RESIZE_STEP);
        assert!(changed);
        if let LayoutNode::Split { first, .. } = layout {
            if let LayoutNode::Split { ratio, .. } = *first {
                assert!(
                    (ratio - (DEFAULT_NAV_WITHIN_LEFT_RATIO - PANE_WIDTH_RESIZE_STEP)).abs()
                        < 0.001
                );
            } else {
                panic!("expected nested left split");
            }
        } else {
            panic!("expected root split");
        }
    }

    #[test]
    fn resize_focused_width_in_layout_shrinks_left_pane_with_less_shortcut() {
        let mut layout = default_layout_tree();
        let changed =
            resize_focused_width_in_layout(&mut layout, NAV_PANE_ID, -PANE_WIDTH_RESIZE_STEP);
        assert!(changed);
        if let LayoutNode::Split { first, .. } = layout {
            if let LayoutNode::Split { ratio, .. } = *first {
                assert!(
                    (ratio - clamp_ratio(DEFAULT_NAV_WITHIN_LEFT_RATIO - PANE_WIDTH_RESIZE_STEP))
                        .abs()
                        < 0.001
                );
            } else {
                panic!("expected nested left split");
            }
        } else {
            panic!("expected root split");
        }
    }

    #[test]
    fn resize_focused_width_in_layout_returns_false_without_vertical_split() {
        let mut layout = LayoutNode::TabGroup {
            active: 0,
            panes: vec![1],
        };
        let changed = resize_focused_width_in_layout(&mut layout, 1, PANE_WIDTH_RESIZE_STEP);
        assert!(!changed);
    }

    #[test]
    fn build_explorer_items_returns_sorted_limited_items() {
        let root = create_test_dir("explorer-items");
        let dir_path = root.join("z_dir");
        let file_a = root.join("a.txt");
        let file_b = root.join("b.txt");
        fs::create_dir_all(&dir_path).expect("dir should be created");
        fs::write(&file_a, "a").expect("file a should be created");
        fs::write(&file_b, "b").expect("file b should be created");

        let items = build_explorer_items(&root, 2);
        assert_eq!(items.len(), 2);
        assert!(items[0].is_dir);
        assert_eq!(items[0].name, "z_dir");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_explorer_lines_adds_overflow_indicator() {
        let root = create_test_dir("explorer-lines");
        fs::write(root.join("a.txt"), "a").expect("file a should be created");
        fs::write(root.join("b.txt"), "b").expect("file b should be created");

        let lines = build_explorer_lines(&root, 1, 0, &BTreeSet::new());
        assert!(lines.iter().any(|line| line.starts_with("root: ")));
        assert!(lines.iter().any(|line| line.contains("... 1 more")));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_explorer_entries_include_children_only_when_expanded() {
        let root = create_test_dir("explorer-expanded");
        let folder = root.join("folder");
        fs::create_dir_all(&folder).expect("folder should be created");
        fs::write(folder.join("nested.txt"), "n").expect("nested file should be created");

        let collapsed = build_explorer_entries(&root, MAX_EXPLORER_ITEMS, &BTreeSet::new());
        assert!(collapsed.iter().any(|entry| entry.item.path == folder));
        assert!(!collapsed
            .iter()
            .any(|entry| entry.item.name == "nested.txt"));

        let mut expanded = BTreeSet::new();
        expanded.insert(folder.clone());
        let opened = build_explorer_entries(&root, MAX_EXPLORER_ITEMS, &expanded);
        assert!(opened.iter().any(|entry| entry.item.path == folder));
        assert!(opened.iter().any(|entry| entry.item.name == "nested.txt"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_explorer_lines_show_nested_indent_when_expanded() {
        let root = create_test_dir("explorer-indent");
        let folder = root.join("folder");
        fs::create_dir_all(&folder).expect("folder should be created");
        fs::write(folder.join("nested.txt"), "n").expect("nested file should be created");

        let mut expanded = BTreeSet::new();
        expanded.insert(folder);
        let lines = build_explorer_lines(&root, MAX_EXPLORER_ITEMS, 0, &expanded);

        assert!(lines.iter().any(|line| line.contains("[D][-] folder/")));
        assert!(lines.iter().any(|line| line.contains("  [F] nested.txt")));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn explorer_parent_directory_returns_parent_when_available() {
        let path = PathBuf::from("/tmp/a/b");
        let parent = explorer_parent_directory(&path).expect("parent should exist");
        assert_eq!(parent, PathBuf::from("/tmp/a"));
    }

    #[test]
    fn explorer_parent_directory_returns_none_at_root() {
        let path = PathBuf::from("/");
        assert_eq!(explorer_parent_directory(&path), None);
    }

    #[test]
    fn build_explorer_create_prompt_reflects_pending_and_active_modes() {
        assert_eq!(
            build_explorer_create_prompt(true, None, ""),
            Some("new> d:directory | f:file | Esc:cancel".to_string())
        );
        assert_eq!(
            build_explorer_create_prompt(false, Some(ExplorerCreateMode::Directory), "src"),
            Some("new directory: src_ (Enter create, Esc cancel)".to_string())
        );
        assert_eq!(build_explorer_create_prompt(false, None, ""), None);
    }

    #[test]
    fn cursor_position_in_area_clamps_column_and_applies_scroll() {
        let area = Rect::new(10, 4, 5, 3);

        assert_eq!(
            cursor_position_in_area(area, 9, 2, 1),
            Some(Position::new(14, 5))
        );
        assert_eq!(cursor_position_in_area(area, 0, 0, 1), None);
        assert_eq!(cursor_position_in_area(area, 0, 4, 0), None);
    }

    #[test]
    fn search_cursor_position_tracks_end_of_query() {
        let mut app = create_test_app(Path::new("/"));
        app.sidebar_view = crate::extensions::search::SidebarView::Search;
        app.search_state.query = "main".to_string();

        let position = app
            .search_cursor_position(Rect::new(5, 3, 20, 4))
            .expect("search cursor should be visible");

        assert_eq!(position, Position::new(17, 3));
    }

    #[test]
    fn explorer_cursor_position_tracks_create_name() {
        let mut app = create_test_app(Path::new("/"));
        app.explorer_create_mode = Some(ExplorerCreateMode::File);
        app.explorer_create_name = "draft.txt".to_string();

        let position = app
            .explorer_cursor_position(Rect::new(5, 3, 30, 6))
            .expect("explorer cursor should be visible");

        assert_eq!(position, Position::new(24, 4));
    }

    #[test]
    fn create_explorer_entry_creates_directory_and_file() {
        let root = create_test_dir("explorer-create");
        let directory = create_explorer_entry(&root, ExplorerCreateMode::Directory, "alpha")
            .expect("directory should be created");
        let file = create_explorer_entry(&root, ExplorerCreateMode::File, "beta.txt")
            .expect("file should be created");
        assert!(directory.is_dir());
        assert!(file.is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_explorer_entry_rejects_empty_and_separator_names() {
        let root = create_test_dir("explorer-create-invalid");
        assert!(create_explorer_entry(&root, ExplorerCreateMode::File, "  ").is_err());
        assert!(create_explorer_entry(&root, ExplorerCreateMode::File, "a/b").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn submit_explorer_create_with_empty_name_sets_pane_error() {
        let root = create_test_dir("explorer-empty-name");
        let mut app = create_test_app(&root);
        app.explorer_create_mode = Some(ExplorerCreateMode::File);
        app.explorer_create_name = "   ".to_string();

        app.submit_explorer_create();

        assert_eq!(app.explorer_create_mode, Some(ExplorerCreateMode::File));
        assert!(!app.status_message.is_empty());
        assert!(app.pane_error.is_some());
        assert_eq!(
            app.pane_error
                .as_ref()
                .map(|value| value.pane_id)
                .expect("pane error should exist"),
            SIDEBAR_PANE_ID
        );
        assert_eq!(
            app.pane_error
                .as_ref()
                .map(|value| value.message.clone())
                .expect("pane error should exist"),
            app.status_message
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn submit_explorer_create_permission_error_sets_pane_error() {
        let root = create_test_dir("explorer-permission-error");
        let locked = root.join("locked");
        fs::create_dir_all(&locked).expect("locked dir should be created");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555))
            .expect("permissions should be set");

        let mut app = create_test_app(&locked);
        app.explorer_create_mode = Some(ExplorerCreateMode::File);
        app.explorer_create_name = "blocked.txt".to_string();

        app.submit_explorer_create();

        assert_eq!(app.explorer_create_mode, Some(ExplorerCreateMode::File));
        assert!(!app.status_message.is_empty());
        assert!(app.pane_error.is_some());
        assert_eq!(
            app.pane_error
                .as_ref()
                .map(|value| value.pane_id)
                .expect("pane error should exist"),
            SIDEBAR_PANE_ID
        );
        assert_eq!(
            app.pane_error
                .as_ref()
                .map(|value| value.message.clone())
                .expect("pane error should exist"),
            app.status_message
        );

        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755))
            .expect("permissions should be restored");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_quote("plain"), "'plain'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }

    #[test]
    fn build_nvim_open_command_quotes_paths() {
        assert_eq!(
            build_nvim_open_command(Path::new("/tmp/README.md")),
            "nvim -p '/tmp/README.md'"
        );
        assert_eq!(
            build_nvim_open_command(Path::new("/tmp/a b.md")),
            "nvim -p '/tmp/a b.md'"
        );
        assert_eq!(
            build_nvim_open_command_at_line(Path::new("/tmp/main.rs"), 42),
            "nvim +42 -p '/tmp/main.rs'"
        );
    }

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
    fn key_to_pty_bytes_maps_extended_special_keys() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Tab, KeyModifiers::NONE),
            Some(vec![b'\t'])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Backspace, KeyModifiers::NONE),
            Some(vec![0x7f])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Esc, KeyModifiers::NONE),
            Some(vec![0x1b])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Home, KeyModifiers::NONE),
            Some(b"\x1b[H".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::End, KeyModifiers::NONE),
            Some(b"\x1b[F".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Delete, KeyModifiers::NONE),
            Some(b"\x1b[3~".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::PageUp, KeyModifiers::NONE),
            Some(b"\x1b[5~".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::PageDown, KeyModifiers::NONE),
            Some(b"\x1b[6~".to_vec())
        );
    }

    #[test]
    fn key_to_pty_bytes_rejects_unsupported_control_chars() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('1'), KeyModifiers::CONTROL),
            None
        );
        assert_eq!(key_to_pty_bytes(KeyCode::F(1), KeyModifiers::NONE), None);
    }

    #[test]
    fn key_to_pty_bytes_supports_ctrl_space_and_alt_shift_char() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char(' '), KeyModifiers::CONTROL),
            Some(vec![0])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('M'), KeyModifiers::ALT | KeyModifiers::SHIFT),
            Some(vec![0x1b, b'M'])
        );
    }

    #[test]
    fn status_text_excludes_removed_menu_shortcut() {
        let config = crate::config::Config::default();
        assert!(!config
            .shortcuts
            .split_vertical
            .iter()
            .any(|binding| binding == "m"));
        assert!(!config
            .shortcuts
            .split_horizontal
            .iter()
            .any(|binding| binding == "m"));
        assert!(!config.shortcuts.help.iter().any(|binding| binding == "m"));
    }

    #[test]
    fn command_preview_truncates_long_command_name() {
        assert_eq!(command_preview("abcdefghijkl value"), "abcd");
    }

    #[test]
    fn content_area_handles_minimal_heights() {
        let area = Rect::new(0, 0, 80, 1);
        assert_eq!(content_area(area), Rect::new(0, 0, 80, 1));
    }

    #[test]
    fn centered_rect_clamps_to_available_space() {
        let centered = centered_rect(100, 50, Rect::new(0, 0, 20, 8));
        assert_eq!(centered.width, 18);
        assert_eq!(centered.height, 6);
        assert_eq!(centered.x, 1);
        assert_eq!(centered.y, 1);
    }

    #[test]
    fn build_explorer_lines_handles_empty_directory() {
        let root = create_test_dir("explorer-empty");
        let lines = build_explorer_lines(&root, 5, 0, &BTreeSet::new());
        assert!(lines.iter().any(|line| line.starts_with("root: ")));
        assert!(lines.iter().any(|line| line == "empty directory"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn explorer_selection_at_position_skips_root_and_selects_first_item_line() {
        let root = create_test_dir("explorer-click");
        fs::write(root.join("a.txt"), "a").expect("fixture should be created");

        let layout = default_layout_tree();
        let area = Rect::new(0, 0, 120, 40);
        assert_eq!(
            explorer_selection_at_position(
                &layout,
                area,
                &root,
                MAX_EXPLORER_ITEMS,
                &BTreeSet::new(),
                0,
                18,
                1
            ),
            None
        );
        assert_eq!(
            explorer_selection_at_position(
                &layout,
                area,
                &root,
                MAX_EXPLORER_ITEMS,
                &BTreeSet::new(),
                0,
                18,
                2
            ),
            Some(0)
        );

        let _ = fs::remove_dir_all(&root);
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
    fn load_persisted_state_for_config_skips_files_when_disabled() {
        let root = create_test_dir("persisted-disabled-load");
        let state_path = root.join("state.json");
        let state = PersistedState {
            focused: 9,
            ..PersistedState::default()
        };

        write_persisted_state(&state_path, &state).expect("state should be written");

        let loaded = load_persisted_state_for_config(&state_path, false);
        assert_eq!(loaded, PersistedState::default());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_output_ignores_carriage_return_and_caps_buffer() {
        let mut lines = VecDeque::new();
        let mut partial_line = String::new();
        append_output(&mut lines, &mut partial_line, "a\rb\n");
        assert_eq!(lines.back().expect("line should exist"), "ab");

        let mut chunk = String::new();
        for index in 0..(MAX_BUFFER_LINES + 5) {
            chunk.push_str(&format!("{index}\n"));
        }
        append_output(&mut lines, &mut partial_line, &chunk);
        assert_eq!(lines.len(), MAX_BUFFER_LINES);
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
        assert_eq!(state.next_pane_id, 5);
        assert_eq!(next_id, 5);
    }

    #[test]
    fn handle_mouse_event_focuses_pane_on_left_click() {
        let (output_tx, _) = mpsc::channel();
        let (_, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();
        let mut app = App {
            config: crate::config::Config::default(),
            state: AppState::new(persisted, std::path::Path::new("/")),
            state_path: PathBuf::new(),
            cwd: PathBuf::new(),
            shell: String::new(),
            layout: default_layout_tree(),
            panes: BTreeMap::new(),
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 100, 40),
            status_message: String::new(),
            show_shortcuts_help: false,
            explorer_selected: 0,
            explorer_scroll: 0,
            explorer_expanded: BTreeSet::new(),
            explorer_new_prefix_pending: false,
            explorer_create_mode: None,
            explorer_create_name: String::new(),
            nav_selected_view: crate::extensions::search::SidebarView::Explorer,
            sidebar_view: crate::extensions::search::SidebarView::Explorer,
            search_state: crate::extensions::search::SearchState::default(),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
        };
        app.state.focused = NAV_PANE_ID;

        // Click main editor area to focus pane 3
        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 75,
            row: 10,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.state.focused, EXPLORER_OPEN_TARGET_PANE_ID);
    }

    #[test]
    fn handle_mouse_event_drags_split_to_resize() {
        let (output_tx, _) = mpsc::channel();
        let (_, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();
        let mut app = App {
            config: crate::config::Config::default(),
            state: AppState::new(persisted, std::path::Path::new("/")),
            state_path: PathBuf::new(),
            cwd: PathBuf::new(),
            shell: String::new(),
            layout: default_layout_tree(),
            panes: BTreeMap::new(),
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 100, 40),
            status_message: String::new(),
            show_shortcuts_help: false,
            explorer_selected: 0,
            explorer_scroll: 0,
            explorer_expanded: BTreeSet::new(),
            explorer_new_prefix_pending: false,
            explorer_create_mode: None,
            explorer_create_name: String::new(),
            nav_selected_view: crate::extensions::search::SidebarView::Explorer,
            sidebar_view: crate::extensions::search::SidebarView::Explorer,
            search_state: crate::extensions::search::SearchState::default(),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
        };

        let boundary_column = (0..app.last_area.width)
            .find(|column| app.find_split_boundary_index(*column, 15).is_some())
            .expect("default layout should expose a draggable split boundary");

        // Down click on the split boundary between nav and the adjacent left panel.
        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: boundary_column,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_some());

        // Drag it right to widen the nav pane.
        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Drag(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });

        // Up click to finish.
        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: 20,
            row: 15,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.drag_split_index.is_none());

        // Check the nested left split ratio widened from the default nav ratio.
        if let LayoutNode::Split { first, .. } = app.layout {
            if let LayoutNode::Split { ratio, .. } = *first {
                assert!(ratio > DEFAULT_NAV_WITHIN_LEFT_RATIO);
            } else {
                panic!("expected nested left split");
            }
        } else {
            panic!("Root should be a split!");
        }
    }

    #[test]
    fn handle_mouse_event_ignores_right_click() {
        let (output_tx, _) = mpsc::channel();
        let (_, output_rx) = mpsc::channel();
        let persisted = PersistedState::default();
        let mut app = App {
            config: crate::config::Config::default(),
            state: AppState::new(persisted, std::path::Path::new("/")),
            state_path: PathBuf::new(),
            cwd: PathBuf::new(),
            shell: String::new(),
            layout: LayoutNode::TabGroup {
                active: 0,
                panes: vec![1],
            },
            panes: BTreeMap::new(),
            output_tx,
            output_rx,
            last_area: Rect::new(0, 0, 100, 40),
            status_message: String::new(),
            show_shortcuts_help: false,
            explorer_selected: 0,
            explorer_scroll: 0,
            explorer_expanded: BTreeSet::new(),
            explorer_new_prefix_pending: false,
            explorer_create_mode: None,
            explorer_create_name: String::new(),
            nav_selected_view: crate::extensions::search::SidebarView::Explorer,
            sidebar_view: crate::extensions::search::SidebarView::Explorer,
            search_state: crate::extensions::search::SearchState::default(),
            pane_error: None,
            drag_split_index: None,
            pending_shortcut: Vec::new(),
            extension_manager: crate::extensions::ExtensionManager::new(),
        };

        app.drag_split_index = Some(5); // Simulate active drag

        // Right click should not clear drag index, should be ignored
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
    fn nav_panel_click_switches_to_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;
        app.handle_mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 2,
            modifiers: KeyModifiers::NONE,
        });

        assert_eq!(
            app.sidebar_view,
            crate::extensions::search::SidebarView::Search
        );
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn search_sidebar_typing_populates_results() {
        let root = create_test_dir("search-sidebar-typing");
        fs::write(root.join("main.rs"), "fn app_main() {}\n").expect("fixture should exist");
        let mut app = create_test_app(&root);
        app.sidebar_view = crate::extensions::search::SidebarView::Search;
        app.nav_selected_view = crate::extensions::search::SidebarView::Search;
        app.state.focused = SIDEBAR_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.search_state.query, "a");
        assert!(!app.search_state.results.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn nav_panel_jk_and_enter_activate_search_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.state.focused = NAV_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Char('j'), KeyModifiers::NONE));
        assert_eq!(
            app.nav_selected_view,
            crate::extensions::search::SidebarView::Search
        );

        assert!(!app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.sidebar_view,
            crate::extensions::search::SidebarView::Search
        );
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn nav_panel_uses_configured_arrow_and_open_shortcuts() {
        let mut app = create_test_app(Path::new("/"));
        app.config.shortcuts.nav_down = crate::config::ShortcutBindings::new(&["down"]);
        app.config.shortcuts.nav_open = crate::config::ShortcutBindings::new(&["right"]);
        app.state.focused = NAV_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(
            app.nav_selected_view,
            crate::extensions::search::SidebarView::Search
        );

        assert!(!app.handle_normal_key(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(
            app.sidebar_view,
            crate::extensions::search::SidebarView::Search
        );
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
    }

    #[test]
    fn tree_arrow_shortcuts_move_open_and_go_to_parent() {
        let root = create_test_dir("tree-arrow-shortcuts");
        let folder = root.join("folder");
        fs::create_dir_all(&folder).expect("folder should be created");
        fs::write(root.join("alpha.txt"), "a").expect("alpha should exist");
        fs::write(root.join("beta.txt"), "b").expect("beta should exist");

        let mut app = create_test_app(&root);
        app.state.focused = SIDEBAR_PANE_ID;
        app.explorer_selected = 1;

        assert!(!app.handle_tree_explorer_key(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(app.explorer_selected, 0);

        assert!(!app.handle_tree_explorer_key(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.explorer_selected, 1);

        app.explorer_selected = 0;
        assert!(!app.handle_tree_explorer_key(KeyCode::Right, KeyModifiers::NONE));
        assert!(app.explorer_expanded.contains(&folder));

        app.state.explorer_root = folder.clone();
        assert!(!app.handle_tree_explorer_key(KeyCode::Left, KeyModifiers::NONE));
        assert_eq!(app.state.explorer_root, root);

        let _ = fs::remove_dir_all(&app.state.explorer_root);
    }

    #[test]
    fn nav_panel_enter_on_explorer_restores_explorer_sidebar() {
        let mut app = create_test_app(Path::new("/"));
        app.sidebar_view = crate::extensions::search::SidebarView::Search;
        app.nav_selected_view = crate::extensions::search::SidebarView::Explorer;
        app.state.focused = NAV_PANE_ID;

        assert!(!app.handle_normal_key(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.sidebar_view,
            crate::extensions::search::SidebarView::Explorer
        );
        assert_eq!(app.state.focused, SIDEBAR_PANE_ID);
        assert_eq!(
            app.nav_selected_view,
            crate::extensions::search::SidebarView::Explorer
        );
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
