// VIMAI Search Extension - Pipeline Based
use std::{
    any::Any,
    path::{Path, PathBuf},
    collections::HashMap,
    process::Command,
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

pub const SEARCH_SIDEBAR_EXTENSION_ID: &str = "search";
pub const SIDEBAR_NAV_ORDER: usize = 10;

pub const SEARCH_MAX_RESULTS: usize = 300;
pub const SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const SEARCH_HEADER_LINES: usize = 6;
pub const SEARCH_EXCLUDED_DIR_NAMES: [&str; 2] = [".git", "target"];
pub const SEARCH_PROMPT_PREFIX: &str = "search: ";

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SearchFlagsConfig {
    pub case_insensitive: String,
    pub whole_word: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SearchCommandsConfig {
    pub search: Vec<String>,
    pub replace: Vec<String>,
    pub replace_all: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SearchConfig {
    pub commands: SearchCommandsConfig,
    pub flags: SearchFlagsConfig,
}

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
    focus: usize,
    config: SearchConfig,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let search_config = if let Some(config_val) = config.extension_configs.get(SEARCH_SIDEBAR_EXTENSION_ID) {
        serde_json::from_value(config_val.clone()).unwrap_or_default()
    } else {
        SearchConfig::default()
    };
    let s = SearchSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(SEARCH_SIDEBAR_EXTENSION_ID),
        search_config,
    );
    crate::extensions::extension_log(SEARCH_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl SearchSidebar {
        
        
        fn replace_selected(&mut self, all: bool) -> Vec<SidebarCommand> {
        let mut replaced = 0;
        let mut errors = Vec::new();
        
        let mut envs = HashMap::new();
        envs.insert("QUERY".to_string(), self.state.query.clone());
        envs.insert("REPLACEMENT".to_string(), self.state.replacement.clone());
        
        let mut flags = String::new();
        if !self.state.case_sensitive {
            flags.push_str(&self.config.flags.case_insensitive);
            flags.push(' ');
        }
        if self.state.whole_word {
            flags.push_str(&self.config.flags.whole_word);
            flags.push(' ');
        }
        flags = flags.trim().to_string();
        envs.insert("FLAGS".to_string(), flags);

        if all {
            if self.config.commands.replace_all.is_empty() {
                return vec![SidebarCommand::SetError("No replace_all command configured in vimai.toml".to_string())];
            }
            match execute_pipeline_with_env(&self.config.commands.replace_all, None, &envs) {
                Ok(_) => replaced = 1, 
                Err(e) => errors.push(format!("Failed to replace all: {}", e)),
            }
        } else {
            let Some(m) = self.state.results.get(self.state.selected) else {
                return vec![SidebarCommand::SetError("No result selected".to_string())];
            };
            if self.config.commands.replace.is_empty() {
                return vec![SidebarCommand::SetError("No replace command configured in vimai.toml".to_string())];
            }
            envs.insert("FILE".to_string(), m.path.to_string_lossy().to_string());
            match execute_pipeline_with_env(&self.config.commands.replace, None, &envs) {
                Ok(_) => replaced = 1,
                Err(e) => errors.push(format!("Failed to replace in {}: {}", m.relative_path, e)),
            }
        }

        if replaced > 0 {
            self.refresh_results();
        }
        let mut cmds = Vec::new();
        if replaced > 0 {
            cmds.push(SidebarCommand::SetStatus("Replace operation completed".to_string()));
        }
        if !errors.is_empty() {
            cmds.push(SidebarCommand::SetError(errors.join(", ")));
        }
        cmds
    }
    

    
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
    pub fn new(cwd: &Path, persisted: Option<&Value>, config: SearchConfig) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            state: SearchState::default(),
            focus: 3, 
            config,
        };
        sidebar.restore_state(cwd, persisted);
        sidebar
    }

    fn refresh_results(&mut self) -> Vec<SidebarCommand> {
        refresh_search(&self.cwd, &mut self.state, &self.config);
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
                focus: true,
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

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        build_search_lines_with_focus(&self.state, Some(self.focus))
    }

    fn scroll(&self) -> usize {
        self.state.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        let inner_height = inner.height as usize;
        let _scrolloff = 2;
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
        
        let (column, row) = match self.focus {
            0 => (0, 0), 
            1 => (0, 1), 
            2 => (0, 2), 
            3 => (
                SEARCH_PROMPT_PREFIX.chars().count() + self.state.query.chars().count(),
                3,
            ), 
            4 => (0, 4), 
            5 => ("replace: ".chars().count() + self.state.replacement.chars().count(), 5),
            _ => (0, 0),
        };
        cursor_position_in_area(inner, column, row, self.state.scroll)
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec!["Search: type to search, j/k or arrows move, Enter opens selected result".to_string()]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &crate::config::Config,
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
            
            KeyCode::Up => {
                
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    Vec::new()
                } else if self.state.selected == 0 {
                    self.focus = SEARCH_HEADER_LINES - 1;
                    Vec::new()
                } else {
                    self.move_selection(-1);
                    Vec::new()
                }
            }
            KeyCode::Down => {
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
            KeyCode::Char('k') if modifiers.is_empty() => {
                
                if self.focus < SEARCH_HEADER_LINES {
                    if self.focus > 0 {
                        self.focus -= 1;
                    }
                    Vec::new()
                } else if self.state.selected == 0 {
                    self.focus = SEARCH_HEADER_LINES - 1;
                    Vec::new()
                } else {
                    self.move_selection(-1);
                    Vec::new()
                }
            }
            KeyCode::Char('j') if modifiers.is_empty() => {
                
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
            
            KeyCode::Backspace => {
                
                if self.focus == 5 {
                    self.state.replacement.pop();
                    Vec::new()
                } else {
                    self.state.query.pop();
                    self.refresh_results()
                }
            }
            KeyCode::Tab => {
                
                self.focus = (self.focus + 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::BackTab => {
                
                self.focus = (self.focus + SEARCH_HEADER_LINES - 1) % SEARCH_HEADER_LINES;
                Vec::new()
            }
            KeyCode::Char(value) if is_plain_text_input(modifiers) && !value.is_control() => {
                if self.focus == 5 {
                    
                    self.state.replacement.push(value);
                    Vec::new()
                } else {
                    
                    self.state.query.push(value);
                    self.refresh_results()
                }
            }
            KeyCode::Enter => {
                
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
                    3 => self.open_selected_result(), 
                    4 => self.replace_selected(false), 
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

        
        if visual_line == 0 {
            self.focus = 0;
            self.state.whole_word = !self.state.whole_word;
            return self.refresh_results();
        }

        
        if visual_line == 1 {
            self.focus = 1;
            self.state.case_sensitive = !self.state.case_sensitive;
            return self.refresh_results();
        }

        
        if visual_line == 2 {
            self.focus = 2;
            self.state.preserve_case = !self.state.preserve_case;
            return Vec::new();
        }

        
        if visual_line == 3 {
            self.focus = 3;
            return Vec::new();
        }

        
        if visual_line == 4 {
            self.focus = 4;
            
            let local_col = column.saturating_sub(inner.x) as usize;
            let token1_len = "[Replace]".chars().count();
            if local_col < token1_len {
                return self.replace_selected(false);
            } else {
                return self.replace_selected(true);
            }
        }

        
        if visual_line == 5 {
            self.focus = 5;
            return Vec::new();
        }

        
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
            refresh_search(&self.cwd, &mut self.state, &self.config);
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn parse_grep_line(line: &str, root: &Path) -> Option<SearchMatch> {
    let first_colon = line.find(':')?;
    let second_colon = line[first_colon + 1..].find(':')? + first_colon + 1;
    
    let path_str = &line[..first_colon];
    let line_str = &line[first_colon + 1..second_colon];
    let preview = line[second_colon + 1..].trim();
    
    let line_num = line_str.parse::<usize>().ok()?;
    
    let path = if path_str.starts_with("./") {
        root.join(&path_str[2..])
    } else if path_str.starts_with("/") {
        PathBuf::from(path_str)
    } else {
        root.join(path_str)
    };
    
    Some(SearchMatch {
        path,
        relative_path: path_str.to_string(),
        line_number: line_num,
        column: 1,
        preview: preview.to_string(),
    })
}

fn execute_pipeline_with_env(
    pipeline: &[String],
    initial_arg: Option<String>,
    envs: &HashMap<String, String>,
) -> Result<String, String> {
    let mut last_stdout: Option<Vec<u8>> = None;

    for (i, cmd_str) in pipeline.iter().enumerate() {
        let mut cmd_to_run = cmd_str.clone();
        for (k, v) in envs {
            cmd_to_run = cmd_to_run.replace(&format!("${}", k), v);
        }
        
        let parts = shell_words::split(&cmd_to_run).map_err(|e: shell_words::ParseError| e.to_string())?;
        let mut cmd = Command::new(&parts[0]);
        cmd.args(&parts[1..]);
        
        if i == 0 {
            if let Some(arg) = &initial_arg {
                cmd.arg(arg);
            }
        }

        if let Some(input) = last_stdout {
            cmd.stdin(std::process::Stdio::piped());
            cmd.stdout(std::process::Stdio::piped());
            let mut child = cmd.spawn().map_err(|e: std::io::Error| e.to_string())?;
            
            use std::io::Write;
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(&input).map_err(|e: std::io::Error| e.to_string())?;
            }
            
            let output = child.wait_with_output().map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        } else {
            cmd.stdout(std::process::Stdio::piped());
            let output = cmd.output().map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        }
    }

    Ok(String::from_utf8_lossy(&last_stdout.unwrap_or_default()).to_string())
}

impl SearchState {
    pub fn clear_results(&mut self) {
        self.results.clear();
        self.selected = 0;
        self.scroll = 0;
        self.searched = false;
    }
}

pub fn refresh_search(root: &Path, state: &mut SearchState, config: &SearchConfig) {
    let query = state.query.trim();
    if query.is_empty() {
        state.clear_results();
        return;
    }

    let mut envs = HashMap::new();
    envs.insert("QUERY".to_string(), query.to_string());
    
    let mut flags = String::new();
    if !state.case_sensitive {
        flags.push_str(&config.flags.case_insensitive);
        flags.push(' ');
    }
    if state.whole_word {
        flags.push_str(&config.flags.whole_word);
        flags.push(' ');
    }
    flags = flags.trim().to_string();
    envs.insert("FLAGS".to_string(), flags);

    let output = execute_pipeline_with_env(&config.commands.search, None, &envs);
    state.results.clear();
    if let Ok(output_str) = output {
        for line in output_str.lines() {
             if let Some(m) = parse_grep_line(line, root) {
                 state.results.push(m);
             }
        }
    }
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
}

pub fn build_search_lines_with_focus(
    state: &SearchState,
    focus: Option<usize>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    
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

    lines.push(Line::from(format!("{SEARCH_PROMPT_PREFIX}{}_", state.query)));
    lines.push(Line::from("[Replace] [Replace all]"));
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

fn should_skip_directory(name: &str) -> bool {
    SEARCH_EXCLUDED_DIR_NAMES.contains(&name)
}
