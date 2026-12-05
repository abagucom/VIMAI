use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use walkdir::WalkDir;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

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
        "⌕"
    }

    fn command_label(&self) -> String {
        "Search".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 40 };
        let mut lines = Vec::new();
        let mut actions = Vec::new();

        let query_marker = if self.selected == 0 { "> " } else { "  " };
        let replace_marker = if self.selected == 1 { "> " } else { "  " };

        lines.push(format!("{}Search: {}_", query_marker, self.query));
        actions.push(SearchRowAction::SelectSearchInput);

        lines.push(format!("{}Replace: {}", replace_marker, self.replacement));
        actions.push(SearchRowAction::SelectReplaceInput);

        let flag_case = format!(
            "[Case-Insensitive: {}]",
            if self.case_insensitive { "ON" } else { "OFF" }
        );
        let flag_word = format!(
            "[Whole Word: {}]",
            if self.whole_word { "ON" } else { "OFF" }
        );
        let single_line = format!("  Flags: {} {}", flag_case, flag_word);

        if single_line.len() <= max_w {
            lines.push(single_line);
            actions.push(SearchRowAction::ToggleCaseOrWord);
        } else if format!("  Flags: {}", flag_case).len() <= max_w {
            lines.push(format!("  Flags: {}", flag_case));
            actions.push(SearchRowAction::ToggleCaseInsensitive);
            lines.push(format!("         {}", flag_word));
            actions.push(SearchRowAction::ToggleWholeWord);
        } else {
            lines.push("  Flags:".to_string());
            actions.push(SearchRowAction::Message);
            lines.push(format!("  {}", flag_case));
            actions.push(SearchRowAction::ToggleCaseInsensitive);
            lines.push(format!("  {}", flag_word));
            actions.push(SearchRowAction::ToggleWholeWord);
        }

        let sep = "─".repeat(max_w.max(10));
        lines.push(sep);
        actions.push(SearchRowAction::Separator);

        if self.results.is_empty() {
            if !self.query.is_empty() {
                lines.push("  No results found.".to_string());
                actions.push(SearchRowAction::Message);
            } else {
                let msg = "  Type query and press Enter to search.";
                if msg.len() > max_w && max_w >= 20 {
                    lines.push("  Type query and press Enter".to_string());
                    actions.push(SearchRowAction::Message);
                    lines.push("  to search.".to_string());
                    actions.push(SearchRowAction::Message);
                } else {
                    lines.push(msg.to_string());
                    actions.push(SearchRowAction::Message);
                }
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
                actions.push(SearchRowAction::OpenResult(i));
            }
        }

        if let Ok(mut lock) = self.row_actions.lock() {
            *lock = actions;
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let plain_lines = self.render_lines(width);
        let actions = self
            .row_actions
            .lock()
            .ok()
            .map(|a| a.clone())
            .unwrap_or_default();

        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let success_fg = Color::Rgb(102, 217, 142);
        let sel_bg = Color::Rgb(38, 66, 108);

        plain_lines
            .into_iter()
            .enumerate()
            .map(|(row_idx, line)| {
                let action = actions.get(row_idx).copied();
                match action {
                    Some(SearchRowAction::SelectSearchInput) => {
                        let is_sel = self.selected == 0;
                        let bg = if is_sel { Some(sel_bg) } else { None };
                        let mut marker_style = Style::default().fg(focus_fg).add_modifier(Modifier::BOLD);
                        let mut label_style = Style::default().fg(accent).add_modifier(Modifier::BOLD);
                        let mut val_style = Style::default().fg(if is_sel { focus_fg } else { primary_fg });
                        if let Some(b) = bg {
                            marker_style = marker_style.bg(b);
                            label_style = label_style.bg(b);
                            val_style = val_style.bg(b).add_modifier(Modifier::BOLD);
                        }
                        Line::from(vec![
                            Span::styled(if is_sel { "> " } else { "  " }, marker_style),
                            Span::styled("Search: ", label_style),
                            Span::styled(self.query.clone(), val_style),
                            Span::styled("_", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                        ])
                    }
                    Some(SearchRowAction::SelectReplaceInput) => {
                        let is_sel = self.selected == 1;
                        let bg = if is_sel { Some(sel_bg) } else { None };
                        let mut marker_style = Style::default().fg(focus_fg).add_modifier(Modifier::BOLD);
                        let mut label_style = Style::default().fg(accent).add_modifier(Modifier::BOLD);
                        let mut val_style = Style::default().fg(if is_sel { focus_fg } else { primary_fg });
                        if let Some(b) = bg {
                            marker_style = marker_style.bg(b);
                            label_style = label_style.bg(b);
                            val_style = val_style.bg(b).add_modifier(Modifier::BOLD);
                        }
                        Line::from(vec![
                            Span::styled(if is_sel { "> " } else { "  " }, marker_style),
                            Span::styled("Replace: ", label_style),
                            Span::styled(self.replacement.clone(), val_style),
                        ])
                    }
                    Some(SearchRowAction::ToggleCaseOrWord)
                    | Some(SearchRowAction::ToggleCaseInsensitive)
                    | Some(SearchRowAction::ToggleWholeWord) => {
                        let mut spans = Vec::new();
                        let mut rest = line.as_str();
                        if let Some(after_prefix) = rest.strip_prefix("  Flags: ") {
                            spans.push(Span::styled("  Flags: ", Style::default().fg(muted_fg)));
                            rest = after_prefix;
                        }
                        let ci_badge = format!(
                            "[Case-Insensitive: {}]",
                            if self.case_insensitive { "ON" } else { "OFF" }
                        );
                        let ww_badge = format!(
                            "[Whole Word: {}]",
                            if self.whole_word { "ON" } else { "OFF" }
                        );
                        if let Some(pos) = rest.find(&ci_badge) {
                            if pos > 0 {
                                spans.push(Span::raw(rest[..pos].to_string()));
                            }
                            let ci_style = if self.case_insensitive {
                                Style::default().fg(success_fg).add_modifier(Modifier::BOLD)
                            } else {
                                Style::default().fg(muted_fg)
                            };
                            spans.push(Span::styled(ci_badge.clone(), ci_style));
                            rest = &rest[pos + ci_badge.len()..];
                        }
                        if let Some(pos) = rest.find(&ww_badge) {
                            if pos > 0 {
                                spans.push(Span::raw(rest[..pos].to_string()));
                            }
                            let ww_style = if self.whole_word {
                                Style::default().fg(success_fg).add_modifier(Modifier::BOLD)
                            } else {
                                Style::default().fg(muted_fg)
                            };
                            let ww_len = ww_badge.len();
                            spans.push(Span::styled(ww_badge, ww_style));
                            rest = &rest[pos + ww_len..];
                        }
                        if !rest.is_empty() {
                            spans.push(Span::styled(rest.to_string(), Style::default().fg(muted_fg)));
                        }
                        Line::from(spans)
                    }
                    Some(SearchRowAction::Separator) => {
                        Line::from(Span::styled(line, Style::default().fg(border_fg)))
                    }
                    Some(SearchRowAction::Message) => {
                        let style = if line.contains("No results") {
                            Style::default().fg(Color::Rgb(255, 203, 107))
                        } else {
                            Style::default().fg(muted_fg)
                        };
                        Line::from(Span::styled(line, style))
                    }
                    Some(SearchRowAction::OpenResult(res_idx)) => {
                        let is_sel = self.selected == 2 + res_idx;
                        if let Some(res) = self.results.get(res_idx) {
                            let file_name = res
                                .file
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let row_bg = if is_sel { Some(sel_bg) } else { None };
                            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
                            let mut spans = vec![
                                Span::styled(
                                    if is_sel { "> " } else { "  " },
                                    apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                                ),
                                Span::styled(
                                    file_name,
                                    apply_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                                ),
                                Span::styled(
                                    format!(":{}", res.line_number),
                                    apply_bg(Style::default().fg(focus_fg)),
                                ),
                                Span::styled(" - ", apply_bg(Style::default().fg(muted_fg))),
                            ];
                            spans.extend(highlight_query_spans(
                                &res.line_text,
                                &self.query,
                                self.case_insensitive,
                                apply_bg(Style::default().fg(primary_fg)),
                                apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
                            ));
                            Line::from(spans)
                        } else {
                            Line::from(Span::styled(line, Style::default().fg(primary_fg)))
                        }
                    }
                    None => Line::from(Span::styled(line, Style::default().fg(primary_fg))),
                }
            })
            .collect()
    }

    fn selected_index(&self) -> Option<usize> {
        if let Ok(actions) = self.row_actions.lock() {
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
        } else {
            Some(self.selected)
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

        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('u') {
            if self.selected == 0 {
                self.query.clear();
                self.execute_search();
            } else if self.selected == 1 {
                self.replacement.clear();
            }
            return Vec::new();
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
                KeyCode::Home => {
                    self.selected = if self.results.is_empty() { 0 } else { 2 };
                    return Vec::new();
                }
                KeyCode::End => {
                    let total = 2 + self.results.len();
                    self.selected = total.saturating_sub(1);
                    return Vec::new();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(8);
                    return Vec::new();
                }
                KeyCode::PageDown => {
                    let total = 2 + self.results.len();
                    if total > 0 {
                        self.selected = (self.selected + 8).min(total - 1);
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
        let action = self
            .row_actions
            .lock()
            .ok()
            .and_then(|a| a.get(row).copied());

        match action {
            Some(SearchRowAction::SelectSearchInput) => {
                self.selected = 0;
                Vec::new()
            }
            Some(SearchRowAction::SelectReplaceInput) => {
                self.selected = 1;
                Vec::new()
            }
            Some(SearchRowAction::ToggleCaseInsensitive) => {
                self.case_insensitive = !self.case_insensitive;
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::ToggleWholeWord) => {
                self.whole_word = !self.whole_word;
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::ToggleCaseOrWord) => {
                if col > 26 {
                    self.whole_word = !self.whole_word;
                } else {
                    self.case_insensitive = !self.case_insensitive;
                }
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::OpenResult(res_idx)) => {
                self.selected = 2 + res_idx;
                self.execute_by_index(self.selected, config)
            }
            Some(SearchRowAction::Separator) | Some(SearchRowAction::Message) => Vec::new(),
            None => {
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
        }
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        self.execute_search();
    }
}

fn highlight_query_spans(
    text: &str,
    query: &str,
    case_insensitive: bool,
    base_style: ratatui::style::Style,
    match_style: ratatui::style::Style,
) -> Vec<ratatui::text::Span<'static>> {
    use ratatui::text::Span;
    if query.is_empty() {
        return vec![Span::styled(text.to_string(), base_style)];
    }
    let hay = if case_insensitive {
        text.to_lowercase()
    } else {
        text.to_string()
    };
    let needle = if case_insensitive {
        query.to_lowercase()
    } else {
        query.to_string()
    };
    if needle.is_empty() {
        return vec![Span::styled(text.to_string(), base_style)];
    }
    let mut spans = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = hay[cursor..].find(&needle) {
        let abs = cursor + rel;
        if abs > cursor {
            spans.push(Span::styled(text[cursor..abs].to_string(), base_style));
        }
        let end = abs + needle.len();
        if end <= text.len() && text.is_char_boundary(abs) && text.is_char_boundary(end) {
            spans.push(Span::styled(text[abs..end].to_string(), match_style));
            cursor = end;
        } else {
            break;
        }
    }
    if cursor < text.len() {
        spans.push(Span::styled(text[cursor..].to_string(), base_style));
    }
    if spans.is_empty() {
        spans.push(Span::styled(text.to_string(), base_style));
    }
    spans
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
