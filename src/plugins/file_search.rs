use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::walk_workspace_files;
use crate::ui::{
    highlight_query_spans,
    icons::{DEFAULT_SEPARATOR, ICON_FILE_SEARCH, MARKER_SELECTED, MARKER_UNSELECTED},
    navigate_list_index, ListNavMode, UiTheme,
};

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
            for path in walk_workspace_files(root, 10, false) {
                let path_str = path.to_string_lossy().to_lowercase();
                if query_lower.is_empty() || path_str.contains(&query_lower) {
                    self.matched_files.push(path);
                    if self.matched_files.len() >= 100 {
                        break;
                    }
                }
            }
        }

        if self.selected >= self.matched_files.len() && !self.matched_files.is_empty() {
            self.selected = self.matched_files.len() - 1;
        }
    }

    fn display_path(&self, file: &Path) -> String {
        if let Ok(rel) = file.strip_prefix(&self.cwd) {
            rel.to_string_lossy().to_string()
        } else {
            file.to_string_lossy().to_string()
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
        ICON_FILE_SEARCH
    }

    fn command_label(&self) -> String {
        "File Search".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Find Files: {}_", self.query));
        lines.push(DEFAULT_SEPARATOR.to_string());

        if self.matched_files.is_empty() {
            lines.push("  No matching files found.".to_string());
        } else {
            for (i, file) in self.matched_files.iter().enumerate() {
                let marker = if self.selected == i {
                    MARKER_SELECTED
                } else {
                    MARKER_UNSELECTED
                };
                lines.push(format!("{}{}", marker, self.display_path(file)));
            }
        }

        lines
    }

    fn render_styled_lines(&self, _width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Modifier, Style};
        use ratatui::text::{Line, Span};

        let theme = UiTheme::standard();
        let mut lines = Vec::new();
        let count_tag = format!(" ({} files)", self.matched_files.len());
        lines.push(Line::from(vec![
            Span::styled(
                "Find Files: ",
                Style::default()
                    .fg(theme.fg_accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                self.query.clone(),
                Style::default()
                    .fg(theme.fg_focus)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "_",
                Style::default()
                    .fg(theme.fg_accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(count_tag, Style::default().fg(theme.fg_muted)),
        ]));
        lines.push(Line::from(Span::styled(
            DEFAULT_SEPARATOR.to_string(),
            Style::default().fg(theme.fg_border),
        )));

        if self.matched_files.is_empty() {
            lines.push(Line::from(Span::styled(
                "  No matching files found.".to_string(),
                Style::default().fg(theme.fg_warning),
            )));
        } else {
            for (i, file) in self.matched_files.iter().enumerate() {
                let is_sel = self.selected == i;
                let display = self.display_path(file);
                let base_name = theme.apply_row_bg(
                    Style::default()
                        .fg(if is_sel {
                            theme.fg_focus
                        } else {
                            theme.fg_primary
                        })
                        .add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    is_sel,
                );
                let match_style = theme.apply_row_bg(
                    Style::default()
                        .fg(theme.fg_accent)
                        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
                    is_sel,
                );

                let mut spans = vec![Span::styled(
                    if is_sel {
                        MARKER_SELECTED
                    } else {
                        MARKER_UNSELECTED
                    },
                    theme.apply_row_bg(
                        Style::default()
                            .fg(theme.fg_focus)
                            .add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                )];

                if let Some(slash_idx) = display.rfind('/') {
                    let (dir_part, file_part) = display.split_at(slash_idx + 1);
                    spans.push(Span::styled(
                        dir_part.to_string(),
                        theme.apply_row_bg(Style::default().fg(theme.fg_muted), is_sel),
                    ));
                    spans.extend(highlight_query_spans(
                        file_part,
                        &self.query,
                        true,
                        true,
                        base_name,
                        match_style,
                    ));
                } else {
                    spans.extend(highlight_query_spans(
                        &display,
                        &self.query,
                        true,
                        true,
                        base_name,
                        match_style,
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
            if let Some(next) = navigate_list_index(
                self.selected,
                self.matched_files.len(),
                code,
                10,
                ListNavMode::Clamp,
            ) {
                self.selected = next;
                return Vec::new();
            }
            match code {
                KeyCode::Esc => {
                    if !self.query.is_empty() {
                        self.query.clear();
                        self.refresh_files();
                    }
                    return Vec::new();
                }
                KeyCode::Enter => return self.execute_by_index(self.selected, config),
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
