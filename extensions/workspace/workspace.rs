use std::{
    any::Any,
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use serde_json::Value;

use super::{SidebarCommand, SidebarExtension};
use crate::config::ShortcutsConfig;

pub const SIDEBAR_EXTENSION_ID: &str = "workspace";
pub const SIDEBAR_NAV_ORDER: usize = 0; 

pub struct WorkspaceExtension {
    base_path: PathBuf,
    current_selection: usize,
    directories: Vec<PathBuf>,
    active_roots: Vec<PathBuf>,
    search_query: String,
    is_searching: bool,
}

impl WorkspaceExtension {
    pub fn new(base_path: &Path) -> Self {
        let mut ext = Self {
            base_path: base_path.to_path_buf(),
            current_selection: 0,
            directories: Vec::new(),
            active_roots: Vec::new(),
            search_query: String::new(),
            is_searching: false,
        };
        ext.refresh_directories();
        ext
    }

    fn refresh_directories(&mut self) {
        let mut dirs = Vec::new();
        // Recursively find directories up to 4 levels deep
        for entry in WalkDir::new(&self.base_path)
            .max_depth(4)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_dir() {
                let path = entry.path();
                // Skip base path itself and hidden directories
                if path != self.base_path && !path.file_name().and_then(|n| n.to_str()).map(|s| s.starts_with('.')).unwrap_or(false) {
                    dirs.push(path.to_path_buf());
                }
            }
        }
        dirs.sort_by(|a, b| a.cmp(b));
        self.directories = dirs;
        if self.current_selection >= self.directories.len() {
            self.current_selection = self.directories.len().saturating_sub(1);
        }
    }
}

pub(crate) fn create_extension(
    cwd: &Path,
    _persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    let config_path = cwd.join("vimai.toml");
    let config = crate::config::Config::load_or_default(&config_path);
    let base = PathBuf::from(&config.workspace.base_path);
    Box::new(WorkspaceExtension::new(&base))
}

impl SidebarExtension for WorkspaceExtension {
    fn id(&self) -> &'static str {
        SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        "workspace"
    }

    fn command_label(&self) -> String {
        "workspace".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        lines.push(Line::from(vec![Span::styled(
            format!("Select workspace in: {}", self.base_path.display()),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )]));
        lines.push(Line::from(""));

        // Always show search bar for better discoverability
        let search_label = if self.is_searching {
            Span::styled("Search: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        } else {
            Span::styled("Filter: ", Style::default().fg(Color::DarkGray))
        };
        
        let cursor = if self.is_searching {
            Span::styled("_", Style::default().fg(Color::Cyan).add_modifier(Modifier::SLOW_BLINK))
        } else {
            Span::raw("")
        };

        lines.push(Line::from(vec![
            search_label,
            Span::styled(self.search_query.clone(), if self.is_searching { Style::default() } else { Style::default().fg(Color::DarkGray) }),
            cursor,
        ]));
        lines.push(Line::from(""));

        let query = self.search_query.to_lowercase();
        let filtered_dirs: Vec<_> = self.directories.iter()
            .filter(|d| {
                if query.is_empty() { return true; }
                let rel_path = d.strip_prefix(&self.base_path).unwrap_or(d).to_string_lossy().to_lowercase();
                rel_path.contains(&query)
            })
            .collect();

        if filtered_dirs.is_empty() {
            lines.push(Line::from(vec![Span::styled("  No directories found.", Style::default().fg(Color::Red))]));
        } else {
            let selected_index = if self.current_selection >= filtered_dirs.len() {
                filtered_dirs.len().saturating_sub(1)
            } else {
                self.current_selection
            };

            for (i, dir) in filtered_dirs.iter().enumerate() {
                let rel_path = dir.strip_prefix(&self.base_path).unwrap_or(dir).to_string_lossy();
                let is_selected = i == selected_index;
                let is_active = self.active_roots.contains(dir);
                
                let marker = if is_selected { "> " } else { "  " };
                let active_marker = if is_active { "[x] " } else { "[ ] " };
                
                let mut style = if is_selected {
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                if is_active {
                    style = style.fg(Color::Green);
                }

                lines.push(Line::from(vec![
                    Span::raw(marker),
                    Span::styled(active_marker, Style::default().fg(if is_active { Color::Green } else { Color::DarkGray })),
                    Span::styled(rel_path.to_string(), style),
                ]));
            }
        }
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            "Use j/k to move, Enter to toggle root, / to search, Esc to stop searching",
            Style::default().fg(Color::DarkGray),
        )]));
        lines
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        if self.is_searching {
            match code {
                KeyCode::Esc => {
                    self.is_searching = false;
                    self.search_query.clear();
                    self.current_selection = 0;
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.search_query.pop();
                    self.current_selection = 0;
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() => {
                    self.search_query.push(c);
                    self.current_selection = 0;
                    return Vec::new();
                }
                KeyCode::Enter => {
                    self.is_searching = false;
                }
                KeyCode::Up | KeyCode::Char('k') if modifiers.is_empty() => {
                    if self.current_selection > 0 {
                        self.current_selection -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') if modifiers.is_empty() => {
                    self.current_selection += 1;
                    return Vec::new();
                }
                _ => return Vec::new(),
            }
        }

        if crate::extensions::matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            if self.current_selection > 0 {
                self.current_selection -= 1;
            }
        } else if crate::extensions::matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            let query = self.search_query.to_lowercase();
            let count = self.directories.iter()
                .filter(|d| {
                    if query.is_empty() { return true; }
                    let rel_path = d.strip_prefix(&self.base_path).unwrap_or(d).to_string_lossy().to_lowercase();
                    rel_path.contains(&query)
                })
                .count();
            if self.current_selection + 1 < count {
                self.current_selection += 1;
            }
        } else if let KeyCode::Char(c) = code {
            if modifiers.is_empty() {
                self.is_searching = true;
                self.search_query.clear();
                self.search_query.push(c);
                self.current_selection = 0;
                return Vec::new();
            }
        } else if let KeyCode::Enter = code {
            let query = self.search_query.to_lowercase();
            let filtered_dirs: Vec<_> = self.directories.iter()
                .filter(|d| {
                    if query.is_empty() { return true; }
                    let rel_path = d.strip_prefix(&self.base_path).unwrap_or(d).to_string_lossy().to_lowercase();
                    rel_path.contains(&query)
                })
                .collect();

            if let Some(path) = filtered_dirs.get(self.current_selection).cloned() {
                if let Some(pos) = self.active_roots.iter().position(|p| p == path) {
                    self.active_roots.remove(pos);
                } else {
                    self.active_roots.push(path.clone());
                }
                return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
            }
        } else if let KeyCode::Backspace = code {
            self.active_roots.clear();
            return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
        }
        vec![]
    }

    fn handle_click(&mut self, inner: Rect, _column: u16, row: u16) -> Vec<SidebarCommand> {
        let header_height = 2;
        let relative_row = (row as usize).saturating_sub(inner.y as usize);
        if relative_row >= header_height {
            let index = relative_row - header_height;
            if index < self.directories.len() {
                self.current_selection = index;
                if let Some(path) = self.directories.get(index).cloned() {
                    if let Some(pos) = self.active_roots.iter().position(|p| p == &path) {
                        self.active_roots.remove(pos);
                    } else {
                        self.active_roots.push(path);
                    }
                    return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
                }
            }
        }
        vec![]
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.refresh_directories();
        vec![SidebarCommand::ClearError]
    }

    fn restore_state(&mut self, _cwd: &Path, _state: Option<&Value>) {
        self.refresh_directories();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
