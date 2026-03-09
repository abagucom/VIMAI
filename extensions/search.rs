use std::{
    any::Any,
    fs,
    path::{Path, PathBuf},
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    contains_point, cursor_position_in_area, explorer::EXPLORER_SIDEBAR_EXTENSION_ID,
    SidebarCommand, SidebarExtension,
};
use crate::config::ShortcutsConfig;

pub const SEARCH_SIDEBAR_EXTENSION_ID: &str = "search";
pub const SIDEBAR_NAV_ORDER: usize = 10;

pub const SEARCH_MAX_RESULTS: usize = 300;
pub const SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const SEARCH_HEADER_LINES: usize = 2;
pub const SEARCH_EXCLUDED_DIR_NAMES: [&str; 2] = [".git", "target"];
pub const SEARCH_PROMPT_PREFIX: &str = "search: ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub relative_path: String,
    pub line_number: usize,
    pub column: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub query: String,
    pub results: Vec<SearchMatch>,
    pub selected: usize,
    pub scroll: usize,
    pub searched: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSearchState {
    #[serde(default)]
    query: String,
}

pub struct SearchSidebar {
    cwd: PathBuf,
    pub(crate) state: SearchState,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    Box::new(SearchSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(SEARCH_SIDEBAR_EXTENSION_ID),
    ))
}

impl SearchSidebar {
    pub fn new(cwd: &Path, persisted: Option<&Value>) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            state: SearchState::default(),
        };
        sidebar.restore_state(cwd, persisted);
        sidebar
    }

    fn refresh_results(&mut self) -> Vec<SidebarCommand> {
        refresh_search(&self.cwd, &mut self.state);
        if self.state.query.trim().is_empty() {
            return vec![SidebarCommand::ClearStatus];
        }

        vec![SidebarCommand::SetStatus(format!(
            "search: {} result(s) for '{}'",
            self.state.results.len(),
            self.state.query.trim()
        ))]
    }

    fn move_selection(&mut self, delta: isize) {
        if self.state.results.is_empty() {
            self.state.selected = 0;
            return;
        }
        let max_index = self.state.results.len().saturating_sub(1) as isize;
        self.state.selected = (self.state.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_selected_result(&mut self) -> Vec<SidebarCommand> {
        if self.state.results.is_empty() {
            return vec![SidebarCommand::SetStatus(
                std::io::Error::from(std::io::ErrorKind::NotFound).to_string(),
            )];
        }

        let selected = self
            .state
            .selected
            .min(self.state.results.len().saturating_sub(1));
        let result = &self.state.results[selected];
        vec![
            SidebarCommand::OpenFile {
                path: result.path.clone(),
                line_number: Some(result.line_number),
            },
            SidebarCommand::SetStatus(format!(
                "opened {}:{}",
                result.relative_path, result.line_number
            )),
        ]
    }
}

impl SidebarExtension for SearchSidebar {
    fn id(&self) -> &'static str {
        SEARCH_SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        "search"
    }

    fn command_label(&self) -> String {
        if self.state.query.trim().is_empty() {
            "search".to_string()
        } else {
            format!("search {}", self.state.query.trim())
        }
    }

    fn render_lines(&self) -> Vec<Line<'static>> {
        build_search_lines(&self.state)
    }

    fn scroll(&self) -> usize {
        self.state.scroll
    }

    fn update_viewport(&mut self, inner_height: usize) {
        if self.state.results.is_empty() {
            self.state.scroll = 0;
            return;
        }

        let target_line = self.state.selected + SEARCH_HEADER_LINES;
        let scrolloff = 1;
        if target_line < self.state.scroll + scrolloff {
            self.state.scroll = target_line.saturating_sub(scrolloff);
        } else if inner_height > 0
            && target_line >= self.state.scroll + inner_height.saturating_sub(scrolloff)
        {
            self.state.scroll =
                target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
        }
    }

    fn cursor_position(&self, inner: Rect) -> Option<ratatui::prelude::Position> {
        let column = SEARCH_PROMPT_PREFIX.chars().count() + self.state.query.chars().count();
        cursor_position_in_area(inner, column, 0, self.state.scroll)
    }

    fn help_lines(&self, _shortcuts: &ShortcutsConfig) -> Vec<String> {
        vec!["Search: type to search, j/k or arrows move, Enter opens selected result".to_string()]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        match code {
            KeyCode::Esc => {
                if self.state.query.trim().is_empty() {
                    vec![SidebarCommand::ActivateView(
                        EXPLORER_SIDEBAR_EXTENSION_ID.to_string(),
                    )]
                } else {
                    self.state.query.clear();
                    self.state.clear_results();
                    vec![SidebarCommand::ClearStatus]
                }
            }
            KeyCode::Enter => self.open_selected_result(),
            KeyCode::Up => {
                self.move_selection(-1);
                Vec::new()
            }
            KeyCode::Down => {
                self.move_selection(1);
                Vec::new()
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                self.move_selection(-1);
                Vec::new()
            }
            KeyCode::Char('j') if modifiers.is_empty() => {
                self.move_selection(1);
                Vec::new()
            }
            KeyCode::Backspace => {
                self.state.query.pop();
                self.refresh_results()
            }
            KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                self.state.query.push(value);
                self.refresh_results()
            }
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        let Some(selection) = search_selection_at_position(
            inner,
            self.state.scroll,
            self.state.results.len(),
            column,
            row,
        ) else {
            return Vec::new();
        };
        self.state.selected = selection;
        self.open_selected_result()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedSearchState {
            query: self.state.query.clone(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        self.cwd = cwd.to_path_buf();
        self.state = SearchState::default();
        let Some(value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedSearchState>(value.clone()) else {
            return;
        };
        self.state.query = persisted.query;
        if !self.state.query.trim().is_empty() {
            refresh_search(&self.cwd, &mut self.state);
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl SearchState {
    pub fn clear_results(&mut self) {
        self.results.clear();
        self.selected = 0;
        self.scroll = 0;
        self.searched = false;
    }
}

pub fn refresh_search(root: &Path, state: &mut SearchState) {
    let query = state.query.trim().to_string();
    if query.is_empty() {
        state.clear_results();
        return;
    }

    state.results = search_workspace(root, &query, SEARCH_MAX_RESULTS);
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
}

pub fn search_workspace(root: &Path, query: &str, max_results: usize) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() || max_results == 0 {
        return Vec::new();
    }

    let needle = trimmed.to_lowercase();
    let mut results = Vec::new();
    visit_directory(root, root, &needle, max_results, &mut results);
    results
}

pub fn build_search_lines(state: &SearchState) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(format!(
        "{SEARCH_PROMPT_PREFIX}{}_",
        state.query
    ))];
    if state.query.trim().is_empty() {
        lines.push(Line::from("Type to search workspace"));
        return lines;
    }

    if state.results.is_empty() {
        lines.push(Line::from(format!(
            "0 results for '{}'",
            state.query.trim()
        )));
        return lines;
    }

    lines.push(Line::from(format!("{} results", state.results.len())));
    for (index, result) in state.results.iter().enumerate() {
        let marker = if index == state.selected { ">" } else { " " };
        lines.push(build_search_result_line(marker, result, state.query.trim()));
    }
    lines
}

pub fn search_selection_from_line(line_index: usize, result_count: usize) -> Option<usize> {
    if line_index < SEARCH_HEADER_LINES {
        return None;
    }

    let result_index = line_index.saturating_sub(SEARCH_HEADER_LINES);
    (result_index < result_count).then_some(result_index)
}

fn build_search_result_line(marker: &str, result: &SearchMatch, query: &str) -> Line<'static> {
    let mut spans = vec![
        Span::raw(format!("{marker} ")),
        Span::raw(format!(
            "{}:{}:{} | ",
            result.relative_path, result.line_number, result.column
        )),
    ];
    spans.extend(highlight_query_matches(&result.preview, query));
    Line::from(spans)
}

fn highlight_query_matches(preview: &str, query: &str) -> Vec<Span<'static>> {
    if query.is_empty() {
        return vec![Span::raw(preview.to_string())];
    }

    let (preview_lower, original_starts, original_ends) = lowercase_byte_mapping(preview);
    let query_lower = query.to_lowercase();
    let mut spans = Vec::new();
    let mut current_lower_index = 0usize;
    let mut current_original_index = 0usize;

    while let Some(relative_match_index) = preview_lower[current_lower_index..].find(&query_lower) {
        let match_start = current_lower_index + relative_match_index;
        let match_end = match_start + query_lower.len();
        let original_match_start = original_starts[match_start];
        let original_match_end = original_ends[match_end.saturating_sub(1)];

        if original_match_start > current_original_index {
            spans.push(Span::raw(
                preview[current_original_index..original_match_start].to_string(),
            ));
        }

        spans.push(Span::styled(
            preview[original_match_start..original_match_end].to_string(),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ));
        current_lower_index = match_end;
        current_original_index = original_match_end;
    }

    if current_original_index < preview.len() {
        spans.push(Span::raw(preview[current_original_index..].to_string()));
    }

    if spans.is_empty() {
        spans.push(Span::raw(preview.to_string()));
    }

    spans
}

fn lowercase_byte_mapping(value: &str) -> (String, Vec<usize>, Vec<usize>) {
    let mut lowered = String::new();
    let mut original_starts = Vec::new();
    let mut original_ends = Vec::new();

    for (start, character) in value.char_indices() {
        let end = start + character.len_utf8();
        let lowered_character = character.to_lowercase().to_string();
        for _ in 0..lowered_character.len() {
            original_starts.push(start);
            original_ends.push(end);
        }
        lowered.push_str(&lowered_character);
    }

    (lowered, original_starts, original_ends)
}

fn search_selection_at_position(
    inner: Rect,
    scroll: usize,
    result_count: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    search_selection_from_line(line_index, result_count)
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

fn visit_directory(
    root: &Path,
    current: &Path,
    needle: &str,
    max_results: usize,
    results: &mut Vec<SearchMatch>,
) {
    if results.len() >= max_results {
        return;
    }

    let Ok(entries) = fs::read_dir(current) else {
        return;
    };

    let mut paths = entries
        .filter_map(|entry| entry.ok().map(|value| value.path()))
        .collect::<Vec<PathBuf>>();
    paths.sort();

    for path in paths {
        if results.len() >= max_results {
            return;
        }

        if path.is_dir() {
            let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if should_skip_directory(name) {
                continue;
            }
            visit_directory(root, &path, needle, max_results, results);
            continue;
        }

        visit_file(root, &path, needle, max_results, results);
    }
}

fn should_skip_directory(name: &str) -> bool {
    SEARCH_EXCLUDED_DIR_NAMES.contains(&name)
}

fn visit_file(
    root: &Path,
    path: &Path,
    needle: &str,
    max_results: usize,
    results: &mut Vec<SearchMatch>,
) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.len() > SEARCH_MAX_FILE_BYTES {
        return;
    }

    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let relative_path = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string();

    for (line_index, line) in content.lines().enumerate() {
        if results.len() >= max_results {
            return;
        }

        let lowered = line.to_lowercase();
        let Some(column) = lowered.find(needle) else {
            continue;
        };

        let preview = line.trim();
        results.push(SearchMatch {
            path: path.to_path_buf(),
            relative_path: relative_path.clone(),
            line_number: line_index + 1,
            column: column + 1,
            preview: preview.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn create_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let dir = std::env::current_dir()
            .expect("current dir should be available")
            .join("target")
            .join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    #[test]
    fn search_workspace_finds_case_insensitive_line_matches() {
        let root = create_test_dir("search-workspace");
        fs::write(root.join("main.rs"), "fn HelloWorld() {}\nlet value = 1;\n")
            .expect("fixture should be written");

        let results = search_workspace(&root, "hello", SEARCH_MAX_RESULTS);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].relative_path, "main.rs");
        assert_eq!(results[0].line_number, 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn search_workspace_skips_target_directory() {
        let root = create_test_dir("search-target-skip");
        let target_dir = root.join("target");
        fs::create_dir_all(&target_dir).expect("target dir should be created");
        fs::write(target_dir.join("ignored.txt"), "match me")
            .expect("ignored fixture should be written");

        let results = search_workspace(&root, "match", SEARCH_MAX_RESULTS);

        assert!(results.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_search_lines_shows_prompt_and_results() {
        let mut state = SearchState {
            query: "app".to_string(),
            results: vec![SearchMatch {
                path: PathBuf::from("src/app.rs"),
                relative_path: "src/app.rs".to_string(),
                line_number: 10,
                column: 4,
                preview: "pub struct App {".to_string(),
            }],
            selected: 0,
            scroll: 0,
            searched: true,
        };

        let lines = build_search_lines(&state);
        assert_eq!(lines[0].to_string(), "search: app_");
        assert!(lines[1].to_string().contains("1 results"));
        assert!(lines[2].to_string().contains("src/app.rs:10:4"));

        state.query.clear();
        let empty_lines = build_search_lines(&state);
        assert_eq!(empty_lines[1].to_string(), "Type to search workspace");
    }

    #[test]
    fn build_search_lines_highlights_query_matches_in_preview() {
        let state = SearchState {
            query: "hello".to_string(),
            results: vec![SearchMatch {
                path: PathBuf::from("src/main.rs"),
                relative_path: "src/main.rs".to_string(),
                line_number: 3,
                column: 8,
                preview: "say Hello hello".to_string(),
            }],
            selected: 0,
            scroll: 0,
            searched: true,
        };

        let lines = build_search_lines(&state);
        let highlighted_line = &lines[2];
        let highlighted_spans = highlighted_line
            .spans
            .iter()
            .filter(|span| span.style.fg == Some(Color::Green))
            .map(|span| span.content.as_ref().to_string())
            .collect::<Vec<String>>();

        assert_eq!(
            highlighted_spans,
            vec!["Hello".to_string(), "hello".to_string()]
        );
    }

    #[test]
    fn build_search_lines_highlights_unicode_preview_without_panicking() {
        let state = SearchState {
            query: "strasse".to_string(),
            results: vec![SearchMatch {
                path: PathBuf::from("src/main.rs"),
                relative_path: "src/main.rs".to_string(),
                line_number: 7,
                column: 1,
                preview: "StraSSE and straSSE".to_string(),
            }],
            selected: 0,
            scroll: 0,
            searched: true,
        };

        let line = build_search_lines(&state)
            .pop()
            .expect("result line should exist");

        assert!(line.to_string().contains("StraSSE and straSSE"));
    }

    #[test]
    fn search_selection_from_line_skips_header_lines() {
        assert_eq!(search_selection_from_line(0, 10), None);
        assert_eq!(search_selection_from_line(1, 10), None);
        assert_eq!(search_selection_from_line(2, 10), Some(0));
        assert_eq!(search_selection_from_line(4, 2), None);
    }
}
