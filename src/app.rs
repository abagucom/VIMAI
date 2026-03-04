use std::{
    collections::{BTreeMap, VecDeque},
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
    widgets::{Block, Borders, Clear, Paragraph},
};

use crate::{
    layout::{
        collect_leaf_ids, collect_split_boundaries, compute_layout_rects, remove_leaf,
        set_split_ratio_by_index, split_leaf, LayoutNode, SplitBoundary, SplitDirection,
    },
    state::{AppState, PaneId, PersistedState, STATE_FILE_NAME, STATUS_HEIGHT},
};

pub const POLL_TIMEOUT_MS: u64 = 100;
pub const STATUS_TEXT: &str =
    "Alt+Shift+V split-v | Alt+Shift+H split-h | Alt+Shift+N/P focus next/prev | Alt+Shift+W close | Alt+Shift+I interrupt | Alt+Shift+M menu | Alt+Shift+Z compact | Alt+Shift+R reset | Alt+Shift+? help | Alt+Shift+Q quit | drag resize";
pub const DEFAULT_LEFT_COMMAND: &str = "tree";
pub const DEFAULT_RIGHT_TOP_COMMAND: &str = "nvim";
pub const DEFAULT_RIGHT_BOTTOM_COMMAND: &str = "";
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 250;
pub const MIN_PTY_COLS: u16 = 20;
pub const MIN_PTY_ROWS: u16 = 5;
pub const CONTEXT_MENU_WIDTH: u16 = 26;
pub const COMMAND_NAME_LEN: usize = 4;
pub const COMPACT_MAX_VISIBLE_LINES: usize = 8;
pub const MAX_EXPLORER_ITEMS: usize = 200;
pub const HELP_POPUP_WIDTH: u16 = 72;
pub const HELP_POPUP_HEIGHT: u16 = 14;

struct ResizeDrag {
    split_index: usize,
    direction: SplitDirection,
    container: Rect,
}

pub struct App {
    pub state: AppState,
    state_path: PathBuf,
    cwd: PathBuf,
    shell: String,
    layout: LayoutNode,
    panes: BTreeMap<PaneId, PaneSession>,
    output_tx: Sender<PaneOutput>,
    output_rx: Receiver<PaneOutput>,
    is_command_mode: bool,
    last_area: Rect,
    status_message: String,
    drag_resize: Option<ResizeDrag>,
    show_shortcuts_help: bool,
    explorer_selected: usize,
    context_menu: Option<ContextMenu>,
}

#[derive(Clone)]
struct ExplorerItem {
    is_dir: bool,
    name: String,
    path: PathBuf,
}

#[derive(Clone, Copy)]
enum MenuAction {
    SplitHorizontal,
    SplitVertical,
    ClosePane,
    CloseApp,
}

struct ContextMenu {
    pane_id: PaneId,
    selected: usize,
    area: Rect,
}

pub struct PaneOutput {
    pane_id: PaneId,
    text: String,
}

struct PaneSession {
    pane_id: PaneId,
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    lines: VecDeque<String>,
    partial_line: String,
    input_buffer: String,
    last_command: String,
}

impl App {
    pub fn new(cwd: &Path) -> Result<Self> {
        let state_path = cwd.join(STATE_FILE_NAME);
        let persisted = read_persisted_state(&state_path).unwrap_or_default();
        let mut state = AppState::new(persisted.clone(), cwd);
        let mut next_id = state.next_pane_id.max(4);
        let (output_tx, output_rx) = mpsc::channel::<PaneOutput>();
        let shell = resolve_shell();

        let mut layout = persisted.layout.unwrap_or_else(default_layout_tree);
        let mut pane_ids = Vec::new();
        collect_leaf_ids(&layout, &mut pane_ids);
        if pane_ids.is_empty() {
            pane_ids = vec![1];
        }
        if !pane_ids.contains(&1) {
            layout = default_layout_tree();
            pane_ids.clear();
            collect_leaf_ids(&layout, &mut pane_ids);
            self_heal_state_for_default_layout(&mut state, &mut next_id);
        }

        let mut panes = BTreeMap::new();
        for pane_id in pane_ids.iter().copied() {
            next_id = next_id.max(pane_id.saturating_add(1));
            let startup = default_command_for_pane(pane_id);
            let session = create_pane_session(pane_id, &shell, startup, cwd, output_tx.clone())?;
            panes.insert(pane_id, session);
        }

        if !panes.contains_key(&state.focused) {
            state.focused = panes.keys().next().copied().unwrap_or(1);
        }
        state.next_pane_id = next_id;

        Ok(Self {
            state,
            state_path,
            cwd: cwd.to_path_buf(),
            shell,
            layout,
            panes,
            output_tx,
            output_rx,
            is_command_mode: false,
            last_area: Rect::new(0, 0, 0, 0),
            status_message: "ready".to_string(),
            drag_resize: None,
            show_shortcuts_help: false,
            explorer_selected: 0,
            context_menu: None,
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
                if mouse_event.modifiers.contains(KeyModifiers::SHIFT) {
                    return false;
                }
                if let Some(quit) = self.handle_context_menu_mouse(mouse_event) {
                    return quit;
                }
                self.handle_mouse_event(mouse_event);
                false
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if self.show_shortcuts_help {
                    if matches!(key.code, KeyCode::Esc)
                        || is_alt_shift_help(key.code, key.modifiers)
                    {
                        self.show_shortcuts_help = false;
                    }
                    return false;
                }
                if self.context_menu.is_some() {
                    return self.handle_context_menu_key(key.code);
                }
                if self.is_command_mode {
                    return self.handle_command_input(key.code);
                }
                self.handle_normal_key(key.code, key.modifiers)
            }
            _ => false,
        }
    }

    fn handle_normal_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if is_alt_shift_help(code, modifiers) {
            self.show_shortcuts_help = !self.show_shortcuts_help;
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'v') {
            self.split_focused(SplitDirection::Vertical);
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'h') {
            self.split_focused(SplitDirection::Horizontal);
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'n') {
            self.cycle_focus();
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'p') {
            self.cycle_focus_previous();
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'w') {
            self.close_focused_pane();
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'i') {
            let _ = self.send_ctrl_c(self.state.focused);
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'm') {
            self.open_context_menu(
                self.state.focused,
                self.last_area.x + 1,
                self.last_area.y + 1,
            );
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'z') {
            self.state.toggle_compact_mode();
            self.status_message = if self.state.compact_mode {
                "compact mode enabled".to_string()
            } else {
                "compact mode disabled".to_string()
            };
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'r') {
            if let Err(error) = self.reset_layout() {
                self.status_message = format!("reset failed: {error}");
            }
            return false;
        }
        if is_alt_shift_char(code, modifiers, 'q') {
            return true;
        }
        if is_alt_shift_command(code, modifiers) {
            self.is_command_mode = true;
            if let Some(session) = self.panes.get_mut(&self.state.focused) {
                session.input_buffer.clear();
            }
            return false;
        }

        if self.is_tree_explorer_mode(self.state.focused) {
            match code {
                KeyCode::Char('j') => {
                    self.move_explorer_selection(1);
                    return false;
                }
                KeyCode::Char('k') => {
                    self.move_explorer_selection(-1);
                    return false;
                }
                KeyCode::Enter => {
                    self.open_selected_explorer_item();
                    return false;
                }
                _ => {}
            }
        }

        match code {
            _ => false,
        }
    }

    fn handle_mouse_event(&mut self, mouse_event: MouseEvent) {
        match mouse_event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(boundary) = self.split_boundary_at(mouse_event.column, mouse_event.row)
                {
                    self.drag_resize = Some(ResizeDrag {
                        split_index: boundary.index,
                        direction: boundary.direction,
                        container: boundary.container,
                    });
                    return;
                }
                if let Some(pane_id) = self.pane_at(mouse_event.column, mouse_event.row) {
                    self.state.focused = pane_id;
                    if self.is_tree_explorer_mode(pane_id) {
                        self.handle_tree_click(mouse_event.column, mouse_event.row);
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(drag) = &self.drag_resize {
                    let ratio = match drag.direction {
                        SplitDirection::Vertical => {
                            if drag.container.width == 0 {
                                return;
                            }
                            (mouse_event.column.saturating_sub(drag.container.x) as f32)
                                / (drag.container.width as f32)
                        }
                        SplitDirection::Horizontal => {
                            if drag.container.height == 0 {
                                return;
                            }
                            (mouse_event.row.saturating_sub(drag.container.y) as f32)
                                / (drag.container.height as f32)
                        }
                    };
                    if set_split_ratio_by_index(&mut self.layout, drag.split_index, ratio) {
                        let _ = self.resize_pty_sessions();
                    }
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag_resize = None;
            }
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(pane_id) = self.pane_at(mouse_event.column, mouse_event.row) {
                    self.state.focused = pane_id;
                    self.open_context_menu(pane_id, mouse_event.column, mouse_event.row);
                }
            }
            _ => {}
        }
    }

    fn is_tree_explorer_mode(&self, pane_id: PaneId) -> bool {
        if pane_id != 1 {
            return false;
        }
        let Some(session) = self.panes.get(&pane_id) else {
            return false;
        };
        session.last_command.trim().starts_with("tree")
    }

    fn move_explorer_selection(&mut self, delta: isize) {
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        if items.is_empty() {
            self.explorer_selected = 0;
            return;
        }
        let max_index = items.len().saturating_sub(1) as isize;
        self.explorer_selected =
            (self.explorer_selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_selected_explorer_item(&mut self) {
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        if items.is_empty() {
            self.status_message = "explorer empty".to_string();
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
        let quoted_path = shell_quote(item.path.to_string_lossy().as_ref());
        if let Some(session) = self.panes.get_mut(&1) {
            let open_command = format!("nvim -p {quoted_path}");
            if let Err(error) = write_line_to_pane(session, &open_command) {
                self.status_message = format!("open failed: {error}");
                return;
            }
            self.status_message = format!("opened in nvim tab: {}", item.name);
        }
    }

    fn handle_tree_click(&mut self, column: u16, row: u16) {
        let content = content_area(self.last_area);
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        let Some((_, rect)) = rects.into_iter().find(|(pane_id, _)| *pane_id == 1) else {
            return;
        };
        let inner_top = rect.y.saturating_add(1);
        let inner_left = rect.x.saturating_add(1);
        if row <= inner_top || column < inner_left {
            return;
        }
        let item_row = row.saturating_sub(inner_top + 1) as usize;
        let items = build_explorer_items(&self.state.explorer_root, MAX_EXPLORER_ITEMS);
        if item_row >= items.len() {
            return;
        }
        self.explorer_selected = item_row;
        self.open_selected_explorer_item();
    }

    fn handle_command_input(&mut self, code: KeyCode) -> bool {
        let Some(session) = self.panes.get_mut(&self.state.focused) else {
            self.is_command_mode = false;
            return false;
        };
        match code {
            KeyCode::Esc => {
                self.is_command_mode = false;
                false
            }
            KeyCode::Backspace => {
                session.input_buffer.pop();
                false
            }
            KeyCode::Enter => {
                self.is_command_mode = false;
                let command = session.input_buffer.clone();
                session.input_buffer.clear();
                if let Some(app_cmd) = command.strip_prefix('!') {
                    return self.execute_app_command(app_cmd);
                }
                if let Err(error) = write_line_to_pane(session, command.trim()) {
                    self.status_message = format!("command failed: {error}");
                }
                false
            }
            KeyCode::Char(character) => {
                session.input_buffer.push(character);
                false
            }
            _ => false,
        }
    }

    fn execute_app_command(&mut self, app_command: &str) -> bool {
        let command = app_command.trim();
        match command {
            "q" | "quit" => true,
            "split-h" => {
                self.split_focused(SplitDirection::Horizontal);
                false
            }
            "split-v" => {
                self.split_focused(SplitDirection::Vertical);
                false
            }
            "close" => {
                self.close_focused_pane();
                false
            }
            "compact" => {
                self.state.toggle_compact_mode();
                false
            }
            "reset" => {
                if let Err(error) = self.reset_layout() {
                    self.status_message = format!("reset failed: {error}");
                }
                false
            }
            "help" => {
                self.status_message =
                    "!split-h | !split-v | !close | !compact | !reset | !quit".to_string();
                false
            }
            _ => {
                self.status_message = format!("unknown app command: {command}");
                false
            }
        }
    }

    fn split_focused(&mut self, direction: SplitDirection) {
        let target = self.state.focused;
        if !self.panes.contains_key(&target) {
            self.status_message = "focused pane not found".to_string();
            return;
        }
        let new_pane_id = self.allocate_pane_id();
        if !split_leaf(&mut self.layout, target, new_pane_id, direction) {
            self.status_message = "split failed: target leaf not found".to_string();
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
                self.status_message = format!("split created pane {new_pane_id}");
                let _ = self.resize_pty_sessions();
            }
            Err(error) => {
                self.status_message = format!("split failed: {error}");
            }
        }
    }

    fn close_focused_pane(&mut self) {
        let mut ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut ids);
        if ids.len() <= 1 {
            self.status_message = "cannot close last pane".to_string();
            return;
        }

        let target = self.state.focused;
        if !remove_leaf(&mut self.layout, target) {
            self.status_message = "close failed: pane not found".to_string();
            return;
        }

        if let Some(mut session) = self.panes.remove(&target) {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        let mut remaining = Vec::new();
        collect_leaf_ids(&self.layout, &mut remaining);
        if let Some(next) = remaining.first().copied() {
            self.state.focused = next;
        }
        self.status_message = format!("pane closed: {target}");
        let _ = self.resize_pty_sessions();
    }

    fn allocate_pane_id(&mut self) -> PaneId {
        let pane_id = self.state.next_pane_id.max(1);
        self.state.next_pane_id = pane_id.saturating_add(1);
        pane_id
    }

    fn reset_layout(&mut self) -> Result<()> {
        let mut old_panes = std::mem::take(&mut self.panes);
        for session in old_panes.values_mut() {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        self.layout = default_layout_tree();
        self.state.focused = 1;
        self.state.next_pane_id = 4;

        let mut panes = BTreeMap::new();
        for pane_id in [1, 2, 3] {
            let startup = default_command_for_pane(pane_id);
            let session = create_pane_session(
                pane_id,
                &self.shell,
                startup,
                &self.cwd,
                self.output_tx.clone(),
            )?;
            panes.insert(pane_id, session);
        }
        self.panes = panes;
        self.status_message = "layout reset to default".to_string();
        let _ = self.resize_pty_sessions();
        Ok(())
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
    }

    fn pane_at(&self, column: u16, row: u16) -> Option<PaneId> {
        let content = content_area(self.last_area);
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        rects
            .into_iter()
            .find(|(_, rect)| point_in_rect(*rect, column, row))
            .map(|(pane_id, _)| pane_id)
    }

    fn split_boundary_at(&self, column: u16, row: u16) -> Option<SplitBoundary> {
        let mut boundaries = Vec::new();
        collect_split_boundaries(&self.layout, content_area(self.last_area), &mut boundaries);
        boundaries
            .into_iter()
            .find(|boundary| point_in_rect(boundary.area, column, row))
    }

    fn open_context_menu(&mut self, pane_id: PaneId, anchor_x: u16, anchor_y: u16) {
        let actions = pane_actions();
        let height = actions.len() as u16 + 2;
        let max_x = self.last_area.width.saturating_sub(CONTEXT_MENU_WIDTH);
        let max_y = self.last_area.height.saturating_sub(height);
        let x = anchor_x.min(max_x);
        let y = anchor_y.min(max_y);
        self.context_menu = Some(ContextMenu {
            pane_id,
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
                let selected = menu.selected;
                let pane_id = menu.pane_id;
                self.context_menu = None;
                self.execute_menu_action(pane_id, actions[selected])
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
                let pane_id = menu.pane_id;
                self.context_menu = None;
                return Some(self.execute_menu_action(pane_id, actions[item_row]));
            }
            self.context_menu = None;
            return Some(false);
        }
        None
    }

    fn execute_menu_action(&mut self, pane_id: PaneId, action: MenuAction) -> bool {
        self.state.focused = pane_id;
        match action {
            MenuAction::SplitHorizontal => {
                self.split_focused(SplitDirection::Horizontal);
                false
            }
            MenuAction::SplitVertical => {
                self.split_focused(SplitDirection::Vertical);
                false
            }
            MenuAction::ClosePane => {
                self.close_focused_pane();
                false
            }
            MenuAction::CloseApp => true,
        }
    }

    fn drain_output(&mut self) {
        while let Ok(output) = self.output_rx.try_recv() {
            if let Some(session) = self.panes.get_mut(&output.pane_id) {
                append_output(&mut session.lines, &mut session.partial_line, &output.text);
            }
        }
    }

    fn shutdown_panes(&mut self) {
        for session in self.panes.values_mut() {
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

        for (pane_id, rect) in rects {
            if let Some(session) = self.panes.get(&pane_id) {
                self.render_pane(frame, rect, pane_id, session);
            }
        }

        self.render_status(frame);
        self.render_context_menu(frame);
        self.render_shortcuts_help(frame);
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
        let pane_title = if focused && self.is_command_mode {
            format!(
                "P{} {} [command] | cmd:{}",
                session.pane_id,
                command_preview(&session.last_command),
                session.last_command
            )
        } else {
            format!(
                "P{} {} | cmd:{}",
                session.pane_id,
                command_preview(&session.last_command),
                session.last_command
            )
        };
        let block = Block::default()
            .title(pane_title)
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let mut lines = if self.is_tree_explorer_mode(pane_id) {
            build_explorer_lines(
                &self.state.explorer_root,
                MAX_EXPLORER_ITEMS,
                self.explorer_selected,
            )
        } else {
            let mut output = session.lines.iter().cloned().collect::<Vec<String>>();
            if !session.partial_line.is_empty() {
                output.push(session.partial_line.clone());
            }
            output
        };
        if focused && self.is_command_mode {
            lines.push(format!("> {}", session.input_buffer));
        }
        if self.state.compact_mode {
            lines = compact_lines(lines, COMPACT_MAX_VISIBLE_LINES);
        }
        let body = Paragraph::new(lines.join("\n")).wrap(Wrap { trim: false });
        frame.render_widget(body, inner);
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
        let text = format!(
            "{} | mode:{} | compact:{} | focused:P{} {} | {}",
            STATUS_TEXT,
            if self.is_command_mode {
                "COMMAND"
            } else {
                "NORMAL"
            },
            self.state.compact_mode,
            self.state.focused,
            focused_command,
            self.status_message
        );
        let widget = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(widget, status);
    }

    fn render_context_menu(&self, frame: &mut Frame<'_>) {
        let Some(menu) = &self.context_menu else {
            return;
        };
        let block = Block::default()
            .title(format!("Pane {}", menu.pane_id))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(menu.area);
        frame.render_widget(block, menu.area);
        let mut lines = Vec::with_capacity(pane_actions().len());
        for (index, action) in pane_actions().iter().enumerate() {
            let marker = if index == menu.selected { ">" } else { " " };
            lines.push(format!("{} {}", marker, menu_action_label(*action)));
        }
        frame.render_widget(Paragraph::new(lines.join("\n")), inner);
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
        let lines = [
            "Alt+Shift+V : split vertically",
            "Alt+Shift+H : split horizontally",
            "Alt+Shift+N / Alt+Shift+P : focus next / previous pane",
            "Alt+Shift+W : close focused pane",
            "Alt+Shift+I : send Ctrl+C to focused pane",
            "Alt+Shift+M : open pane actions menu",
            "Alt+Shift+Z : compact mode",
            "Alt+Shift+R : reset layout",
            "Alt+Shift+: : app command mode",
            "Alt+Shift+? : toggle this help",
            "Alt+Shift+Q : quit app",
            "Mouse: left click focus, drag split boundary resize, right click menu",
            "Tree pane: j/k move selection, Enter or click opens",
            "Reference: docs/neovim-shortcuts-reference.md",
        ];
        frame.render_widget(Paragraph::new(lines.join("\n")), inner);
    }

    fn send_ctrl_c(&mut self, pane_id: PaneId) -> Result<()> {
        let Some(session) = self.panes.get_mut(&pane_id) else {
            return Ok(());
        };
        session.writer.write_all(&[3])?;
        session.writer.flush()?;
        Ok(())
    }

    fn build_persisted_state(&self) -> PersistedState {
        self.state.to_persisted(self.layout.clone())
    }
}

fn self_heal_state_for_default_layout(state: &mut AppState, next_id: &mut PaneId) {
    state.focused = 1;
    state.next_pane_id = state.next_pane_id.max(4);
    *next_id = (*next_id).max(4);
}

fn default_layout_tree() -> LayoutNode {
    LayoutNode::Split {
        direction: SplitDirection::Vertical,
        ratio: 1.0 / 3.0,
        first: Box::new(LayoutNode::Leaf { pane_id: 1 }),
        second: Box::new(LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 2.0 / 3.0,
            first: Box::new(LayoutNode::Leaf { pane_id: 2 }),
            second: Box::new(LayoutNode::Leaf { pane_id: 3 }),
        }),
    }
}

fn default_command_for_pane(pane_id: PaneId) -> &'static str {
    match pane_id {
        1 => DEFAULT_LEFT_COMMAND,
        2 => DEFAULT_RIGHT_TOP_COMMAND,
        3 => DEFAULT_RIGHT_BOTTOM_COMMAND,
        _ => "",
    }
}

fn pane_actions() -> [MenuAction; 4] {
    [
        MenuAction::SplitHorizontal,
        MenuAction::SplitVertical,
        MenuAction::ClosePane,
        MenuAction::CloseApp,
    ]
}

fn menu_action_label(action: MenuAction) -> &'static str {
    match action {
        MenuAction::SplitHorizontal => "Split horizontal",
        MenuAction::SplitVertical => "Split vertical",
        MenuAction::ClosePane => "Close pane",
        MenuAction::CloseApp => "Close app",
    }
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

fn point_in_rect(rect: Rect, column: u16, row: u16) -> bool {
    column >= rect.x
        && column < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}

fn compact_lines(lines: Vec<String>, max_visible_lines: usize) -> Vec<String> {
    if lines.len() <= max_visible_lines || max_visible_lines == 0 {
        return lines;
    }
    let keep_from = lines.len().saturating_sub(max_visible_lines);
    lines.into_iter().skip(keep_from).collect::<Vec<String>>()
}

fn command_preview(command: &str) -> String {
    let first = command
        .split_whitespace()
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("idle");
    first.chars().take(COMMAND_NAME_LEN).collect::<String>()
}

fn is_alt_shift_char(code: KeyCode, modifiers: KeyModifiers, character: char) -> bool {
    if !modifiers.contains(KeyModifiers::ALT) || !modifiers.contains(KeyModifiers::SHIFT) {
        return false;
    }
    match code {
        KeyCode::Char(input) => input.eq_ignore_ascii_case(&character),
        _ => false,
    }
}

fn is_alt_shift_help(code: KeyCode, modifiers: KeyModifiers) -> bool {
    modifiers.contains(KeyModifiers::ALT)
        && modifiers.contains(KeyModifiers::SHIFT)
        && matches!(code, KeyCode::Char('?'))
}

fn is_alt_shift_command(code: KeyCode, modifiers: KeyModifiers) -> bool {
    modifiers.contains(KeyModifiers::ALT)
        && modifiers.contains(KeyModifiers::SHIFT)
        && matches!(code, KeyCode::Char(':'))
}

fn build_explorer_items(root: &Path, max_items: usize) -> Vec<ExplorerItem> {
    let entries_result = fs::read_dir(root);
    let Ok(entries) = entries_result else {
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

fn build_explorer_lines(root: &Path, max_items: usize, selected: usize) -> Vec<String> {
    let mut lines = vec![format!("root: {}", root.display())];
    let items = build_explorer_items(root, max_items.saturating_add(1));
    if items.is_empty() {
        lines.push("empty directory".to_string());
        return lines;
    }
    for (index, item) in items.iter().take(max_items).enumerate() {
        let marker = if index == selected { ">" } else { " " };
        if item.is_dir {
            lines.push(format!("{marker} [D] {}/", item.name));
        } else {
            lines.push(format!("{marker} [F] {}", item.name));
        }
    }
    if items.len() > max_items {
        lines.push(format!("... {} more", items.len() - max_items));
    }
    lines
}

fn shell_quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }
    let escaped = value.replace('\'', "'\\''");
    format!("'{}'", escaped)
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
            let stripped = strip_ansi_escapes::strip(&bytes[..read_size]);
            let text = String::from_utf8_lossy(&stripped).to_string();
            if output_tx.send(PaneOutput { pane_id, text }).is_err() {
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
        lines: VecDeque::new(),
        partial_line: String::new(),
        input_buffer: String::new(),
        last_command: startup_command.to_string(),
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
    fn default_layout_contains_three_panes() {
        let mut ids = Vec::new();
        let layout = default_layout_tree();
        collect_leaf_ids(&layout, &mut ids);
        assert_eq!(ids, vec![1, 2, 3]);
    }
}
