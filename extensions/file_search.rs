use ratatui::widgets::Wrap;
use crate::config::ShortcutsConfig;
use crate::extensions::{SidebarCommand};
use ratatui::{layout::Rect, text::Line};
use serde_json::Value;
use std::any::Any;
use std::path::Path;

impl crate::extensions::SidebarExtension for FileSearchPopup {
    fn id(&self) -> &'static str {
        "file_search"
    }

    fn label(&self) -> &'static str {
        "File Search"
    }

    fn command_label(&self) -> String {
        "Open File Search".to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        let mut lines = vec![Line::raw(format!("Filename: {}", self.input))];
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

    fn handle_key(
        &mut self,
        code: crossterm::event::KeyCode,
        modifiers: crossterm::event::KeyModifiers,
        _shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        if let Some(path) = self.handle_input(code, modifiers) {
            return vec![SidebarCommand::OpenFile { path: std::path::PathBuf::from(path), line_number: None }];
        }
        vec![]
    }

    fn handle_click(&mut self, _inner: Rect, _column: u16, row: u16) -> Vec<SidebarCommand> {
        if (row as usize) < self.results.len() {
            self.selected = row as usize;
            if let Some(path) = self.results.get(self.selected) {
                let path_buf = std::path::PathBuf::from(path.clone());
                self.hide();
                return vec![SidebarCommand::OpenFile { path: path_buf, line_number: None }];
            }
        }
        vec![]
    }

    fn restore_state(&mut self, _cwd: &Path, _state: Option<&Value>) {
        // No-op for now
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
pub const SIDEBAR_NAV_ORDER: usize = 100; // Arbitrary order, adjust as needed

pub fn create_extension(cwd: &std::path::Path, _persisted: &crate::state::PersistedState) -> Box<dyn crate::extensions::SidebarExtension> {
    Box::new(FileSearchPopup::new(cwd.to_path_buf()))
}

fn centered_rect(width: u16, height: u16, area: ratatui::prelude::Rect) -> ratatui::prelude::Rect {
    let popup_width = width.min(area.width.saturating_sub(2));
    let popup_height = height.min(area.height.saturating_sub(2));
    let x = area.x + area.width.saturating_sub(popup_width) / 2;
    let y = area.y + area.height.saturating_sub(popup_height) / 2;
    ratatui::prelude::Rect::new(x, y, popup_width, popup_height)
}
#[cfg(test)]
mod tests {
    use super::*;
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
        // Type 'a'
        popup.handle_input(KeyCode::Char('a'), KeyModifiers::NONE);
        assert_eq!(popup.input, "a");
        assert!(popup.results.iter().any(|f| f.contains("a.txt")));
        // Down arrow
        popup.handle_input(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(popup.selected, 0); // Only one result
        // Up arrow
        popup.handle_input(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(popup.selected, 0);
        // Backspace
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

    // render_does_not_panic test omitted: ratatui Frame cannot be easily mocked
}
use std::path::PathBuf;

use walkdir::WalkDir;
use ratatui::{prelude::*, widgets::{Block, Borders, Clear, Paragraph}};

pub struct FileSearchPopup {
    pub visible: bool,
    pub input: String,
    pub results: Vec<String>,
    pub selected: usize,
    pub cwd: PathBuf,
}

impl FileSearchPopup {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            visible: false,
            input: String::new(),
            results: Vec::new(),
            selected: 0,
            cwd,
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
        let input = self.input.to_lowercase();
        if input.is_empty() {
            self.results.clear();
            return;
        }
        let walker = WalkDir::new(&self.cwd).into_iter();
        let mut results = Vec::new();
        for entry in walker.filter_map(Result::ok) {
            if entry.file_type().is_file() {
                let path_str = entry.path().strip_prefix(&self.cwd).unwrap_or(entry.path()).to_string_lossy();
                let path_lc = path_str.to_lowercase();
                if path_lc.contains(&input) {
                    results.push(path_str.to_string());
                }
            }
        }
        results.sort();
        self.results = results;
    }

    pub fn handle_input(&mut self, code: crossterm::event::KeyCode, modifiers: crossterm::event::KeyModifiers) -> Option<String> {
        match code {
            crossterm::event::KeyCode::Esc => {
                self.hide();
            }
            crossterm::event::KeyCode::Char(c) if modifiers.is_empty() || modifiers == crossterm::event::KeyModifiers::SHIFT => {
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
        frame.render_widget(Paragraph::new(lines.join("\n")).wrap(Wrap { trim: false }), inner);

        // Position the cursor at the end of the input string, handling potential line wraps.
        let text_len = 10 + self.input.chars().count() as u16;
        let inner_width = inner.width.max(1);
        let cursor_x = inner.x + (text_len % inner_width);
        let cursor_y = inner.y + (text_len / inner_width);
        
        // Ensure the cursor doesn't go below the bottom of the inner area if it wraps too many times
        if cursor_y < inner.y + inner.height {
            frame.set_cursor_position(Position::new(cursor_x, cursor_y));
        }
    }
}
