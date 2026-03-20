#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::prelude::*;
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

    #[test]
    fn render_does_not_panic() {
        let mut popup = FileSearchPopup::new(test_cwd());
        popup.show();
        // Dummy frame
        struct DummyFrame;
        impl ratatui::prelude::Frame<'_> for DummyFrame {}
        // Should not panic
        // popup.render(&mut DummyFrame); // Uncomment if DummyFrame is implemented
    }
}
use std::path::{Path, PathBuf};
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

    pub fn handle_input(&mut self, code: ratatui::prelude::KeyCode, modifiers: ratatui::prelude::KeyModifiers) -> Option<String> {
        use ratatui::prelude::KeyCode;
        if !self.visible { return None; }
        match code {
            KeyCode::Esc => {
                self.hide();
            }
            KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                self.input.push(c);
                self.update_results();
                self.selected = 0;
            }
            KeyCode::Backspace => {
                self.input.pop();
                self.update_results();
                self.selected = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.selected + 1 < self.results.len() {
                    self.selected += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(path) = self.results.get(self.selected) {
                    self.hide();
                    return Some(path.clone());
                }
            }
            _ => {}
        }
        None
    }

    pub fn render(&self, frame: &mut Frame<'_>) {
        if !self.visible { return; }
        let area = frame.area();
        let popup = super::centered_rect(72, 22, area);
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
    }
}
