use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

pub struct FileSearchPlugin {
    pub cwd: PathBuf,
    pub roots: Vec<PathBuf>,
    pub query: String,
    pub selected: usize,
    pub matched_files: Vec<PathBuf>,
}

impl FileSearchPlugin {
    pub fn new(cwd: &Path) -> Self {
        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            query: String::new(),
            selected: 0,
            matched_files: Vec::new(),
        };
        plugin.refresh_files();
        plugin
    }

    pub fn refresh_files(&mut self) {
        self.matched_files.clear();
        let query_lower = self.query.to_lowercase();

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
                    let path_str = path.to_string_lossy().to_lowercase();
                    if query_lower.is_empty() || path_str.contains(&query_lower) {
                        self.matched_files.push(path.to_path_buf());
                        if self.matched_files.len() >= 100 {
                            break;
                        }
                    }
                }
            }
        }

        if self.selected >= self.matched_files.len() && !self.matched_files.is_empty() {
            self.selected = self.matched_files.len() - 1;
        }
    }
}

impl SidebarPlugin for FileSearchPlugin {
    fn id(&self) -> &'static str {
        "file_search"
    }

    fn label(&self) -> &'static str {
        "file_search"
    }

    fn icon(&self) -> &'static str {
        "▤"
    }

    fn command_label(&self) -> String {
        "File Search".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Find Files: {}_", self.query));
        lines.push("────────────────────────────────────────".to_string());

        if self.matched_files.is_empty() {
            lines.push("  No matching files found.".to_string());
        } else {
            for (i, file) in self.matched_files.iter().enumerate() {
                let marker = if self.selected == i { "> " } else { "  " };
                let display = if let Ok(rel) = file.strip_prefix(&self.cwd) {
                    rel.to_string_lossy().to_string()
                } else {
                    file.to_string_lossy().to_string()
                };
                lines.push(format!("{}{}", marker, display));
            }
        }

        lines
    }

    fn render_styled_lines(&self, _width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let sel_bg = Color::Rgb(38, 66, 108);

        let mut lines = Vec::new();
        let count_tag = format!(" ({} files)", self.matched_files.len());
        lines.push(Line::from(vec![
            Span::styled("Find Files: ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
            Span::styled(self.query.clone(), Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
            Span::styled("_", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
            Span::styled(count_tag, Style::default().fg(muted_fg)),
        ]));
        lines.push(Line::from(Span::styled(
            "────────────────────────────────────────".to_string(),
            Style::default().fg(border_fg),
        )));

        if self.matched_files.is_empty() {
            lines.push(Line::from(Span::styled(
                "  No matching files found.".to_string(),
                Style::default().fg(Color::Rgb(255, 203, 107)),
            )));
        } else {
            let query_lower = self.query.to_lowercase();
            for (i, file) in self.matched_files.iter().enumerate() {
                let is_sel = self.selected == i;
                let display = if let Ok(rel) = file.strip_prefix(&self.cwd) {
                    rel.to_string_lossy().to_string()
                } else {
                    file.to_string_lossy().to_string()
                };
                let row_bg = if is_sel { Some(sel_bg) } else { None };
                let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
                let mut spans = vec![Span::styled(
                    if is_sel { "> " } else { "  " },
                    apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                )];

                if let Some(slash_idx) = display.rfind('/') {
                    let (dir_part, file_part) = display.split_at(slash_idx + 1);
                    spans.push(Span::styled(
                        dir_part.to_string(),
                        apply_bg(Style::default().fg(muted_fg)),
                    ));
                    spans.extend(highlight_file_match(
                        file_part,
                        &query_lower,
                        apply_bg(Style::default().fg(if is_sel { focus_fg } else { primary_fg }).add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() })),
                        apply_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
                    ));
                } else {
                    spans.extend(highlight_file_match(
                        &display,
                        &query_lower,
                        apply_bg(Style::default().fg(if is_sel { focus_fg } else { primary_fg }).add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() })),
                        apply_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
                    ));
                }
                lines.push(Line::from(spans));
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        if index < self.matched_files.len() {
            self.selected = index;
            vec![SidebarCommand::OpenFile {
                path: self.matched_files[index].clone(),
                line: None,
                focus: true,
                add_to_open_editors: true,
            }]
        } else {
            Vec::new()
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('u') {
            self.query.clear();
            self.refresh_files();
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
                    if self.selected + 1 < self.matched_files.len() {
                        self.selected += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Home => {
                    self.selected = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    self.selected = self.matched_files.len().saturating_sub(1);
                    return Vec::new();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(10);
                    return Vec::new();
                }
                KeyCode::PageDown => {
                    if !self.matched_files.is_empty() {
                        self.selected = (self.selected + 10).min(self.matched_files.len() - 1);
                    }
                    return Vec::new();
                }
                KeyCode::Esc => {
                    if !self.query.is_empty() {
                        self.query.clear();
                        self.refresh_files();
                    }
                    return Vec::new();
                }
                KeyCode::Enter => {
                    return self.execute_by_index(self.selected, config);
                }
                KeyCode::Backspace => {
                    self.query.pop();
                    self.refresh_files();
                    return Vec::new();
                }
                KeyCode::Char(c) => {
                    self.query.push(c);
                    self.refresh_files();
                    return Vec::new();
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        let index = row.saturating_sub(2);
        self.execute_by_index(index, config)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        self.refresh_files();
    }
}

fn highlight_file_match(
    text: &str,
    query_lower: &str,
    base_style: ratatui::style::Style,
    match_style: ratatui::style::Style,
) -> Vec<ratatui::text::Span<'static>> {
    use ratatui::text::Span;
    if query_lower.is_empty() {
        return vec![Span::styled(text.to_string(), base_style)];
    }
    let hay = text.to_lowercase();
    if let Some(pos) = hay.find(query_lower) {
        let end = pos + query_lower.len();
        if end <= text.len() && text.is_char_boundary(pos) && text.is_char_boundary(end) {
            let mut spans = Vec::new();
            if pos > 0 {
                spans.push(Span::styled(text[..pos].to_string(), base_style));
            }
            spans.push(Span::styled(text[pos..end].to_string(), match_style));
            if end < text.len() {
                spans.push(Span::styled(text[end..].to_string(), base_style));
            }
            return spans;
        }
    }
    vec![Span::styled(text.to_string(), base_style)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn file_search_finds_files() {
        let dir = tempdir().unwrap();
        let path = dir.path();
        fs::write(path.join("app.rs"), "fn main() {}").unwrap();
        fs::write(path.join("lib.rs"), "pub mod app;").unwrap();

        let mut plugin = FileSearchPlugin::new(path);
        assert_eq!(plugin.matched_files.len(), 2);

        plugin.query = "app".to_string();
        plugin.refresh_files();
        assert_eq!(plugin.matched_files.len(), 1);
        assert!(plugin.matched_files[0].ends_with("app.rs"));
    }
}
