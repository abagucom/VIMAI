pub mod input;
pub mod render;

use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::walk_workspace_files;
use crate::ui::icons::ICON_SEARCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchRowAction {
    SelectSearchInput,
    SelectReplaceInput,
    ToggleCaseInsensitive,
    ToggleWholeWord,
    ToggleCaseOrWord,
    Separator,
    OpenResult(usize),
    Message,
}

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
    pub row_actions: Mutex<Vec<SearchRowAction>>,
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
            row_actions: Mutex::new(Vec::new()),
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
            for path in walk_workspace_files(root, 10, false) {
                if let Ok(content) = fs::read_to_string(&path) {
                    for (idx, line) in content.lines().enumerate() {
                        if re.is_match(line) {
                            self.results.push(SearchResult {
                                file: path.clone(),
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

impl SidebarPlugin for SearchPlugin {
    fn id(&self) -> &'static str {
        "search"
    }

    fn label(&self) -> &'static str {
        "search"
    }

    fn icon(&self) -> &'static str {
        ICON_SEARCH
    }

    fn command_label(&self) -> String {
        "Search".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        let Ok(actions) = self.row_actions.lock() else {
            return Some(self.selected);
        };
        if self.selected == 0 {
            actions
                .iter()
                .position(|a| *a == SearchRowAction::SelectSearchInput)
                .or(Some(0))
        } else if self.selected == 1 {
            actions
                .iter()
                .position(|a| *a == SearchRowAction::SelectReplaceInput)
                .or(Some(1))
        } else {
            let target_res = self.selected - 2;
            actions
                .iter()
                .position(|a| *a == SearchRowAction::OpenResult(target_res))
                .or(Some(self.selected))
        }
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
        self.handle_search_key(code, modifiers, config)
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
        self.handle_search_click_at(row, col, config)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        self.execute_search();
    }
}
