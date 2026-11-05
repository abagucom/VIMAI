use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub file: PathBuf,
    pub line_number: usize,
    pub line_text: String,
}

pub struct SearchPlugin {
    pub cwd: PathBuf,
    pub roots: Vec<PathBuf>,
    pub query: String,
    pub replacement: String,
    pub case_insensitive: bool,
    pub whole_word: bool,
    pub selected: usize,
    pub results: Vec<SearchResult>,
}

impl SearchPlugin {
    pub fn new(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            query: String::new(),
            replacement: String::new(),
            case_insensitive: true,
            whole_word: false,
            selected: 0,
            results: Vec::new(),
        }
    }

    pub fn execute_search(&mut self) {
        self.results.clear();
        if self.query.is_empty() {
            return;
        }

        let regex_pattern = if self.whole_word {
            format!(r"\b{}\b", regex::escape(&self.query))
        } else {
            regex::escape(&self.query)
        };

        let mut builder = regex::RegexBuilder::new(&regex_pattern);
        builder.case_insensitive(self.case_insensitive);
        let Ok(re) = builder.build() else {
            return;
        };

        for root in &self.roots {
            for entry in WalkDir::new(root)
                .max_depth(10)
                .into_iter()
                .filter_entry(|e| {
                    let name = e.file_name().to_string_lossy();
                    name != ".git" && name != "node_modules" && name != "target" && name != "dist"
                })
                .flatten()
            {
                if entry.file_type().is_file() {
                    let path = entry.path();
                    if let Ok(content) = fs::read_to_string(path) {
                        for (idx, line) in content.lines().enumerate() {
                            if re.is_match(line) {
                                self.results.push(SearchResult {
                                    file: path.to_path_buf(),
                                    line_number: idx + 1,
                                    line_text: line.trim().to_string(),
                                });
                                if self.results.len() >= 300 {
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl SidebarPlugin for SearchPlugin {
    fn id(&self) -> &'static str {
        "search"
    }

    fn label(&self) -> &'static str {
        "search"
    }

    fn icon(&self) -> &'static str {
        "🔍"
    }

    fn command_label(&self) -> String {
        "Search".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        let query_marker = if self.selected == 0 { "> " } else { "  " };
        let replace_marker = if self.selected == 1 { "> " } else { "  " };

        lines.push(format!("{}Search: {}_", query_marker, self.query));
        lines.push(format!("{}Replace: {}", replace_marker, self.replacement));
        lines.push(format!(
            "  Flags: [Case-Insensitive: {}] [Whole Word: {}]",
            if self.case_insensitive { "ON" } else { "OFF" },
            if self.whole_word { "ON" } else { "OFF" }
        ));
        lines.push("────────────────────────────────────────".to_string());

        if self.results.is_empty() {
            if !self.query.is_empty() {
                lines.push("  No results found.".to_string());
            } else {
                lines.push("  Type query and press Enter to search.".to_string());
            }
        } else {
            for (i, res) in self.results.iter().enumerate() {
                let idx = i + 2;
                let marker = if self.selected == idx { "> " } else { "  " };
                let file_name = res
                    .file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                lines.push(format!(
                    "{}{}:{} - {}",
                    marker, file_name, res.line_number, res.line_text
                ));
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        if index >= 2 {
            let res_idx = index - 2;
            if let Some(res) = self.results.get(res_idx) {
                return vec![SidebarCommand::OpenFile {
                    path: res.file.clone(),
                    line: Some(res.line_number),
                    focus: true,
                    add_to_open_editors: true,
                }];
            }
        }
        Vec::new()
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if modifiers.contains(KeyModifiers::ALT) {
            match code {
                KeyCode::Char('c') | KeyCode::Char('i') => {
                    self.case_insensitive = !self.case_insensitive;
                    self.execute_search();
                    return Vec::new();
                }
                KeyCode::Char('w') => {
                    self.whole_word = !self.whole_word;
                    self.execute_search();
                    return Vec::new();
                }
                _ => {}
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up => {
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down => {
                    let total = 2 + self.results.len();
                    if self.selected + 1 < total {
                        self.selected += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Enter => {
                    if self.selected == 0 {
                        self.execute_search();
                        if !self.results.is_empty() {
                            self.selected = 2;
                        }
                    } else if self.selected >= 2 {
                        return self.execute_by_index(self.selected, config);
                    }
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    if self.selected == 0 {
                        self.query.pop();
                        self.execute_search();
                    } else if self.selected == 1 {
                        self.replacement.pop();
                    }
                    return Vec::new();
                }
                KeyCode::Char(c) => {
                    if self.selected == 0 {
                        self.query.push(c);
                        self.execute_search();
                    } else if self.selected == 1 {
                        self.replacement.push(c);
                    }
                    return Vec::new();
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if row == 2 {
            if col > 26 {
                self.whole_word = !self.whole_word;
            } else {
                self.case_insensitive = !self.case_insensitive;
            }
            self.execute_search();
            return Vec::new();
        }
        if row >= 4 {
            let res_idx = row - 4;
            if let Some(res) = self.results.get(res_idx) {
                return vec![SidebarCommand::OpenFile {
                    path: res.file.clone(),
                    line: Some(res.line_number),
                    focus: true,
                    add_to_open_editors: true,
                }];
            }
        }
        self.execute_by_index(row, config)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        self.execute_search();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn search_plugin_executes_search() {
        let dir = tempdir().unwrap();
        let path = dir.path();
        let file = path.join("example.txt");
        fs::write(&file, "first line\nneedle in haystack\nthird line\n").unwrap();

        let mut plugin = SearchPlugin::new(path);
        plugin.query = "needle".to_string();
        plugin.execute_search();

        assert_eq!(plugin.results.len(), 1);
        assert_eq!(plugin.results[0].line_number, 2);
        assert!(plugin.results[0].line_text.contains("needle in haystack"));
    }
}
