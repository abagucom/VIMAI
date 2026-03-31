use std::{
    any::Any,
    collections::BTreeSet,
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
    active_roots: Vec<PathBuf>,
    search_query: String,
    is_searching: bool,
    expanded: BTreeSet<PathBuf>,
}

struct WorkspaceEntry {
    path: PathBuf,
    depth: usize,
}

impl WorkspaceExtension {
    pub fn new(base_path: &Path) -> Self {
        let mut expanded = BTreeSet::new();
        expanded.insert(base_path.to_path_buf());
        Self {
            base_path: base_path.to_path_buf(),
            current_selection: 0,
            active_roots: Vec::new(),
            search_query: String::new(),
            is_searching: false,
            expanded,
        }
    }

    fn refresh_directories(&mut self) {
        // No-op for now; the view is built dynamically based on expansion
    }

    fn build_entries(&self) -> Vec<WorkspaceEntry> {
        let mut entries = Vec::new();
        
        // Root entry
        entries.push(WorkspaceEntry {
            path: self.base_path.clone(),
            depth: 0,
        });

        if self.expanded.contains(&self.base_path) {
            self.traverse(&self.base_path, 1, &mut entries);
        }
        entries
    }

    fn traverse(&self, path: &Path, depth: usize, entries: &mut Vec<WorkspaceEntry>) {
        if let Ok(fs_entries) = fs::read_dir(path) {
            let mut items: Vec<_> = fs_entries.filter_map(Result::ok).collect();
            items.sort_by_key(|a| a.path());

            for entry in items {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_dir() {
                        let entry_path = entry.path();
                        // Ignore hidden folders
                        if entry_path.file_name().and_then(|n| n.to_str()).map(|s| s.starts_with('.')).unwrap_or(false) {
                            continue;
                        }
                        
                        entries.push(WorkspaceEntry {
                            path: entry_path.clone(),
                            depth,
                        });
                        
                        if self.expanded.contains(&entry_path) {
                            self.traverse(&entry_path, depth + 1, entries);
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn create_extension(
    cwd: &Path,
    _persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let base_path = if !config.workspace.base_path.is_empty() {
        PathBuf::from(&config.workspace.base_path)
    } else {
        cwd.to_path_buf()
    };
    Box::new(WorkspaceExtension::new(&base_path))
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
            format!("Hierarchical workspace in: {}", self.base_path.display()),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )]));
        lines.push(Line::from(""));

        // Keep search bar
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

        let entries = self.build_entries();
        let query = self.search_query.to_lowercase();
        let filtered_entries: Vec<_> = entries.into_iter()
            .filter(|e| {
                if query.is_empty() { return true; }
                e.path.to_string_lossy().to_lowercase().contains(&query)
            })
            .collect();

        if filtered_entries.is_empty() {
            lines.push(Line::from(vec![Span::styled("  No folders found.", Style::default().fg(Color::Red))]));
        } else {
            let selected_index = if self.current_selection >= filtered_entries.len() {
                filtered_entries.len().saturating_sub(1)
            } else {
                self.current_selection
            };

            for (i, entry) in filtered_entries.iter().enumerate() {
                let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
                let is_selected = i == selected_index;
                let is_active = self.active_roots.contains(&entry.path);
                let is_expanded = self.expanded.contains(&entry.path);
                
                let marker = if is_selected { "> " } else { "  " };
                let active_marker = if is_active { "[x] " } else { "[ ] " };
                let tree_marker = if is_expanded { "▼ " } else { "▶ " };
                let indent = "  ".repeat(entry.depth);
                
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
                    Span::raw(indent),
                    Span::raw(tree_marker),
                    Span::styled(active_marker, Style::default().fg(if is_active { Color::Green } else { Color::DarkGray })),
                    Span::styled(name.to_string(), style),
                ]));
            }
        }
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            "Use j/k to move, Enter to toggle activation, Space/Right to toggle hierarchy, / to search",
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
            let entries = self.build_entries();
            let query = self.search_query.to_lowercase();
            let count = entries.into_iter()
                .filter(|e| {
                    if query.is_empty() { return true; }
                    e.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .count();
            if self.current_selection + 1 < count {
                self.current_selection += 1;
            }
        } else if let KeyCode::Char(' ') | KeyCode::Right = code {
            let entries = self.build_entries();
            let query = self.search_query.to_lowercase();
            let filtered_entries: Vec<_> = entries.into_iter()
                .filter(|e| {
                    if query.is_empty() { return true; }
                    e.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .collect();
            if let Some(entry) = filtered_entries.get(self.current_selection) {
                if self.expanded.contains(&entry.path) {
                    self.expanded.remove(&entry.path);
                } else {
                    self.expanded.insert(entry.path.clone());
                }
            }
        } else if let KeyCode::Left = code {
            let entries = self.build_entries();
            let query = self.search_query.to_lowercase();
            let filtered_entries: Vec<_> = entries.into_iter()
                .filter(|e| {
                    if query.is_empty() { return true; }
                    e.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .collect();
            if let Some(entry) = filtered_entries.get(self.current_selection) {
                self.expanded.remove(&entry.path);
            }
        } else if let KeyCode::Enter = code {
            let entries = self.build_entries();
            let query = self.search_query.to_lowercase();
            let filtered_entries: Vec<_> = entries.into_iter()
                .filter(|e| {
                    if query.is_empty() { return true; }
                    e.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .collect();

            if let Some(entry) = filtered_entries.get(self.current_selection) {
                let path = &entry.path;
                if let Some(pos) = self.active_roots.iter().position(|p| p == path) {
                    self.active_roots.remove(pos);
                } else {
                    self.active_roots.push(path.clone());
                }
                return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
            }
        } else if let KeyCode::Char(c) = code {
            if modifiers.is_empty() {
                self.is_searching = true;
                self.search_query.clear();
                self.search_query.push(c);
                self.current_selection = 0;
                return Vec::new();
            }
        } else if let KeyCode::Backspace = code {
            self.active_roots.clear();
            return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
        }
        vec![]
    }

    fn handle_click(&mut self, inner: Rect, _column: u16, row: u16) -> Vec<SidebarCommand> {
        let header_height = 4;
        let relative_row = (row as usize).saturating_sub(inner.y as usize);
        if relative_row >= header_height {
            let index = relative_row - header_height;
            let entries = self.build_entries();
            let query = self.search_query.to_lowercase();
            let filtered_entries: Vec<_> = entries.into_iter()
                .filter(|e| {
                    if query.is_empty() { return true; }
                    e.path.to_string_lossy().to_lowercase().contains(&query)
                })
                .collect();

            if index < filtered_entries.len() {
                self.current_selection = index;
                let entry = &filtered_entries[index];
                let path = &entry.path;
                if let Some(pos) = self.active_roots.iter().position(|p| p == path) {
                    self.active_roots.remove(pos);
                } else {
                    self.active_roots.push(path.clone());
                }
                return vec![SidebarCommand::SetWorkspaceRoots(self.active_roots.clone())];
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
