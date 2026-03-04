use std::{
    collections::VecDeque,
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
        self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use ratatui::{
    prelude::*,
    widgets::Wrap,
    widgets::{Block, Borders, Paragraph},
};

use crate::{
    layout::{compute_pane_rects, PaneRects},
    state::{
        AppState, FocusedPane, PersistedPaneTabs, PersistedState, SPLIT_STEP, STATE_FILE_NAME,
        STATUS_HEIGHT,
    },
};

pub const POLL_TIMEOUT_MS: u64 = 100;
pub const TITLE_LEFT: &str = "Left (explorer)";
pub const TITLE_RIGHT_TOP: &str = "Right Top (nvim)";
pub const TITLE_RIGHT_BOTTOM: &str = "Right Bottom (shell)";
pub const STATUS_TEXT: &str =
    "q quit | tab focus | [/] tab prev/next | t new tab | x close tab | m menu | z compact | ctrl+h/l left split | ctrl+j/k top split | j/k nav(left) | enter open dir | backspace up dir | : command | !help app commands | drag mouse splitter";
pub const DEFAULT_LEFT_COMMAND: &str = "tree";
pub const DEFAULT_RIGHT_TOP_COMMAND: &str = "nvim";
pub const DEFAULT_RIGHT_BOTTOM_COMMAND: &str = "";
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 250;
pub const MIN_PTY_COLS: u16 = 20;
pub const MIN_PTY_ROWS: u16 = 5;
pub const MAX_EXPLORER_ITEMS: usize = 200;
pub const CONTEXT_MENU_WIDTH: u16 = 28;
pub const COMPACT_MAX_VISIBLE_LINES: usize = 8;
#[cfg(test)]
pub const MISSING_STATE_TEST_FILE: &str = ".vimai-temp/missing-vimai-state.json";

pub struct App {
    pub state: AppState,
    state_path: PathBuf,
    cwd: PathBuf,
    shell: String,
    panes: PaneSet,
    output_tx: Sender<PaneOutput>,
    output_rx: Receiver<PaneOutput>,
    is_command_mode: bool,
    drag_target: Option<DragTarget>,
    last_area: Rect,
    status_message: String,
    explorer_selected: usize,
    context_menu: Option<ContextMenu>,
    confirm_close_tab: Option<FocusedPane>,
}

#[derive(Clone)]
struct ExplorerItem {
    is_dir: bool,
    name: String,
    path: PathBuf,
}

#[derive(Clone, Copy)]
enum DragTarget {
    VerticalSplit,
    HorizontalSplit,
}

#[derive(Clone, Copy)]
enum PaneAction {
    HidePane,
    CloseShell,
    CloseApp,
    SplitHorizontal,
    SplitVertical,
    DuplicatePane,
}

struct ContextMenu {
    pane: FocusedPane,
    selected: usize,
    area: Rect,
}

pub struct PaneOutput {
    pane: FocusedPane,
    text: String,
}

struct PaneSet {
    left: PaneSession,
    right_top: PaneSession,
    right_bottom: PaneSession,
}

impl PaneSet {
    fn get(&self, pane: FocusedPane) -> &PaneSession {
        match pane {
            FocusedPane::Left => &self.left,
            FocusedPane::RightTop => &self.right_top,
            FocusedPane::RightBottom => &self.right_bottom,
        }
    }

    fn get_mut(&mut self, pane: FocusedPane) -> &mut PaneSession {
        match pane {
            FocusedPane::Left => &mut self.left,
            FocusedPane::RightTop => &mut self.right_top,
            FocusedPane::RightBottom => &mut self.right_bottom,
        }
    }

    fn sessions_mut(&mut self) -> [&mut PaneSession; 3] {
        [&mut self.left, &mut self.right_top, &mut self.right_bottom]
    }

    fn set(&mut self, pane: FocusedPane, session: PaneSession) {
        match pane {
            FocusedPane::Left => self.left = session,
            FocusedPane::RightTop => self.right_top = session,
            FocusedPane::RightBottom => self.right_bottom = session,
        }
    }
}

struct PaneSession {
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    lines: VecDeque<String>,
    partial_line: String,
    input_buffer: String,
    last_command: String,
    tab_commands: Vec<String>,
    active_tab: usize,
}

impl App {
    pub fn new(cwd: &Path) -> Result<Self> {
        let state_path = cwd.join(STATE_FILE_NAME);
        let persisted = read_persisted_state(&state_path).unwrap_or_default();
        let left_startup =
            resolve_startup_command(persisted.left_tabs.as_ref(), DEFAULT_LEFT_COMMAND);
        let right_top_startup =
            resolve_startup_command(persisted.right_top_tabs.as_ref(), DEFAULT_RIGHT_TOP_COMMAND);
        let right_bottom_startup = resolve_startup_command(
            persisted.right_bottom_tabs.as_ref(),
            DEFAULT_RIGHT_BOTTOM_COMMAND,
        );
        let (output_tx, output_rx) = mpsc::channel::<PaneOutput>();
        let shell = resolve_shell();
        let panes = PaneSet {
            left: create_pane_session(
                &shell,
                &left_startup,
                cwd,
                output_tx.clone(),
                FocusedPane::Left,
            )?,
            right_top: create_pane_session(
                &shell,
                &right_top_startup,
                cwd,
                output_tx.clone(),
                FocusedPane::RightTop,
            )?,
            right_bottom: create_pane_session(
                &shell,
                &right_bottom_startup,
                cwd,
                output_tx.clone(),
                FocusedPane::RightBottom,
            )?,
        };
        let mut panes = panes;
        apply_persisted_tabs(&mut panes.left, persisted.left_tabs.as_ref());
        apply_persisted_tabs(&mut panes.right_top, persisted.right_top_tabs.as_ref());
        apply_persisted_tabs(
            &mut panes.right_bottom,
            persisted.right_bottom_tabs.as_ref(),
        );
        Ok(Self {
            state: AppState::new(persisted, cwd),
            state_path,
            cwd: cwd.to_path_buf(),
            shell,
            panes,
            output_tx,
            output_rx,
            is_command_mode: false,
            drag_target: None,
            last_area: Rect::new(0, 0, 0, 0),
            status_message: "ready".to_string(),
            explorer_selected: 0,
            context_menu: None,
            confirm_close_tab: None,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, event::EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        let mut should_quit = false;

        while !should_quit {
            let size = terminal.size()?;
            self.last_area = Rect::new(0, 0, size.width, size.height);
            self.resize_pty_sessions()?;
            self.drain_output();
            terminal.draw(|frame| self.render(frame))?;
            if event::poll(Duration::from_millis(POLL_TIMEOUT_MS))? {
                should_quit = self.handle_event(event::read()?);
            }
        }

        self.shutdown_panes();
        write_persisted_state(&self.state_path, &self.build_persisted_state())?;
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            event::DisableMouseCapture
        )?;
        terminal.show_cursor()?;
        Ok(())
    }

    fn handle_event(&mut self, event_value: Event) -> bool {
        match event_value {
            Event::Resize(_, _) => {
                let _ = self.resize_pty_sessions();
                false
            }
            Event::Mouse(mouse_event) => {
                if let Some(quit) = self.handle_context_menu_mouse(mouse_event) {
                    return quit;
                }
                self.handle_mouse_event(mouse_event);
                false
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if self.confirm_close_tab.is_some() {
                    return self.handle_close_confirm_key(key.code);
                }
                if self.context_menu.is_some() {
                    return self.handle_context_menu_key(key.code);
                }
                if self.is_command_mode {
                    return self.handle_command_input(key.code);
                }

                if let Some((left_delta, top_delta)) =
                    split_resize_delta(key.code, key.modifiers)
                {
                    if left_delta != 0.0 {
                        self.state.adjust_left_ratio(left_delta);
                    }
                    if top_delta != 0.0 {
                        self.state.adjust_top_ratio(top_delta);
                    }
                    let _ = self.resize_pty_sessions();
                    return false;
                }

                match key.code {
                    KeyCode::Char('q') => true,
                    KeyCode::Tab => {
                        self.cycle_focus_visible();
                        false
                    }
                    KeyCode::Char('m') => {
                        self.open_context_menu(
                            self.state.focused,
                            self.last_area.x + 1,
                            self.last_area.y + 1,
                        );
                        false
                    }
                    KeyCode::Char('z') => {
                        self.state.toggle_compact_mode();
                        self.status_message = if self.state.compact_mode {
                            "compact mode enabled".to_string()
                        } else {
                            "compact mode disabled".to_string()
                        };
                        false
                    }
                    KeyCode::Char('t') => {
                        let _ = self.create_new_tab(self.state.focused);
                        false
                    }
                    KeyCode::Char('x') => {
                        self.request_close_tab(self.state.focused);
                        false
                    }
                    KeyCode::Char('[') => {
                        let _ = self.switch_tab_relative(self.state.focused, -1);
                        false
                    }
                    KeyCode::Char(']') => {
                        let _ = self.switch_tab_relative(self.state.focused, 1);
                        false
                    }
                    KeyCode::Char('j') => {
                        if matches!(self.state.focused, FocusedPane::Left) {
                            self.move_explorer_selection(1);
                        }
                        false
                    }
                    KeyCode::Char('k') => {
                        if matches!(self.state.focused, FocusedPane::Left) {
                            self.move_explorer_selection(-1);
                        }
                        false
                    }
                    KeyCode::Enter => {
                        if matches!(self.state.focused, FocusedPane::Left) {
                            self.open_selected_explorer_item();
                            false
                        } else {
                            false
                        }
                    }
                    KeyCode::Backspace => {
                        if matches!(self.state.focused, FocusedPane::Left) {
                            self.explorer_navigate_parent();
                            false
                        } else {
                            false
                        }
                    }
                    KeyCode::Char(':') => {
                        self.is_command_mode = true;
                        false
                    }
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        let _ = self.send_ctrl_c(self.state.focused);
                        false
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn handle_mouse_event(&mut self, mouse_event: MouseEvent) {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return;
        }
        let panes = compute_pane_rects(
            self.last_area,
            self.state.left_ratio,
            self.state.top_ratio,
            STATUS_HEIGHT,
        );

        match mouse_event.kind {
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(pane) =
                    pane_for_title_hit(mouse_event.column, mouse_event.row, panes, &self.state)
                {
                    self.open_context_menu(pane, mouse_event.column, mouse_event.row);
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(pane) =
                    pane_for_point(mouse_event.column, mouse_event.row, panes, &self.state)
                {
                    self.state.focused = pane;
                }
                if self.handle_tab_mouse_click(mouse_event, panes) {
                    return;
                }
                self.drag_target = identify_drag_target(mouse_event.column, mouse_event.row, panes);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(target) = self.drag_target {
                    match target {
                        DragTarget::VerticalSplit => {
                            let x_offset = mouse_event.column.saturating_sub(self.last_area.x);
                            let ratio = x_offset as f32 / self.last_area.width.max(1) as f32;
                            self.state.left_ratio = crate::layout::clamp_ratio(ratio);
                            let _ = self.resize_pty_sessions();
                        }
                        DragTarget::HorizontalSplit => {
                            let y_offset = mouse_event.row.saturating_sub(self.last_area.y);
                            let content_height =
                                self.last_area.height.saturating_sub(STATUS_HEIGHT).max(1);
                            let ratio = y_offset as f32 / content_height as f32;
                            self.state.top_ratio = crate::layout::clamp_ratio(ratio);
                            let _ = self.resize_pty_sessions();
                        }
                    }
                }
            }
            MouseEventKind::Up(MouseButton::Left) | MouseEventKind::Moved => {
                self.drag_target = None;
            }
            _ => {}
        }
    }

    fn handle_command_input(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => {
                let pane = self.panes.get_mut(self.state.focused);
                self.is_command_mode = false;
                pane.input_buffer.clear();
                false
            }
            KeyCode::Backspace => {
                let pane = self.panes.get_mut(self.state.focused);
                pane.input_buffer.pop();
                false
            }
            KeyCode::Enter => {
                let command = self
                    .panes
                    .get(self.state.focused)
                    .input_buffer
                    .trim()
                    .to_string();
                if !command.is_empty() {
                    if let Some(app_command) = command.strip_prefix('!') {
                        if self.execute_app_command(app_command) {
                            self.is_command_mode = false;
                            self.panes.get_mut(self.state.focused).input_buffer.clear();
                            return true;
                        }
                    } else if let Err(error) =
                        write_line_to_pane(self.panes.get_mut(self.state.focused), &command)
                    {
                        self.status_message = format!("command failed: {error}");
                    }
                }
                self.panes.get_mut(self.state.focused).input_buffer.clear();
                self.is_command_mode = false;
                false
            }
            KeyCode::Char(value) => {
                let pane = self.panes.get_mut(self.state.focused);
                pane.input_buffer.push(value);
                false
            }
            _ => false,
        }
    }

    fn execute_app_command(&mut self, app_command: &str) -> bool {
        let command = app_command.trim();
        if command.is_empty() {
            self.status_message = "app command is empty".to_string();
            return false;
        }
        if command == "quit" || command == "q" {
            self.status_message = "quitting".to_string();
            return true;
        }
        if command == "help" {
            self.status_message =
                "commands: !help !reset !refresh !compact !root <path> !mkdir <name> !touch <name> !quit"
                    .to_string();
            return false;
        }
        if command == "reset" {
            self.state.reset_layout();
            if let Err(error) = self.resize_pty_sessions() {
                self.status_message = format!("reset failed: {error}");
                return false;
            }
            self.status_message = "layout reset".to_string();
            return false;
        }
        if command == "refresh" {
            self.clamp_explorer_selection();
            self.status_message = "explorer refreshed".to_string();
            return false;
        }
        if command == "compact" {
            self.state.toggle_compact_mode();
            self.status_message = if self.state.compact_mode {
                "compact mode enabled".to_string()
            } else {
                "compact mode disabled".to_string()
            };
            return false;
        }
        if let Some(raw_path) = command.strip_prefix("root ") {
            let root = resolve_explorer_target(&self.state.explorer_root, raw_path.trim());
            if root.is_dir() {
                self.state.explorer_root = root;
                self.explorer_selected = 0;
                self.status_message =
                    format!("explorer root: {}", self.state.explorer_root.display());
            } else {
                self.status_message = "root path must be an existing directory".to_string();
            }
            return false;
        }
        if let Some(name) = command.strip_prefix("mkdir ") {
            let target = resolve_explorer_target(&self.state.explorer_root, name.trim());
            match fs::create_dir_all(&target) {
                Ok(()) => {
                    self.clamp_explorer_selection();
                    self.status_message = format!("created directory: {}", target.display());
                }
                Err(error) => {
                    self.status_message = format!("mkdir failed: {error}");
                }
            }
            return false;
        }
        if let Some(name) = command.strip_prefix("touch ") {
            let target = resolve_explorer_target(&self.state.explorer_root, name.trim());
            match fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&target)
            {
                Ok(_) => {
                    self.clamp_explorer_selection();
                    self.status_message = format!("created file: {}", target.display());
                }
                Err(error) => {
                    self.status_message = format!("touch failed: {error}");
                }
            }
            return false;
        }
        self.status_message = format!("unknown app command: {command}");
        false
    }

    fn cycle_focus_visible(&mut self) {
        for _ in 0..3 {
            self.state.cycle_focus();
            if self.state.is_visible(self.state.focused) {
                return;
            }
        }
    }

    fn move_explorer_selection(&mut self, delta: isize) {
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        self.explorer_selected = next_selection_index(self.explorer_selected, items.len(), delta);
    }

    fn open_selected_explorer_item(&mut self) {
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        if items.is_empty() {
            self.status_message = "explorer is empty".to_string();
            return;
        }
        let selected = self.explorer_selected.min(items.len().saturating_sub(1));
        let item = &items[selected];
        if item.is_dir {
            self.state.explorer_root = item.path.clone();
            self.explorer_selected = 0;
            self.status_message =
                format!("opened directory: {}", self.state.explorer_root.display());
            return;
        }
        self.status_message = format!("selected file: {}", item.path.display());
    }

    fn explorer_navigate_parent(&mut self) {
        let Some(parent) = self.state.explorer_root.parent() else {
            self.status_message = "already at filesystem root".to_string();
            return;
        };
        if !parent.is_dir() {
            self.status_message = "parent path is not a directory".to_string();
            return;
        }
        self.state.explorer_root = parent.to_path_buf();
        self.explorer_selected = 0;
        self.status_message = format!("opened parent: {}", self.state.explorer_root.display());
    }

    fn clamp_explorer_selection(&mut self) {
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        self.explorer_selected = self.explorer_selected.min(items.len().saturating_sub(1));
    }

    fn open_context_menu(&mut self, pane: FocusedPane, anchor_x: u16, anchor_y: u16) {
        let actions = pane_actions();
        let height = actions.len() as u16 + 2;
        let max_x = self.last_area.width.saturating_sub(CONTEXT_MENU_WIDTH);
        let max_y = self.last_area.height.saturating_sub(height);
        let x = anchor_x.min(max_x);
        let y = anchor_y.min(max_y);
        self.context_menu = Some(ContextMenu {
            pane,
            selected: 0,
            area: Rect::new(x, y, CONTEXT_MENU_WIDTH, height),
        });
    }

    fn handle_context_menu_key(&mut self, code: KeyCode) -> bool {
        let actions = pane_actions();
        let Some(menu) = self.context_menu.as_mut() else {
            return false;
        };
        match code {
            KeyCode::Esc => {
                self.context_menu = None;
                false
            }
            KeyCode::Up => {
                menu.selected = menu.selected.saturating_sub(1);
                false
            }
            KeyCode::Down => {
                menu.selected = (menu.selected + 1).min(actions.len().saturating_sub(1));
                false
            }
            KeyCode::Enter => {
                let pane = menu.pane;
                let selected = menu.selected;
                self.context_menu = None;
                self.execute_pane_action(pane, actions[selected])
            }
            _ => false,
        }
    }

    fn handle_context_menu_mouse(&mut self, mouse_event: MouseEvent) -> Option<bool> {
        let actions = pane_actions();
        let menu = self.context_menu.as_ref()?;
        if matches!(mouse_event.kind, MouseEventKind::Down(MouseButton::Left)) {
            if !point_in_rect(menu.area, mouse_event.column, mouse_event.row) {
                self.context_menu = None;
                return Some(false);
            }
            let item_row = mouse_event.row.saturating_sub(menu.area.y + 1) as usize;
            if item_row < actions.len() {
                let pane = menu.pane;
                self.context_menu = None;
                return Some(self.execute_pane_action(pane, actions[item_row]));
            }
            self.context_menu = None;
            return Some(false);
        }
        None
    }

    fn execute_pane_action(&mut self, pane: FocusedPane, action: PaneAction) -> bool {
        match action {
            PaneAction::HidePane => {
                let visible_count = self
                    .state
                    .all_panes()
                    .into_iter()
                    .filter(|pane_id| self.state.is_visible(*pane_id))
                    .count();
                if visible_count <= 1 {
                    self.status_message = "cannot hide the last visible pane".to_string();
                    return false;
                }
                self.state.set_visible(pane, false);
                self.status_message = format!("pane hidden: {}", pane_name(pane));
                false
            }
            PaneAction::CloseShell => {
                self.request_close_tab(pane);
                false
            }
            PaneAction::CloseApp => true,
            PaneAction::SplitHorizontal | PaneAction::SplitVertical => {
                let Some(target) = self.state.first_hidden_pane() else {
                    self.status_message = "no hidden pane available for split".to_string();
                    return false;
                };
                self.state.set_visible(target, true);
                self.state.focused = target;
                if let Err(error) = self.respawn_pane(target, "") {
                    self.status_message = format!("split failed: {error}");
                    return false;
                }
                self.status_message = format!(
                    "pane opened via {} split: {}",
                    if matches!(action, PaneAction::SplitHorizontal) {
                        "horizontal"
                    } else {
                        "vertical"
                    },
                    pane_name(target)
                );
                false
            }
            PaneAction::DuplicatePane => {
                let Some(target) = self.state.first_hidden_pane() else {
                    self.status_message = "no hidden pane available for duplicate".to_string();
                    return false;
                };
                let startup_command = self.panes.get(pane).last_command.clone();
                self.state.set_visible(target, true);
                self.state.focused = target;
                if let Err(error) = self.respawn_pane(target, startup_command.as_str()) {
                    self.status_message = format!("duplicate failed: {error}");
                    return false;
                }
                self.status_message = format!("pane duplicated to {}", pane_name(target));
                false
            }
        }
    }

    fn respawn_pane(&mut self, pane: FocusedPane, startup_command: &str) -> Result<()> {
        let session = self.panes.get_mut(pane);
        let tab_commands = session.tab_commands.clone();
        let active_tab = session.active_tab;
        let _ = session.child.kill();
        let _ = session.child.wait();
        let mut new_session = create_pane_session(
            &self.shell,
            startup_command,
            &self.cwd,
            self.output_tx.clone(),
            pane,
        )?;
        if !tab_commands.is_empty() {
            new_session.tab_commands = tab_commands;
            new_session.active_tab =
                active_tab.min(new_session.tab_commands.len().saturating_sub(1));
            new_session.last_command = new_session.tab_commands[new_session.active_tab].clone();
        }
        self.panes.set(pane, new_session);
        let _ = self.resize_pty_sessions();
        Ok(())
    }

    fn build_persisted_state(&self) -> PersistedState {
        let mut persisted = self.state.to_persisted();
        persisted.left_tabs = Some(PersistedPaneTabs {
            active: self.panes.left.active_tab,
            commands: self.panes.left.tab_commands.clone(),
        });
        persisted.right_top_tabs = Some(PersistedPaneTabs {
            active: self.panes.right_top.active_tab,
            commands: self.panes.right_top.tab_commands.clone(),
        });
        persisted.right_bottom_tabs = Some(PersistedPaneTabs {
            active: self.panes.right_bottom.active_tab,
            commands: self.panes.right_bottom.tab_commands.clone(),
        });
        persisted
    }

    fn create_new_tab(&mut self, pane: FocusedPane) -> Result<()> {
        let session = self.panes.get_mut(pane);
        session.tab_commands.push(String::new());
        session.active_tab = session.tab_commands.len().saturating_sub(1);
        self.respawn_pane(pane, "")?;
        self.status_message = format!("new tab in {}", pane_name(pane));
        Ok(())
    }

    fn switch_tab_relative(&mut self, pane: FocusedPane, delta: isize) -> Result<()> {
        let session = self.panes.get_mut(pane);
        if session.tab_commands.is_empty() {
            session.tab_commands.push(String::new());
            session.active_tab = 0;
        }
        let count = session.tab_commands.len() as isize;
        let next = (session.active_tab as isize + delta).rem_euclid(count) as usize;
        session.active_tab = next;
        let command = session.tab_commands[next].clone();
        self.respawn_pane(pane, "")?;
        self.panes.get_mut(pane).last_command = command;
        self.status_message = format!("tab {} in {}", next + 1, pane_name(pane));
        Ok(())
    }

    fn request_close_tab(&mut self, pane: FocusedPane) {
        let tab_count = self.panes.get(pane).tab_commands.len();
        if tab_count > 1 {
            self.confirm_close_tab = Some(pane);
            self.status_message = format!("confirm close tab in {}: y/n", pane_name(pane));
            return;
        }
        let _ = self.close_active_tab(pane);
    }

    fn close_active_tab(&mut self, pane: FocusedPane) -> Result<()> {
        let session = self.panes.get_mut(pane);
        if session.tab_commands.len() > 1 {
            session.tab_commands.remove(session.active_tab);
            if session.active_tab >= session.tab_commands.len() {
                session.active_tab = session.tab_commands.len().saturating_sub(1);
            }
        } else {
            session.tab_commands = vec![String::new()];
            session.active_tab = 0;
        }
        let command = session.tab_commands[session.active_tab].clone();
        self.respawn_pane(pane, "")?;
        self.panes.get_mut(pane).last_command = command;
        self.status_message = format!("tab closed in {}", pane_name(pane));
        Ok(())
    }

    fn handle_close_confirm_key(&mut self, code: KeyCode) -> bool {
        let Some(pane) = self.confirm_close_tab else {
            return false;
        };
        match code {
            KeyCode::Char('y') | KeyCode::Enter => {
                self.confirm_close_tab = None;
                if let Err(error) = self.close_active_tab(pane) {
                    self.status_message = format!("close tab failed: {error}");
                }
                false
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                self.confirm_close_tab = None;
                self.status_message = "close tab cancelled".to_string();
                false
            }
            _ => false,
        }
    }

    fn handle_tab_mouse_click(&mut self, mouse_event: MouseEvent, panes: PaneRects) -> bool {
        let pane_rects = [
            (FocusedPane::Left, panes.left),
            (FocusedPane::RightTop, panes.right_top),
            (FocusedPane::RightBottom, panes.right_bottom),
        ];
        for (pane, rect) in pane_rects {
            if !self.state.is_visible(pane) {
                continue;
            }
            if let Some(hit) = tab_hit_test(
                self.panes.get(pane),
                rect,
                mouse_event.column,
                mouse_event.row,
            ) {
                match hit {
                    TabHit::Select(index) => {
                        let current = self.panes.get(pane).active_tab;
                        if index != current {
                            let delta = if index > current { 1 } else { -1 };
                            while self.panes.get(pane).active_tab != index {
                                let _ = self.switch_tab_relative(pane, delta);
                            }
                        }
                    }
                    TabHit::Close(index) => {
                        self.panes.get_mut(pane).active_tab = index;
                        self.request_close_tab(pane);
                    }
                }
                return true;
            }
        }
        false
    }

    fn send_ctrl_c(&mut self, pane: FocusedPane) -> Result<()> {
        let session = self.panes.get_mut(pane);
        session.writer.write_all(&[3])?;
        session.writer.flush()?;
        Ok(())
    }

    fn drain_output(&mut self) {
        while let Ok(output) = self.output_rx.try_recv() {
            let session = self.panes.get_mut(output.pane);
            append_output(&mut session.lines, &mut session.partial_line, &output.text);
        }
    }

    fn shutdown_panes(&mut self) {
        for session in self.panes.sessions_mut() {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
    }

    fn resize_pty_sessions(&mut self) -> Result<()> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return Ok(());
        }
        let panes = compute_pane_rects(
            self.last_area,
            self.state.left_ratio,
            self.state.top_ratio,
            STATUS_HEIGHT,
        );
        resize_session_to_rect(&mut self.panes.left, panes.left)?;
        resize_session_to_rect(&mut self.panes.right_top, panes.right_top)?;
        resize_session_to_rect(&mut self.panes.right_bottom, panes.right_bottom)?;
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame<'_>) {
        self.last_area = frame.area();
        let panes = compute_pane_rects(
            frame.area(),
            self.state.left_ratio,
            self.state.top_ratio,
            STATUS_HEIGHT,
        );
        self.render_pane(
            frame,
            panes.left,
            FocusedPane::Left,
            TITLE_LEFT,
            matches!(self.state.focused, FocusedPane::Left),
            self.panes.get(FocusedPane::Left),
        );
        self.render_pane(
            frame,
            panes.right_top,
            FocusedPane::RightTop,
            TITLE_RIGHT_TOP,
            matches!(self.state.focused, FocusedPane::RightTop),
            self.panes.get(FocusedPane::RightTop),
        );
        self.render_pane(
            frame,
            panes.right_bottom,
            FocusedPane::RightBottom,
            TITLE_RIGHT_BOTTOM,
            matches!(self.state.focused, FocusedPane::RightBottom),
            self.panes.get(FocusedPane::RightBottom),
        );
        self.render_status(frame, panes);
        self.render_context_menu(frame);
    }

    fn render_pane(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        pane: FocusedPane,
        title: &str,
        focused: bool,
        session: &PaneSession,
    ) {
        if !self.state.is_visible(pane) {
            let block = Block::default()
                .title(format!("{} [hidden]", title))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray));
            let inner = block.inner(area);
            frame.render_widget(block, area);
            frame.render_widget(
                Paragraph::new("hidden (open menu with 'm' on focused pane to split/duplicate)"),
                inner,
            );
            return;
        }
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        };
        let pane_title = if focused && self.is_command_mode {
            format!("{} [command] | cmd:{}", title, session.last_command)
        } else {
            format!("{} | cmd:{}", title, session.last_command)
        };
        let block = Block::default()
            .title(pane_title)
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut content_lines = match pane {
            FocusedPane::Left => build_explorer_lines(
                &self.state.explorer_root,
                MAX_EXPLORER_ITEMS,
                self.explorer_selected,
            ),
            FocusedPane::RightTop | FocusedPane::RightBottom => {
                let mut lines = session.lines.iter().cloned().collect::<Vec<String>>();
                if !session.partial_line.is_empty() {
                    lines.push(session.partial_line.clone());
                }
                lines
            }
        };
        if focused && self.is_command_mode {
            content_lines.push(format!("> {}", session.input_buffer));
        }
        let tabs_line = render_tabs_line(session);
        content_lines.insert(0, tabs_line);
        if self.state.compact_mode {
            content_lines = compact_lines(content_lines, COMPACT_MAX_VISIBLE_LINES);
        }
        let body = Paragraph::new(content_lines.join("\n")).wrap(Wrap { trim: false });
        frame.render_widget(body, inner);
    }

    fn render_status(&self, frame: &mut Frame<'_>, panes: PaneRects) {
        let focused_pane = self.panes.get(self.state.focused);
        let mode = if self.is_command_mode {
            "MODE:COMMAND"
        } else {
            "MODE:NORMAL"
        };
        let text = format!(
            "{} | {} | compact:{} | left {:.2} | top {:.2} | root:{} | left:{} | top:{} | bottom:{} | focused:{} | {}",
            STATUS_TEXT,
            mode,
            self.state.compact_mode,
            self.state.left_ratio,
            self.state.top_ratio,
            self.state.explorer_root.display(),
            self.panes.left.last_command,
            self.panes.right_top.last_command,
            self.panes.right_bottom.last_command,
            focused_pane.last_command,
            self.status_message
        );
        let status = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(status, panes.status);
    }

    fn render_context_menu(&self, frame: &mut Frame<'_>) {
        let Some(menu) = &self.context_menu else {
            return;
        };
        let block = Block::default()
            .title(format!("Pane Actions ({})", pane_name(menu.pane)))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(menu.area);
        frame.render_widget(block, menu.area);
        let mut lines = Vec::with_capacity(pane_actions().len());
        for (index, action) in pane_actions().iter().enumerate() {
            let marker = if index == menu.selected { ">" } else { " " };
            lines.push(format!("{} {}", marker, pane_action_label(*action)));
        }
        frame.render_widget(Paragraph::new(lines.join("\n")), inner);
    }
}

fn pane_actions() -> [PaneAction; 6] {
    [
        PaneAction::HidePane,
        PaneAction::CloseShell,
        PaneAction::CloseApp,
        PaneAction::SplitHorizontal,
        PaneAction::SplitVertical,
        PaneAction::DuplicatePane,
    ]
}

fn pane_action_label(action: PaneAction) -> &'static str {
    match action {
        PaneAction::HidePane => "Hide pane",
        PaneAction::CloseShell => "Close shell",
        PaneAction::CloseApp => "Close app",
        PaneAction::SplitHorizontal => "Split horizontal",
        PaneAction::SplitVertical => "Split vertical",
        PaneAction::DuplicatePane => "Duplicate pane",
    }
}

fn pane_name(pane: FocusedPane) -> &'static str {
    match pane {
        FocusedPane::Left => "left",
        FocusedPane::RightTop => "right-top",
        FocusedPane::RightBottom => "right-bottom",
    }
}

enum TabHit {
    Select(usize),
    Close(usize),
}

fn pane_for_title_hit(
    column: u16,
    row: u16,
    panes: PaneRects,
    state: &AppState,
) -> Option<FocusedPane> {
    if state.show_left && row == panes.left.y && point_in_rect(panes.left, column, row) {
        return Some(FocusedPane::Left);
    }
    if state.show_right_top
        && row == panes.right_top.y
        && point_in_rect(panes.right_top, column, row)
    {
        return Some(FocusedPane::RightTop);
    }
    if state.show_right_bottom
        && row == panes.right_bottom.y
        && point_in_rect(panes.right_bottom, column, row)
    {
        return Some(FocusedPane::RightBottom);
    }
    None
}

fn pane_for_point(
    column: u16,
    row: u16,
    panes: PaneRects,
    state: &AppState,
) -> Option<FocusedPane> {
    if state.show_left && point_in_rect(panes.left, column, row) {
        return Some(FocusedPane::Left);
    }
    if state.show_right_top && point_in_rect(panes.right_top, column, row) {
        return Some(FocusedPane::RightTop);
    }
    if state.show_right_bottom && point_in_rect(panes.right_bottom, column, row) {
        return Some(FocusedPane::RightBottom);
    }
    None
}

fn point_in_rect(rect: Rect, column: u16, row: u16) -> bool {
    column >= rect.x
        && column < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}

fn compact_lines(lines: Vec<String>, max_visible_lines: usize) -> Vec<String> {
    if lines.len() <= max_visible_lines || max_visible_lines <= 1 {
        return lines;
    }
    let tabs_line = lines.first().cloned().unwrap_or_default();
    let keep_tail = max_visible_lines.saturating_sub(1);
    let mut result = vec![tabs_line];
    result.extend(
        lines
            .into_iter()
            .skip(1)
            .rev()
            .take(keep_tail)
            .collect::<Vec<_>>()
            .into_iter()
            .rev(),
    );
    result
}

fn render_tabs_line(session: &PaneSession) -> String {
    let mut line = String::new();
    for (index, _) in session.tab_commands.iter().enumerate() {
        let active_marker = if index == session.active_tab {
            "*"
        } else {
            " "
        };
        line.push_str(&format!("[{}{}×] ", active_marker, index + 1));
    }
    if line.is_empty() {
        "[*1×]".to_string()
    } else {
        line.trim_end().to_string()
    }
}

fn tab_hit_test(session: &PaneSession, area: Rect, column: u16, row: u16) -> Option<TabHit> {
    if area.width < 3 || area.height < 3 {
        return None;
    }
    let target_row = area.y.saturating_add(1);
    if row != target_row {
        return None;
    }
    let mut x = area.x.saturating_add(1);
    for (index, _) in session.tab_commands.iter().enumerate() {
        let label = format!(
            "[{}{}×] ",
            if index == session.active_tab {
                "*"
            } else {
                " "
            },
            index + 1
        );
        let width = label.chars().count() as u16;
        let end = x.saturating_add(width.saturating_sub(1));
        if column >= x && column <= end {
            let close_x = end.saturating_sub(2);
            if column == close_x {
                return Some(TabHit::Close(index));
            }
            return Some(TabHit::Select(index));
        }
        x = x.saturating_add(width);
    }
    None
}

fn resolve_explorer_target(root: &Path, input: &str) -> PathBuf {
    let candidate = Path::new(input);
    if candidate.is_absolute() {
        return candidate.to_path_buf();
    }
    root.join(candidate)
}

fn next_selection_index(current: usize, item_count: usize, delta: isize) -> usize {
    if item_count == 0 {
        return 0;
    }
    let max_index = item_count.saturating_sub(1) as isize;
    (current as isize + delta).clamp(0, max_index) as usize
}

fn build_explorer_items(root: &Path, max_items: usize) -> Vec<ExplorerItem> {
    let entries_result = fs::read_dir(root);
    let Ok(entries) = entries_result else {
        return Vec::new();
    };
    let mut items = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            Some(ExplorerItem {
                is_dir: file_type.is_dir(),
                name,
                path: entry.path(),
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

fn build_explorer_lines(root: &Path, max_items: usize, selected: usize) -> Vec<String> {
    let mut lines = vec![format!("root: {}", root.display())];
    let entries_result = fs::read_dir(root);
    let Ok(entries) = entries_result else {
        lines.push("unable to read directory".to_string());
        return lines;
    };
    let mut items = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            Some((file_type.is_dir(), name))
        })
        .collect::<Vec<(bool, String)>>();
    items.sort_by(|(left_is_dir, left_name), (right_is_dir, right_name)| {
        right_is_dir
            .cmp(left_is_dir)
            .then_with(|| left_name.to_lowercase().cmp(&right_name.to_lowercase()))
    });
    for (index, (is_dir, name)) in items.iter().take(max_items).enumerate() {
        let marker = if index == selected { ">" } else { " " };
        if *is_dir {
            lines.push(format!("{marker} [D] {name}/"));
        } else {
            lines.push(format!("{marker} [F] {name}"));
        }
    }
    if items.len() > max_items {
        lines.push(format!("... {} more", items.len() - max_items));
    }
    lines
}

fn resolve_shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| DEFAULT_SHELL.to_string())
}

fn create_pane_session(
    shell: &str,
    startup_command: &str,
    cwd: &Path,
    output_tx: Sender<PaneOutput>,
    pane: FocusedPane,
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
            let stripped = strip_ansi_escapes::strip(&bytes[..read_size]);
            let text = String::from_utf8_lossy(&stripped).to_string();
            if output_tx.send(PaneOutput { pane, text }).is_err() {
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
        lines: VecDeque::new(),
        partial_line: String::new(),
        input_buffer: String::new(),
        last_command: startup_command.to_string(),
        tab_commands: vec![startup_command.to_string()],
        active_tab: 0,
    })
}

fn resize_session_to_rect(session: &mut PaneSession, pane_rect: Rect) -> Result<()> {
    let cols = pane_rect.width.saturating_sub(2).max(MIN_PTY_COLS);
    let rows = pane_rect.height.saturating_sub(2).max(MIN_PTY_ROWS);
    session.master.resize(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    Ok(())
}

fn identify_drag_target(column: u16, row: u16, panes: PaneRects) -> Option<DragTarget> {
    let vertical_split_x = panes.left.x + panes.left.width;
    let horizontal_split_y = panes.right_top.y + panes.right_top.height;
    let content_bottom = panes.status.y;
    let in_content = row >= panes.left.y && row < content_bottom;
    if in_content && column.abs_diff(vertical_split_x) <= 1 {
        return Some(DragTarget::VerticalSplit);
    }
    let in_right =
        column >= panes.right_top.x && column < panes.right_top.x + panes.right_top.width;
    if in_right && row.abs_diff(horizontal_split_y) <= 1 {
        return Some(DragTarget::HorizontalSplit);
    }
    None
}

fn split_resize_delta(code: KeyCode, modifiers: KeyModifiers) -> Option<(f32, f32)> {
    if !modifiers.contains(KeyModifiers::CONTROL) {
        return None;
    }
    match code {
        KeyCode::Char('h') => Some((-SPLIT_STEP, 0.0)),
        KeyCode::Char('l') => Some((SPLIT_STEP, 0.0)),
        KeyCode::Char('j') => Some((0.0, SPLIT_STEP)),
        KeyCode::Char('k') => Some((0.0, -SPLIT_STEP)),
        _ => None,
    }
}

fn write_line_to_pane(session: &mut PaneSession, line: &str) -> Result<()> {
    session.writer.write_all(line.as_bytes())?;
    session.writer.write_all(b"\n")?;
    session.writer.flush()?;
    session.last_command = line.to_string();
    if session.active_tab >= session.tab_commands.len() {
        session.tab_commands.push(line.to_string());
        session.active_tab = session.tab_commands.len().saturating_sub(1);
    } else {
        session.tab_commands[session.active_tab] = line.to_string();
    }
    Ok(())
}

fn apply_persisted_tabs(session: &mut PaneSession, persisted_tabs: Option<&PersistedPaneTabs>) {
    let Some(persisted_tabs) = persisted_tabs else {
        if session.tab_commands.is_empty() {
            session.tab_commands.push(String::new());
        }
        session.active_tab = 0;
        return;
    };
    if persisted_tabs.commands.is_empty() {
        session.tab_commands = vec![String::new()];
        session.active_tab = 0;
        return;
    }
    session.tab_commands = persisted_tabs.commands.clone();
    session.active_tab = persisted_tabs
        .active
        .min(session.tab_commands.len().saturating_sub(1));
    session.last_command = session.tab_commands[session.active_tab].clone();
}

fn resolve_startup_command(
    persisted_tabs: Option<&PersistedPaneTabs>,
    default_command: &str,
) -> String {
    let Some(persisted_tabs) = persisted_tabs else {
        return default_command.to_string();
    };
    if persisted_tabs.commands.is_empty() {
        return default_command.to_string();
    }
    let active = persisted_tabs
        .active
        .min(persisted_tabs.commands.len().saturating_sub(1));
    persisted_tabs.commands[active].clone()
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

fn read_persisted_state(path: &Path) -> Option<PersistedState> {
    let file_content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedState>(&file_content).ok()
}

fn write_persisted_state(path: &Path, state: &PersistedState) -> Result<()> {
    let json = serde_json::to_string_pretty(state)?;
    fs::write(path, json)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_state_missing() {
        let missing = PathBuf::from(MISSING_STATE_TEST_FILE);
        assert!(read_persisted_state(&missing).is_none());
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
    fn identifies_vertical_drag_target() {
        let area = Rect::new(0, 0, 120, 40);
        let panes = compute_pane_rects(
            area,
            crate::layout::DEFAULT_LEFT_RATIO,
            crate::layout::DEFAULT_TOP_RATIO,
            STATUS_HEIGHT,
        );
        let result = identify_drag_target(panes.left.x + panes.left.width, panes.left.y + 1, panes);
        assert!(matches!(result, Some(DragTarget::VerticalSplit)));
    }

    #[test]
    fn resolves_explorer_target_for_relative_path() {
        let root = Path::new(".vimai-temp");
        let target = resolve_explorer_target(root, "abc");
        assert_eq!(target, PathBuf::from(".vimai-temp/abc"));
    }

    #[test]
    fn explorer_lines_include_directory_and_file() {
        let root = PathBuf::from(".vimai-temp/explorer-lines-test");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).expect("create test directory");
        fs::write(root.join("file.txt"), "ok").expect("create test file");
        let lines = build_explorer_lines(&root, MAX_EXPLORER_ITEMS, 0);
        assert!(lines.iter().any(|line| line.contains("[D] sub/")));
        assert!(lines.iter().any(|line| line.contains("[F] file.txt")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn explorer_lines_highlight_selected_item() {
        let root = PathBuf::from(".vimai-temp/explorer-select-test");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).expect("create test directory");
        fs::write(root.join("file.txt"), "ok").expect("create test file");
        let lines = build_explorer_lines(&root, MAX_EXPLORER_ITEMS, 1);
        assert!(lines.iter().filter(|line| line.starts_with('>')).count() == 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn selection_index_clamps_within_bounds() {
        assert_eq!(next_selection_index(0, 0, 1), 0);
        assert_eq!(next_selection_index(0, 3, -1), 0);
        assert_eq!(next_selection_index(2, 3, 1), 2);
        assert_eq!(next_selection_index(1, 3, -1), 0);
        assert_eq!(next_selection_index(1, 3, 1), 2);
    }

    #[test]
    fn pane_action_labels_are_stable() {
        assert_eq!(pane_action_label(PaneAction::HidePane), "Hide pane");
        assert_eq!(pane_action_label(PaneAction::CloseShell), "Close shell");
        assert_eq!(pane_action_label(PaneAction::CloseApp), "Close app");
    }

    #[test]
    fn compact_lines_keep_tabs_and_tail() {
        let lines = vec![
            "tabs".to_string(),
            "1".to_string(),
            "2".to_string(),
            "3".to_string(),
            "4".to_string(),
        ];
        let compacted = compact_lines(lines, 3);
        assert_eq!(compacted, vec!["tabs", "3", "4"]);
    }

    #[test]
    fn startup_command_uses_default_without_tabs() {
        assert_eq!(resolve_startup_command(None, "tree"), "tree");
    }

    #[test]
    fn startup_command_uses_active_persisted_tab() {
        let tabs = PersistedPaneTabs {
            active: 1,
            commands: vec!["tree".to_string(), "nvim".to_string()],
        };
        assert_eq!(resolve_startup_command(Some(&tabs), "tree"), "nvim");
    }

    #[test]
    fn startup_command_clamps_active_index() {
        let tabs = PersistedPaneTabs {
            active: 9,
            commands: vec!["a".to_string(), "b".to_string()],
        };
        assert_eq!(resolve_startup_command(Some(&tabs), "tree"), "b");
    }

    #[test]
    fn resolves_explorer_target_for_absolute_path() {
        let root = Path::new(".vimai-temp");
        let target = resolve_explorer_target(root, "/tmp/test");
        assert_eq!(target, PathBuf::from("/tmp/test"));
    }

    #[test]
    fn compact_lines_returns_original_when_limit_small() {
        let lines = vec!["tabs".to_string(), "1".to_string(), "2".to_string()];
        assert_eq!(compact_lines(lines.clone(), 1), lines);
    }

    #[test]
    fn identifies_horizontal_drag_target() {
        let area = Rect::new(0, 0, 120, 40);
        let panes = compute_pane_rects(
            area,
            crate::layout::DEFAULT_LEFT_RATIO,
            crate::layout::DEFAULT_TOP_RATIO,
            STATUS_HEIGHT,
        );
        let result = identify_drag_target(
            panes.right_top.x + 5,
            panes.right_top.y + panes.right_top.height,
            panes,
        );
        assert!(matches!(result, Some(DragTarget::HorizontalSplit)));
    }

    #[test]
    fn split_resize_shortcuts_are_ctrl_hjkl_only() {
        assert_eq!(
            split_resize_delta(KeyCode::Char('h'), KeyModifiers::CONTROL),
            Some((-SPLIT_STEP, 0.0))
        );
        assert_eq!(
            split_resize_delta(KeyCode::Char('j'), KeyModifiers::CONTROL),
            Some((0.0, SPLIT_STEP))
        );
        assert_eq!(
            split_resize_delta(KeyCode::Char('k'), KeyModifiers::CONTROL),
            Some((0.0, -SPLIT_STEP))
        );
        assert_eq!(
            split_resize_delta(KeyCode::Char('l'), KeyModifiers::CONTROL),
            Some((SPLIT_STEP, 0.0))
        );
        assert_eq!(
            split_resize_delta(KeyCode::Char('j'), KeyModifiers::empty()),
            None
        );
    }

    #[test]
    fn point_in_rect_checks_bounds() {
        let rect = Rect::new(10, 5, 4, 3);
        assert!(point_in_rect(rect, 10, 5));
        assert!(point_in_rect(rect, 13, 7));
        assert!(!point_in_rect(rect, 14, 7));
        assert!(!point_in_rect(rect, 13, 8));
    }

    #[test]
    fn pane_name_values_are_stable() {
        assert_eq!(pane_name(FocusedPane::Left), "left");
        assert_eq!(pane_name(FocusedPane::RightTop), "right-top");
        assert_eq!(pane_name(FocusedPane::RightBottom), "right-bottom");
    }

    #[test]
    fn pane_actions_contains_expected_actions() {
        let actions = pane_actions();
        assert_eq!(actions.len(), 6);
        assert!(matches!(actions[0], PaneAction::HidePane));
        assert!(matches!(actions[5], PaneAction::DuplicatePane));
    }

    #[test]
    fn pane_title_hit_respects_visibility() {
        let area = Rect::new(0, 0, 120, 40);
        let panes = compute_pane_rects(
            area,
            crate::layout::DEFAULT_LEFT_RATIO,
            crate::layout::DEFAULT_TOP_RATIO,
            STATUS_HEIGHT,
        );
        let mut state = AppState::new(PersistedState::default(), Path::new("."));
        state.show_left = false;
        let hit_left = pane_for_title_hit(panes.left.x + 1, panes.left.y, panes, &state);
        assert!(hit_left.is_none());
        let hit_right = pane_for_title_hit(panes.right_top.x + 1, panes.right_top.y, panes, &state);
        assert!(matches!(hit_right, Some(FocusedPane::RightTop)));
    }

    #[test]
    fn pane_point_hit_uses_whole_pane_rect() {
        let area = Rect::new(0, 0, 120, 40);
        let panes = compute_pane_rects(
            area,
            crate::layout::DEFAULT_LEFT_RATIO,
            crate::layout::DEFAULT_TOP_RATIO,
            STATUS_HEIGHT,
        );
        let state = AppState::new(PersistedState::default(), Path::new("."));
        let hit_left = pane_for_point(panes.left.x + 1, panes.left.y + 2, panes, &state);
        assert!(matches!(hit_left, Some(FocusedPane::Left)));
        let hit_right_bottom = pane_for_point(
            panes.right_bottom.x + 1,
            panes.right_bottom.y + 1,
            panes,
            &state,
        );
        assert!(matches!(hit_right_bottom, Some(FocusedPane::RightBottom)));
    }

    #[test]
    fn explorer_lines_shows_overflow_count() {
        let root = PathBuf::from(".vimai-temp/explorer-overflow-test");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create root");
        for index in 0..3 {
            let file = root.join(format!("f{index}.txt"));
            fs::write(file, "ok").expect("create file");
        }
        let lines = build_explorer_lines(&root, 2, 0);
        assert!(lines.iter().any(|line| line.starts_with("... 1 more")));
        let _ = fs::remove_dir_all(&root);
    }
}
