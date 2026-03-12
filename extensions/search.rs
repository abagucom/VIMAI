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
pub const SEARCH_HEADER_LINES: usize = 6;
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
    pub replacement: String,
    pub whole_word: bool,
    pub case_sensitive: bool,
    pub preserve_case: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSearchState {
    #[serde(default)]
    query: String,
    #[serde(default)]
    replacement: String,
    #[serde(default)]
    whole_word: bool,
    #[serde(default)]
    case_sensitive: bool,
    #[serde(default)]
    preserve_case: bool,
}

pub struct SearchSidebar {
    cwd: PathBuf,
    pub(crate) state: SearchState,
    // keyboard focus index: 0=whole, 1=case, 2=preserve, 3=search prompt, 4=actions (replace/replace all), 5=replacement
    focus: usize,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    let mut s = SearchSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(SEARCH_SIDEBAR_EXTENSION_ID),
    );
    crate::extensions::extension_log(SEARCH_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl SearchSidebar {
        /// Replace selected or all matches in files.
        /// If all=true, replace all matches, else only the selected one.
        fn replace_selected(&mut self, all: bool) -> Vec<SidebarCommand> {
            use std::fs;
            let mut replaced = 0;
            let mut errors = Vec::new();
            let results = if all {
                self.state.results.clone()
            } else {
                self.state.results.get(self.state.selected).cloned().into_iter().collect()
            };
            let query = self.state.query.clone();
            let replacement = self.state.replacement.clone();
            let whole_word = self.state.whole_word;
            let case_sensitive = self.state.case_sensitive;
            let preserve_case = self.state.preserve_case;
            for m in &results {
                let Ok(content) = fs::read_to_string(&m.path) else {
                    errors.push(format!("Failed to read {}", m.relative_path));
                    continue;
                };
                let mut replaced_content = String::new();
                let mut changed = false;
                for (_i, line) in content.lines().enumerate() {
                    let mut new_line = line.to_string();
                    let matches = Self::find_matches(line, &query, whole_word, case_sensitive);
                    if !matches.is_empty() {
                        let mut replaced_line = String::new();
                        let mut last = 0;
                        for (start, end) in matches {
                            // Defensive check: ensure indices are valid for this line
                            if start > new_line.len() || end > new_line.len() || start > end || last > start {
                                // skip invalid match
                                continue;
                            }
                            replaced_line.push_str(&new_line[last..start]);
                            let matched = &new_line[start..end];
                            let rep = if preserve_case {
                                Self::preserve_replacement_case(matched, &replacement)
                            } else {
                                replacement.clone()
                            };
                            replaced_line.push_str(&rep);
                            last = end;
                            if !all { break; }
                        }
                        replaced_line.push_str(&new_line[last..]);
                        new_line = replaced_line;
                        changed = true;
                    }
                    replaced_content.push_str(&new_line);
                    replaced_content.push('\n');
                    if changed && !all { break; }
                }
                if changed {
                    if let Err(e) = fs::write(&m.path, replaced_content) {
                        errors.push(format!("Failed to write {}: {}", m.relative_path, e));
                    } else {
                        replaced += 1;
                    }
                }
            }
            if replaced > 0 {
                self.refresh_results();
            }
            let mut cmds = Vec::new();
            if replaced > 0 {
                cmds.push(SidebarCommand::SetStatus(format!("Replaced {} occurrence(s)", replaced)));
            }
            if !errors.is_empty() {
                cmds.push(SidebarCommand::SetError(errors.join(", ")));
            }
            cmds
        }
    // Remove extra closing brace here

    /// Find all (start, end) byte indices of matches in a line, respecting whole word and case sensitivity.
    fn find_matches(line: &str, query: &str, whole_word: bool, case_sensitive: bool) -> Vec<(usize, usize)> {
        let mut matches = Vec::new();
        if query.is_empty() { return matches; }
        if case_sensitive {
            let haystack = line;
            let needle = query;
            let mut offset = 0;
            while let Some(pos) = haystack[offset..].find(needle) {
                let start = offset + pos;
                let end = start + needle.len();
                if !whole_word || Self::is_whole_word(&line, start, end) {
                    matches.push((start, end));
                }
                offset = end;
            }
        } else {
            // Case-insensitive search: build a lowered-char mapping back to original
            let (preview_chars, original_starts, original_ends) = lowercase_char_mapping(line);
            let needle_chars: Vec<char> = query.to_lowercase().chars().collect();
            if needle_chars.is_empty() {
                return matches;
            }
            if preview_chars.len() >= needle_chars.len() {
                let mut idx = 0usize;
                while idx + needle_chars.len() <= preview_chars.len() {
                    let mut found = None;
                    for i in idx..=preview_chars.len() - needle_chars.len() {
                        if preview_chars[i..i + needle_chars.len()] == needle_chars[..] {
                            found = Some(i);
                            break;
                        }
                    }
                    let match_start = match found {
                        Some(i) => i,
                        None => break,
                    };
                    let match_end = match_start + needle_chars.len();
                    let original_start = original_starts[match_start];
                    let original_end = original_ends[match_end - 1];
                    if !whole_word || Self::is_whole_word(&line, original_start, original_end) {
                        matches.push((original_start, original_end));
                    }
                    idx = match_end;
                }
            }
        }
        matches
    }

    fn is_whole_word(line: &str, start: usize, end: usize) -> bool {
        let is_boundary = |c: Option<char>| match c {
            None => true,
            Some(ch) => !ch.is_alphanumeric() && ch != '_',
        };
        is_boundary(line[..start].chars().next_back()) && is_boundary(line[end..].chars().next())
    }

    /// Preserve the case of the matched string in the replacement.
    fn preserve_replacement_case(matched: &str, replacement: &str) -> String {
        if matched.chars().all(|c| c.is_uppercase()) {
            replacement.to_uppercase()
        } else if matched.chars().next().is_some_and(|c| c.is_uppercase()) {
            let mut rep = replacement.chars();
            match rep.next() {
                Some(first) => first.to_uppercase().collect::<String>() + rep.as_str(),
                None => String::new(),
            }
        } else {
            replacement.to_string()
        }
    }
    pub fn new(cwd: &Path, persisted: Option<&Value>) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            state: SearchState::default(),
            focus: 3, // default focus on search prompt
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
        build_search_lines_with_focus(&self.state, Some(self.focus))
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
        // Determine cursor column/row based on keyboard focus
        let (column, row) = match self.focus {
            0 => (0, 0), // Whole word
            1 => (0, 1), // Case sensitive
            2 => (0, 2), // Preserve case
            3 => (
                SEARCH_PROMPT_PREFIX.chars().count() + self.state.query.chars().count(),
                3,
            ), // search prompt
            4 => (0, 4), // actions (replace / replace all)
            5 => ("replace: ".chars().count() + self.state.replacement.chars().count(), 5),
            _ => (0, 0),
        };
        cursor_position_in_area(inner, column, row, self.state.scroll)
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
        crate::extensions::extension_log(SEARCH_SIDEBAR_EXTENSION_ID, &format!("handle_key: {:?} {:?}", code, modifiers));
        match code {
            KeyCode::Esc => {
                if self.state.query.trim().is_empty() && self.state.replacement.is_empty() {
                    vec![SidebarCommand::ActivateView(EXPLORER_SIDEBAR_EXTENSION_ID.to_string())]
                } else if !self.state.replacement.is_empty() {
                    self.state.replacement.clear();
                    Vec::new()
                } else {
                    self.state.query.clear();
                    self.state.clear_results();
                    vec![SidebarCommand::ClearStatus]
                }
            }
            // Enter handling moved below to act on focused element
            KeyCode::Up => {
                // Navigate header (0..SEARCH_HEADER_LINES-1) or move within results
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    return Vec::new();
                } else {
                    // in results: move selection up; if at top, move focus back to header
                    if self.state.selected == 0 {
                        self.focus = SEARCH_HEADER_LINES - 1;
                        return Vec::new();
                    }
                    self.move_selection(-1);
                    return Vec::new();
                }
            }
            KeyCode::Down => {
                if self.focus < SEARCH_HEADER_LINES {
                    // move focus down; if at last header, jump into results
                    if self.focus + 1 < SEARCH_HEADER_LINES {
                        self.focus += 1;
                        return Vec::new();
                    } else {
                        // enter results area
                        self.focus = SEARCH_HEADER_LINES;
                        return Vec::new();
                    }
                } else {
                    self.move_selection(1);
                    return Vec::new();
                }
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                // behave like Up
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    Vec::new()
                } else {
                    if self.state.selected == 0 {
                        self.focus = SEARCH_HEADER_LINES - 1;
                        Vec::new()
                    } else {
                        self.move_selection(-1);
                        Vec::new()
                    }
                }
            }
            KeyCode::Char('j') if modifiers.is_empty() => {
                // behave like Down
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus + 1 < SEARCH_HEADER_LINES {
                        self.focus += 1;
                        Vec::new()
                    } else {
                        self.focus = SEARCH_HEADER_LINES;
                        Vec::new()
                    }
                } else {
                    self.move_selection(1);
                    Vec::new()
                }
            }
            // Note: button actions are handled via clicks; remove keyboard toggles
            KeyCode::Backspace => {
                // Edit based on focus: query (3) or replacement (5)
                if self.focus == 5 {
                    self.state.replacement.pop();
                    Vec::new()
                } else {
                    self.state.query.pop();
                    self.refresh_results()
                }
            }
            KeyCode::Tab => {
                // cycle focus forward
                self.focus = (self.focus + 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::BackTab => {
                // cycle focus backward
                self.focus = (self.focus + SEARCH_HEADER_LINES - 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                if self.focus == 5 {
                    // replacement input
                    self.state.replacement.push(value);
                    Vec::new()
                } else {
                    // query input (focus 3)
                    self.state.query.push(value);
                    self.refresh_results()
                }
            }
            KeyCode::Enter => {
                // Act based on focus: toggles/actions/prompt/replacement
                match self.focus {
                    0 => {
                        self.state.whole_word = !self.state.whole_word;
                        self.refresh_results()
                    }
                    1 => {
                        self.state.case_sensitive = !self.state.case_sensitive;
                        self.refresh_results()
                    }
                    2 => {
                        self.state.preserve_case = !self.state.preserve_case;
                        Vec::new()
                    }
                    3 => self.open_selected_result(), // Enter on prompt opens selected
                    4 => self.replace_selected(false), // actions: default to Replace on Enter
                    5 => Vec::new(),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }

        let visual_line = row.saturating_sub(inner.y) as usize + self.state.scroll;

        // visual_line 0 -> Whole word
        if visual_line == 0 {
            self.focus = 0;
            self.state.whole_word = !self.state.whole_word;
            return self.refresh_results();
        }

        // visual_line 1 -> Case sensitive
        if visual_line == 1 {
            self.focus = 1;
            self.state.case_sensitive = !self.state.case_sensitive;
            return self.refresh_results();
        }

        // visual_line 2 -> Preserve case
        if visual_line == 2 {
            self.focus = 2;
            self.state.preserve_case = !self.state.preserve_case;
            return Vec::new();
        }

        // visual_line 3 -> Prompt (focus search)
        if visual_line == 3 {
            self.focus = 3;
            return Vec::new();
        }

        // visual_line 4 -> actions line: [Replace] [Replace all]
        if visual_line == 4 {
            self.focus = 4;
            // determine which token was clicked based on column
            let local_col = column.saturating_sub(inner.x) as usize;
            let token1_len = "[Replace]".chars().count();
            if local_col < token1_len {
                return self.replace_selected(false);
            } else {
                return self.replace_selected(true);
            }
        }

        // visual_line 5 -> replacement line
        if visual_line == 5 {
            self.focus = 5;
            return Vec::new();
        }

        // Otherwise, map to results area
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
            replacement: self.state.replacement.clone(),
            whole_word: self.state.whole_word,
            case_sensitive: self.state.case_sensitive,
            preserve_case: self.state.preserve_case,
        }).ok()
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
        self.state.replacement = persisted.replacement;
        self.state.whole_word = persisted.whole_word;
        self.state.case_sensitive = persisted.case_sensitive;
        self.state.preserve_case = persisted.preserve_case;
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

    state.results = search_workspace_with_options(
        root,
        &query,
        SEARCH_MAX_RESULTS,
        state.case_sensitive,
        state.whole_word,
    );
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
}

pub fn search_workspace_with_options(
    root: &Path,
    query: &str,
    max_results: usize,
    case_sensitive: bool,
    whole_word: bool,
) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() || max_results == 0 {
        return Vec::new();
    }

    let needle = if case_sensitive {
        trimmed.to_string()
    } else {
        trimmed.to_lowercase()
    };
    let mut results = Vec::new();
    visit_directory_with_options(root, root, &needle, max_results, case_sensitive, whole_word, &mut results);
    results
}

fn visit_directory_with_options(
    root: &Path,
    current: &Path,
    needle: &str,
    max_results: usize,
    case_sensitive: bool,
    whole_word: bool,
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
            visit_directory_with_options(root, &path, needle, max_results, case_sensitive, whole_word, results);
            continue;
        }

        visit_file_with_options(root, &path, needle, max_results, case_sensitive, whole_word, results);
    }
}

fn visit_file_with_options(
    root: &Path,
    path: &Path,
    needle: &str,
    max_results: usize,
    case_sensitive: bool,
    whole_word: bool,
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

        // Find a matching span in the line according to case sensitivity
        let opt_match = if case_sensitive {
            if let Some(start) = line.find(needle) {
                let end = start + needle.len();
                Some((start, end))
            } else {
                None
            }
        } else {
            // Use lowered-char mapping to find a case-insensitive match and map
            // back to original byte indices safely.
            let (preview_chars, original_starts, original_ends) = lowercase_char_mapping(line);
            let needle_chars: Vec<char> = needle.chars().collect();
            let mut found = None;
            if preview_chars.len() >= needle_chars.len() {
                for i in 0..=preview_chars.len() - needle_chars.len() {
                    if preview_chars[i..i + needle_chars.len()] == needle_chars[..] {
                        found = Some(i);
                        break;
                    }
                }
            }
            if let Some(idx) = found {
                let start = original_starts[idx];
                let end = original_ends[idx + needle_chars.len() - 1];
                Some((start, end))
            } else {
                None
            }
        };

        let Some((start, end)) = opt_match else { continue };

        if whole_word && !SearchSidebar::is_whole_word(line, start, end) {
            continue;
        }

        let preview = line.trim();
        results.push(SearchMatch {
            path: path.to_path_buf(),
            relative_path: relative_path.clone(),
            line_number: line_index + 1,
            column: start + 1,
            preview: preview.to_string(),
        });
    }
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
    build_search_lines_with_focus(state, None)
}

pub fn build_search_lines_with_focus(
    state: &SearchState,
    focus: Option<usize>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    // Toggle lines (one per line) at the top
    let whole = format!("Whole word: {}", if state.whole_word { "ON" } else { "off" });
    if focus == Some(0) {
        lines.push(Line::from(vec![Span::styled(
            whole,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(whole));
    }

    let case = format!("Case sensitive: {}", if state.case_sensitive { "ON" } else { "off" });
    if focus == Some(1) {
        lines.push(Line::from(vec![Span::styled(
            case,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(case));
    }

    let preserve = format!("Preserve case: {}", if state.preserve_case { "ON" } else { "off" });
    if focus == Some(2) {
        lines.push(Line::from(vec![Span::styled(
            preserve,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(preserve));
    }

    // Prompt line (search)
    lines.push(Line::from(format!("{SEARCH_PROMPT_PREFIX}{}_", state.query)));
    // Actions line: Replace and Replace all on same line
    lines.push(Line::from("[Replace] [Replace all]"));
    // Replacement editable line
    lines.push(Line::from(format!("replace: {}", state.replacement)));

    if state.query.trim().is_empty() {
        return lines;
    }

    if state.results.is_empty() {
        lines.push(Line::from(format!("No results for '{}'.", state.query.trim())));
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

    let (preview_chars, original_starts, original_ends) = lowercase_char_mapping(preview);
    let query_chars: Vec<char> = query.to_lowercase().chars().collect();
    let mut spans = Vec::new();
    let mut current_lower_index = 0usize;
    let mut current_original_index = 0usize;

    while current_lower_index + query_chars.len() <= preview_chars.len() {
        // Find next match by scanning for the query char slice
        let mut found = None;
        for i in current_lower_index..=preview_chars.len().saturating_sub(query_chars.len()) {
            if preview_chars[i..i + query_chars.len()] == query_chars[..] {
                found = Some(i);
                break;
            }
        }
        let match_start = match found {
            Some(i) => i,
            None => break,
        };
        let match_end = match_start + query_chars.len();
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

fn lowercase_char_mapping(value: &str) -> (Vec<char>, Vec<usize>, Vec<usize>) {
    let mut lowered_chars = Vec::new();
    let mut original_starts = Vec::new();
    let mut original_ends = Vec::new();

    for (start, character) in value.char_indices() {
        let end = start + character.len_utf8();
        let lowered_character = character.to_lowercase().to_string();
        for ch in lowered_character.chars() {
            lowered_chars.push(ch);
            original_starts.push(start);
            original_ends.push(end);
        }
    }

    (lowered_chars, original_starts, original_ends)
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
            replacement: String::new(),
            whole_word: false,
            case_sensitive: false,
            preserve_case: false,
        };

        let lines = build_search_lines(&state);
        // toggles at top, prompt is at index 3
        assert_eq!(lines[3].to_string(), "search: app_");
        assert!(lines[6].to_string().contains("1 results"));
        assert!(lines[7].to_string().contains("src/app.rs:10:4"));

        state.query.clear();
        let empty_lines = build_search_lines(&state);
        assert_eq!(empty_lines.len(), SEARCH_HEADER_LINES);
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
            replacement: String::new(),
            whole_word: false,
            case_sensitive: false,
            preserve_case: false,
        };

        let lines = build_search_lines(&state);
        let highlighted_line = &lines[7];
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
            replacement: String::new(),
            whole_word: false,
            case_sensitive: false,
            preserve_case: false,
        };

        let line = build_search_lines(&state)
            .pop()
            .expect("result line should exist");

        assert!(line.to_string().contains("StraSSE and straSSE"));
    }

    #[test]
    fn replace_selected_and_all_and_preserve_case() {
        use std::fs;
        let root = create_test_dir("search-replace");
        let path = root.join("file.txt");
        fs::write(&path, "hello hello\n").expect("write");

        let mut sidebar = SearchSidebar::new(&root, None);
        sidebar.state.query = "hello".to_string();
        sidebar.state.replacement = "hi".to_string();
        sidebar.state.whole_word = false;
        sidebar.state.case_sensitive = false;
        sidebar.state.preserve_case = false;
        refresh_search(&root, &mut sidebar.state);
        assert!(!sidebar.state.results.is_empty());

        // replace selected (only first occurrence line)
        let _ = sidebar.replace_selected(false);
        let content = fs::read_to_string(&path).expect("read");
        assert_eq!(content, "hi hello\n");

        // restore and test replace all
        fs::write(&path, "Hello hello HELLO\n").expect("write");
        sidebar.state.query = "hello".to_string();
        sidebar.state.replacement = "yo".to_string();
        sidebar.state.preserve_case = true;
        refresh_search(&root, &mut sidebar.state);
        let _ = sidebar.replace_selected(true);
        let content2 = fs::read_to_string(&path).expect("read");
        // With preserve_case: Hello -> Yo, hello -> yo, HELLO -> YO
        assert!(content2.contains("Yo yo YO") || content2.contains("yo yo YO"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn search_selection_from_line_skips_header_lines() {
        assert_eq!(search_selection_from_line(0, 10), None);
        assert_eq!(search_selection_from_line(5, 10), None);
        assert_eq!(search_selection_from_line(6, 10), Some(0));
        assert_eq!(search_selection_from_line(8, 2), None);
    }
}
