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
    state::{AppState, FocusedPane, PersistedState, SPLIT_STEP, STATE_FILE_NAME, STATUS_HEIGHT},
};

pub const POLL_TIMEOUT_MS: u64 = 100;
pub const TITLE_LEFT: &str = "Left (explorer)";
pub const TITLE_RIGHT_TOP: &str = "Right Top (nvim)";
pub const TITLE_RIGHT_BOTTOM: &str = "Right Bottom (shell)";
pub const STATUS_TEXT: &str =
    "q quit | tab focus | h/l left split | j/k top split | : command | !help app commands | drag mouse splitter";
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
#[cfg(test)]
pub const MISSING_STATE_TEST_FILE: &str = ".vimai-temp/missing-vimai-state.json";

pub struct App {
    pub state: AppState,
    state_path: PathBuf,
    panes: PaneSet,
    output_rx: Receiver<PaneOutput>,
    is_command_mode: bool,
    drag_target: Option<DragTarget>,
    last_area: Rect,
    status_message: String,
}

#[derive(Clone, Copy)]
enum DragTarget {
    VerticalSplit,
    HorizontalSplit,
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
}

struct PaneSession {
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
        let (output_tx, output_rx) = mpsc::channel::<PaneOutput>();
        let shell = resolve_shell();
        let panes = PaneSet {
            left: create_pane_session(
                &shell,
                DEFAULT_LEFT_COMMAND,
                cwd,
                output_tx.clone(),
                FocusedPane::Left,
            )?,
            right_top: create_pane_session(
                &shell,
                DEFAULT_RIGHT_TOP_COMMAND,
                cwd,
                output_tx.clone(),
                FocusedPane::RightTop,
            )?,
            right_bottom: create_pane_session(
                &shell,
                DEFAULT_RIGHT_BOTTOM_COMMAND,
                cwd,
                output_tx,
                FocusedPane::RightBottom,
            )?,
        };
        Ok(Self {
            state: AppState::new(persisted, cwd),
            state_path,
            panes,
            output_rx,
            is_command_mode: false,
            drag_target: None,
            last_area: Rect::new(0, 0, 0, 0),
            status_message: "ready".to_string(),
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
        write_persisted_state(&self.state_path, &self.state.to_persisted())?;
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
                self.handle_mouse_event(mouse_event);
                false
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if self.is_command_mode {
                    return self.handle_command_input(key.code);
                }

                match key.code {
                    KeyCode::Char('q') => true,
                    KeyCode::Tab => {
                        self.state.cycle_focus();
                        false
                    }
                    KeyCode::Char('h') => {
                        self.state.adjust_left_ratio(-SPLIT_STEP);
                        let _ = self.resize_pty_sessions();
                        false
                    }
                    KeyCode::Char('l') => {
                        self.state.adjust_left_ratio(SPLIT_STEP);
                        let _ = self.resize_pty_sessions();
                        false
                    }
                    KeyCode::Char('j') => {
                        self.state.adjust_top_ratio(SPLIT_STEP);
                        let _ = self.resize_pty_sessions();
                        false
                    }
                    KeyCode::Char('k') => {
                        self.state.adjust_top_ratio(-SPLIT_STEP);
                        let _ = self.resize_pty_sessions();
                        false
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
            MouseEventKind::Down(MouseButton::Left) => {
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
                "commands: !help !reset !refresh !root <path> !mkdir <name> !touch <name> !quit"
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
            self.status_message = "explorer refreshed".to_string();
            return false;
        }
        if let Some(raw_path) = command.strip_prefix("root ") {
            let root = resolve_explorer_target(&self.state.explorer_root, raw_path.trim());
            if root.is_dir() {
                self.state.explorer_root = root;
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
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        };
        let pane_title = if focused && self.is_command_mode {
            format!("{} [command]", title)
        } else {
            title.to_string()
        };
        let block = Block::default()
            .title(pane_title)
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut content_lines = match pane {
            FocusedPane::Left => {
                build_explorer_lines(&self.state.explorer_root, MAX_EXPLORER_ITEMS)
            }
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
            "{} | {} | left {:.2} | top {:.2} | root:{} | last:{} | {}",
            STATUS_TEXT,
            mode,
            self.state.left_ratio,
            self.state.top_ratio,
            self.state.explorer_root.display(),
            focused_pane.last_command,
            self.status_message
        );
        let status = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(status, panes.status);
    }
}

fn resolve_explorer_target(root: &Path, input: &str) -> PathBuf {
    let candidate = Path::new(input);
    if candidate.is_absolute() {
        return candidate.to_path_buf();
    }
    root.join(candidate)
}

fn build_explorer_lines(root: &Path, max_items: usize) -> Vec<String> {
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
    for (is_dir, name) in items.iter().take(max_items) {
        if *is_dir {
            lines.push(format!("[D] {name}/"));
        } else {
            lines.push(format!("[F] {name}"));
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
            let text = String::from_utf8_lossy(&bytes[..read_size]).to_string();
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

fn write_line_to_pane(session: &mut PaneSession, line: &str) -> Result<()> {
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
        let lines = build_explorer_lines(&root, MAX_EXPLORER_ITEMS);
        assert!(lines.iter().any(|line| line.contains("[D] sub/")));
        assert!(lines.iter().any(|line| line.contains("[F] file.txt")));
        let _ = fs::remove_dir_all(&root);
    }
}
