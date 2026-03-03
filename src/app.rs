use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    prelude::*,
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
pub const STATUS_TEXT: &str = "q quit | tab focus | h/l left split | j/k top split";
#[cfg(test)]
pub const MISSING_STATE_TEST_FILE: &str = ".vimai-temp/missing-vimai-state.json";

pub struct App {
    pub state: AppState,
    state_path: PathBuf,
}

impl App {
    pub fn new(cwd: &Path) -> Self {
        let state_path = cwd.join(STATE_FILE_NAME);
        let persisted = read_persisted_state(&state_path).unwrap_or_default();
        Self {
            state: AppState::new(persisted),
            state_path,
        }
    }

    pub fn run(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, event::EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        let mut should_quit = false;

        while !should_quit {
            terminal.draw(|frame| self.render(frame))?;
            if event::poll(Duration::from_millis(POLL_TIMEOUT_MS))? {
                should_quit = self.handle_event(event::read()?);
            }
        }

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
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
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
                _ => false,
            },
            _ => false,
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
        );
        self.render_pane(
            frame,
            panes.right_top,
            TITLE_RIGHT_TOP,
            matches!(self.state.focused, FocusedPane::RightTop),
        );
        self.render_pane(
            frame,
            panes.right_bottom,
            TITLE_RIGHT_BOTTOM,
            matches!(self.state.focused, FocusedPane::RightBottom),
        );
        self.render_status(frame, panes);
    }

    fn render_pane(&self, frame: &mut Frame<'_>, area: Rect, title: &str, focused: bool) {
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        };
        let block = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(border_style);
        frame.render_widget(block, area);
    }

    fn render_status(&self, frame: &mut Frame<'_>, panes: PaneRects) {
        let text = format!(
            "{} | left {:.2} | top {:.2}",
            STATUS_TEXT, self.state.left_ratio, self.state.top_ratio
        );
        let status = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(status, panes.status);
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
}
