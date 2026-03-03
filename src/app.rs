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
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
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
pub const TITLE_LEFT: &str = "Left (tree)";
pub const TITLE_RIGHT_TOP: &str = "Right Top (nvim)";
pub const TITLE_RIGHT_BOTTOM: &str = "Right Bottom (shell)";
pub const STATUS_TEXT: &str = "q quit | tab focus | h/l left split | j/k top split | : command";
pub const DEFAULT_LEFT_COMMAND: &str = "tree";
pub const DEFAULT_RIGHT_TOP_COMMAND: &str = "nvim";
pub const DEFAULT_RIGHT_BOTTOM_COMMAND: &str = "";
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 250;
#[cfg(test)]
pub const MISSING_STATE_TEST_FILE: &str = ".vimai-temp/missing-vimai-state.json";

pub struct App {
    pub state: AppState,
    state_path: PathBuf,
    panes: PaneSet,
    output_rx: Receiver<PaneOutput>,
    is_command_mode: bool,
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
            state: AppState::new(persisted),
            state_path,
            panes,
            output_rx,
            is_command_mode: false,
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
                        false
                    }
                    KeyCode::Char('l') => {
                        self.state.adjust_left_ratio(SPLIT_STEP);
                        false
                    }
                    KeyCode::Char('j') => {
                        self.state.adjust_top_ratio(SPLIT_STEP);
                        false
                    }
                    KeyCode::Char('k') => {
                        self.state.adjust_top_ratio(-SPLIT_STEP);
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

    fn handle_command_input(&mut self, code: KeyCode) -> bool {
        let pane = self.panes.get_mut(self.state.focused);
        match code {
            KeyCode::Esc => {
                self.is_command_mode = false;
                pane.input_buffer.clear();
                false
            }
            KeyCode::Backspace => {
                pane.input_buffer.pop();
                false
            }
            KeyCode::Enter => {
                let command = pane.input_buffer.trim().to_string();
                if !command.is_empty() {
                    let _ = write_line_to_pane(pane, &command);
                }
                pane.input_buffer.clear();
                self.is_command_mode = false;
                false
            }
            KeyCode::Char(value) => {
                pane.input_buffer.push(value);
                false
            }
            _ => false,
        }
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

    fn render(&self, frame: &mut Frame<'_>) {
        let panes = compute_pane_rects(
            frame.area(),
            self.state.left_ratio,
            self.state.top_ratio,
            STATUS_HEIGHT,
        );
        self.render_pane(
            frame,
            panes.left,
            TITLE_LEFT,
            matches!(self.state.focused, FocusedPane::Left),
            self.panes.get(FocusedPane::Left),
        );
        self.render_pane(
            frame,
            panes.right_top,
            TITLE_RIGHT_TOP,
            matches!(self.state.focused, FocusedPane::RightTop),
            self.panes.get(FocusedPane::RightTop),
        );
        self.render_pane(
            frame,
            panes.right_bottom,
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
        let mut content_lines = session.lines.iter().cloned().collect::<Vec<String>>();
        if !session.partial_line.is_empty() {
            content_lines.push(session.partial_line.clone());
        }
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
            "{} | {} | left {:.2} | top {:.2} | last:{}",
            STATUS_TEXT,
            mode,
            self.state.left_ratio,
            self.state.top_ratio,
            focused_pane.last_command
        );
        let status = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(status, panes.status);
    }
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
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;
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
        writer,
        child,
        lines: VecDeque::new(),
        partial_line: String::new(),
        input_buffer: String::new(),
        last_command: startup_command.to_string(),
    })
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
}
