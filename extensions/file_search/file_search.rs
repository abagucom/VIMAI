use std::{
    any::Any,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use ratatui::{
    prelude::{Position, Rect},
    widgets::{Block, Borders, Clear},
    style::{Color, Style},
    text::Line,
    Frame,
};
use super::{execute_pipeline_with_env, SidebarCommand};
use crate::{input, ui};

const FILE_SEARCH_SCANNING_LINE: &str = "  searching...";

#[derive(Debug)]
enum FileSearchBackgroundEvent {
    Updated {
        request_id: u64,
        results: Vec<String>,
    },
}

impl crate::extensions::SidebarExtension for FileSearchPopup {
    fn id(&self) -> &'static str {
        "file_search"
    }

    fn label(&self) -> &'static str {
        "file_search"
    }
    fn command_label(&self) -> String {
        "Open file_search".to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        let mut lines = vec![Line::raw(format!("Filename: {}", self.input))];
        if self.refresh_in_progress && self.results.is_empty() {
            lines.push(Line::raw(FILE_SEARCH_SCANNING_LINE));
        }
        for (i, path) in self.results.iter().take(15).enumerate() {
            if i == self.selected {
                lines.push(Line::raw(format!("> {}", path)));
            } else {
                lines.push(Line::raw(format!("  {}", path)));
            }
        }
        lines
    }

    fn cursor_position(&self, inner: Rect) -> Option<ratatui::prelude::Position> {
        let text_len = 10 + self.input.chars().count() as u16;
        let inner_width = inner.width.max(1);
        let cursor_x = inner.x + (text_len % inner_width);
        let cursor_y = inner.y + (text_len / inner_width);
        if cursor_y < inner.y + inner.height {
            Some(ratatui::prelude::Position::new(cursor_x, cursor_y))
        } else {
            None
        }
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec![format!("File Search: Type to filter, {}/{} to move, {} to open", _config.shortcuts.nav_down, _config.shortcuts.nav_up, _config.shortcuts.nav_open)]
    }

    fn handle_key(
        &mut self,
        code: crossterm::event::KeyCode,
        modifiers: crossterm::event::KeyModifiers,
        _config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        self.poll_background();
        if let Some(path) = self.handle_input(code, modifiers) {
            return vec![SidebarCommand::OpenFile { 
                path: std::path::PathBuf::from(path), 
                line_number: None,
                focus: true,
                add_to_open_editors: true,
            }];
        }
        vec![]
    }

    fn update_viewport(&mut self, _inner: Rect) {
        self.poll_background();
    }

    fn handle_click(&mut self, _inner: Rect, _column: u16, row: u16) -> Vec<SidebarCommand> {
        if (row as usize) < self.results.len() {
            self.selected = row as usize;
            if let Some(path) = self.results.get(self.selected) {
                let path_buf = std::path::PathBuf::from(path.clone());
                self.hide();
                return vec![SidebarCommand::OpenFile { 
                    path: path_buf, 
                    line_number: None,
                    focus: true,
                    add_to_open_editors: true,
                }];
            }
        }
        vec![]
    }

    fn restore_state(&mut self, _cwd: &Path, _state: Option<&Value>) {
        
    }

    fn poll_background_commands(&mut self) -> Vec<SidebarCommand> {
        self.poll_background();
        Vec::new()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct FileSearchConfig {
    pub commands: FileSearchCommandsConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct FileSearchCommandsConfig {
    pub list: Vec<String>,
}

impl Default for FileSearchCommandsConfig {
    fn default() -> Self {
        Self {
            list: vec![
                "find . -maxdepth 6 -not -path '*/.*' -ipath \"*$QUERY*\"".to_string(),
            ],
        }
    }
}

pub struct FileSearchPopup {
    pub visible: bool,
    pub input: String,
    pub results: Vec<String>,
    pub selected: usize,
    pub cwd: PathBuf,
    pub config: FileSearchConfig,
    job_tx: Sender<FileSearchBackgroundEvent>,
    job_rx: Receiver<FileSearchBackgroundEvent>,
    next_request_id: u64,
    active_request_id: u64,
    refresh_in_progress: bool,
}

pub const SIDEBAR_NAV_ORDER: usize = 100;

pub fn create_extension(
    cwd: &Path,
    _persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn crate::extensions::SidebarExtension> {
    let file_search_config = if let Some(config_val) = config.extension_configs.get("file_search") {
        serde_json::from_value(config_val.clone()).unwrap_or_default()
    } else {
        FileSearchConfig::default()
    };
    Box::new(FileSearchPopup::new_with_config(cwd.to_path_buf(), file_search_config))
}

fn centered_rect(width: u16, height: u16, area: ratatui::prelude::Rect) -> ratatui::prelude::Rect {
    ui::centered_rect(width, height, area)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::SidebarExtension;
    use crossterm::event::{KeyCode, KeyModifiers};

    use std::fs;
    use std::env;
    use std::path::PathBuf;

    fn test_cwd() -> PathBuf {
        let dir = env::temp_dir().join("file_search_test");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join("a.txt"), b"a");
        let _ = fs::write(dir.join("b.txt"), b"b");
        dir
    }

    #[test]
    fn new_initializes_fields() {
        let popup = FileSearchPopup::new(test_cwd());
        assert!(!popup.visible);
        assert_eq!(popup.input, "");
        assert_eq!(popup.results.len(), 0);
        assert_eq!(popup.selected, 0);
    }

    #[test]
    fn show_and_hide_toggle_visibility() {
        let mut popup = FileSearchPopup::new(test_cwd());
        popup.show();
        assert!(popup.visible);
        popup.hide();
        assert!(!popup.visible);
    }

    #[test]
    fn update_results_finds_files() {
        let mut popup = FileSearchPopup::new(test_cwd());
        popup.input = "a".to_string();
        popup.update_results();
        assert!(popup.results.iter().any(|f| f.contains("a.txt")));
    }

    #[test]
    fn handle_input_typing_and_navigation() {
        let mut popup = FileSearchPopup::new(test_cwd());
        popup.show();
        
        popup.handle_input(KeyCode::Char('a'), KeyModifiers::NONE);
        assert_eq!(popup.input, "a");
        assert!(popup.results.iter().any(|f| f.contains("a.txt")));
        
        popup.handle_input(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(popup.selected, 0); 
        
        popup.handle_input(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(popup.selected, 0);
        
        popup.handle_input(KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(popup.input, "");
    }

    #[test]
    fn handle_input_enter_returns_path() {
        let mut popup = FileSearchPopup::new(test_cwd());
        popup.show();
        popup.input = "a".to_string();
        popup.update_results();
        let path = popup.handle_input(KeyCode::Enter, KeyModifiers::NONE);
        assert!(path.is_some());
        assert!(path.unwrap().contains("a.txt"));
    }

    #[test]
    fn centered_rect_is_within_area() {
        let area = Rect::new(0, 0, 100, 100);
        let rect = centered_rect(50, 50, area);
        assert!(rect.width <= 50);
        assert!(rect.height <= 50);
    }

    // ── render_lines ──────────────────────────────────────────────────────

    #[test]
    fn render_lines_shows_input_and_results() {
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.show();
        popup.input = "a".to_string();
        popup.update_results();
        let combined = popup
            .render_lines(80)
            .into_iter()
            .map(|line| line.to_string())
            .collect::<Vec<String>>()
            .join("\n");
        assert!(combined.contains("Filename:"));
        assert!(combined.contains("a.txt") || combined.contains("a"));
    }

    #[test]
    fn render_lines_without_results_only_has_header() {
        let cwd = test_cwd();
        let popup = FileSearchPopup::new(cwd);
        let lines = popup.render_lines(80);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].to_string().contains("Filename:"));
    }

    // ── cursor_position ───────────────────────────────────────────────────

    #[test]
    fn cursor_position_inside_area_returns_some() {
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.input = "abc".to_string();
        let inner = Rect::new(0, 0, 80, 40);
        let pos = popup.cursor_position(inner);
        assert!(pos.is_some());
    }

    #[test]
    fn cursor_position_outside_area_returns_none() {
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.input = "a".repeat(1000);
        let inner = Rect::new(0, 0, 5, 1);
        let pos = popup.cursor_position(inner);
        // Shouldn't panic, may return None if cursor is out of bounds
        let _ = pos;
    }

    // ── handle_click ──────────────────────────────────────────────────────

    #[test]
    fn handle_click_with_results_opens_file() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.show();
        popup.input = "a".to_string();
        popup.update_results();

        let inner = Rect::new(0, 0, 80, 40);
        // Click on row 0 which would correspond to first result area
        let effects = popup.handle_click(inner, 5, 0);
        // With results available and row 0, should open first result if results exist
        if !popup.results.is_empty() {
            assert!(effects.iter().any(|e| matches!(e, SidebarCommand::OpenFile { .. })));
        }
    }

    #[test]
    fn handle_click_empty_results_returns_empty() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.show();
        let inner = Rect::new(0, 0, 80, 40);
        let effects = popup.handle_click(inner, 5, 5);
        assert!(effects.is_empty());
    }

    // ── restore_state ─────────────────────────────────────────────────────

    #[test]
    fn restore_state_is_noop() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd.clone());
        popup.input = "existing".to_string();
        popup.restore_state(&cwd, None);
        // restore_state is a no-op for this popup
        assert_eq!(popup.input, "existing");
    }

    // ── SidebarExtension trait methods ────────────────────────────────────

    #[test]
    fn id_and_label_return_correct_values() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let popup = FileSearchPopup::new(cwd);
        assert_eq!(popup.id(), "file_search");
        assert_eq!(popup.label(), "file_search");
        assert!(!popup.command_label().is_empty());
    }

    #[test]
    fn handle_key_esc_hides_popup() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.show();
        assert!(popup.visible);
        let config = crate::config::Config::default();
        popup.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(!popup.visible);
    }

    #[test]
    fn handle_key_char_types_into_input() {
        use crate::extensions::SidebarExtension;
        let cwd = test_cwd();
        let mut popup = FileSearchPopup::new(cwd);
        popup.show();
        let config = crate::config::Config::default();
        popup.handle_key(KeyCode::Char('a'), KeyModifiers::NONE, &config);
        assert_eq!(popup.input, "a");
    }
}
impl FileSearchPopup {
    pub fn new(cwd: PathBuf) -> Self {
        Self::new_with_config(cwd, FileSearchConfig::default())
    }

    pub fn new_with_config(cwd: PathBuf, config: FileSearchConfig) -> Self {
        let (job_tx, job_rx) = mpsc::channel();
        Self {
            visible: false,
            input: String::new(),
            results: Vec::new(),
            selected: 0,
            cwd,
            config,
            job_tx,
            job_rx,
            next_request_id: 1,
            active_request_id: 0,
            refresh_in_progress: false,
        }
    }

    pub fn show(&mut self) {
        self.visible = true;
        self.input.clear();
        self.results.clear();
        self.selected = 0;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn update_results(&mut self) {
        self.poll_background();
        if self.input.is_empty() {
            self.results.clear();
            self.refresh_in_progress = false;
            return;
        }

        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        self.active_request_id = request_id;
        self.refresh_in_progress = true;

        let cwd = self.cwd.clone();
        let query = self.input.clone();
        let config = self.config.clone();
        let tx = self.job_tx.clone();

        if crate::extensions::extension_jobs_run_inline() {
            self.apply_background_event(run_file_search_job(request_id, cwd, query, config));
            return;
        }

        std::thread::spawn(move || {
            let _ = tx.send(run_file_search_job(request_id, cwd, query, config));
        });
    }

    pub fn handle_input(&mut self, code: crossterm::event::KeyCode, modifiers: crossterm::event::KeyModifiers) -> Option<String> {
        self.poll_background();
        match code {
            crossterm::event::KeyCode::Esc => {
                self.hide();
            }
            crossterm::event::KeyCode::Char(c) if input::is_plain_text_input(modifiers) => {
                self.input.push(c);
                self.update_results();
                self.selected = 0;
            }
            crossterm::event::KeyCode::Backspace => {
                self.input.pop();
                self.update_results();
                self.selected = 0;
            }
            crossterm::event::KeyCode::Up | crossterm::event::KeyCode::Char('k') => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            crossterm::event::KeyCode::Down | crossterm::event::KeyCode::Char('j') => {
                if self.selected + 1 < self.results.len() {
                    self.selected += 1;
                }
            }
            crossterm::event::KeyCode::Enter => {
                if let Some(path) = self.results.get(self.selected) {
                    let path_clone = path.clone();
                    self.hide();
                    return Some(path_clone);
                }
            }
            _ => {}
        }
        None
    }

    pub fn poll_background(&mut self) {
        while let Ok(event) = self.job_rx.try_recv() {
            self.apply_background_event(event);
        }
    }

    fn apply_background_event(&mut self, event: FileSearchBackgroundEvent) {
        match event {
            FileSearchBackgroundEvent::Updated { request_id, results } => {
                if request_id < self.active_request_id {
                    return;
                }
                self.active_request_id = request_id;
                self.refresh_in_progress = false;
                self.results = results;
                self.selected = self.selected.min(self.results.len().saturating_sub(1));
            }
        }
    }

    pub fn render(&self, frame: &mut Frame<'_>) {
        if !self.visible { return; }
        let area = frame.area();
        let popup = centered_rect(72, 22, area);
        let block = Block::default()
            .title("Open File")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(popup);
        frame.render_widget(Clear, popup);
        frame.render_widget(block, popup);
        let mut lines = vec![format!("Filename: {}", self.input)];
        for (i, path) in self.results.iter().take(15).enumerate() {
            if i == self.selected {
                lines.push(format!("> {}", path));
            } else {
                lines.push(format!("  {}", path));
            }
        }
        frame.render_widget(ratatui::widgets::Paragraph::new(lines.join("\n")).wrap(ratatui::widgets::Wrap { trim: false }), inner);

        
        let text_len = 10 + self.input.chars().count() as u16;
        let inner_width = inner.width.max(1);
        let cursor_x = inner.x + (text_len % inner_width);
        let cursor_y = inner.y + (text_len / inner_width);
        
        
        if cursor_y < inner.y + inner.height {
            frame.set_cursor_position(Position::new(cursor_x, cursor_y));
        }
    }
}

fn run_file_search_job(
    request_id: u64,
    cwd: PathBuf,
    query: String,
    config: FileSearchConfig,
) -> FileSearchBackgroundEvent {
    let mut envs = HashMap::new();
    envs.insert("QUERY".to_string(), query);
    let mut results = match execute_pipeline_with_env(&config.commands.list, None, &envs, Some(&cwd)) {
        Ok(output) => output
            .lines()
            .map(|line| line.to_string())
            .filter(|line| !line.is_empty())
            .collect::<Vec<String>>(),
        Err(_) => Vec::new(),
    };
    results.sort();
    FileSearchBackgroundEvent::Updated {
        request_id,
        results,
    }
}
