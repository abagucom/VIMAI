pub mod operations;
pub mod tree;
pub mod types;


use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::swap_file::process_swap_files;

pub use types::{DeletedItem, ExplorerPlugin, TreeItem};

impl ExplorerPlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            expanded: HashSet::new(),
            selected: 0,
            items: Vec::new(),
            create_mode: None,
            create_name: String::new(),
            external_picker_mode: None,
            deleted_history: Vec::new(),
            git_status_cache: HashMap::new(),
            last_selected_root: None,
            workspace_name: None,
        };
        plugin.refresh_git_status();
        plugin.rebuild_tree();
        plugin
    }

    pub fn selectable_count(&self) -> usize {
        self.items.len()
    }
}

impl SidebarPlugin for ExplorerPlugin {
    fn id(&self) -> &'static str {
        "explorer"
    }

    fn label(&self) -> &'static str {
        "explorer"
    }

    fn icon(&self) -> &'static str {
        "📁"
    }

    fn command_label(&self) -> String {
        "Explorer".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();

        if let Some(ref mode) = self.create_mode {
            lines.push(format!("new {}: {}_ (Enter create, Esc cancel)", mode, self.create_name));
        }

        for (i, item) in self.items.iter().enumerate() {
            if item.depth == 0 && item.is_dir {
                // Root workspace folder — render as a section header (like VSCode)
                // Use the saved workspace name, or fall back to the folder's actual name
                let header_label = self.workspace_name
                    .as_deref()
                    .unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) { "▾" } else { "▸" };
                let marker = if self.selected == i { "> " } else { "  " };
                lines.push(format!("{}{} {}", marker, expand_arrow, header_label.to_uppercase()));
            } else {
                let marker = if self.selected == i { "> " } else { "  " };
                // Indent children of root one level less so they feel "inside" the header
                let visual_depth = item.depth.saturating_sub(1);
                let indent = "  ".repeat(visual_depth);
                let icon = if item.is_dir {
                    if self.expanded.contains(&item.path) { "▾ 📁 " } else { "▸ 📁 " }
                } else {
                    "  📄 "
                };
                let git_badge = if let Some(ref st) = item.git_status {
                    format!(" [{}]", st)
                } else {
                    String::new()
                };
                lines.push(format!("{}{}{}{}{}", marker, indent, icon, item.name, git_badge));
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        self.update_last_selected_root();
        if let Some(item) = self.items.get(index).cloned() {
            if item.is_dir {
                if self.expanded.contains(&item.path) {
                    self.expanded.remove(&item.path);
                } else {
                    self.expanded.insert(item.path);
                }
                self.rebuild_tree();
                Vec::new()
            } else {
                process_swap_files(&item.path, &config.explorer.swap_file_action, &self.cwd);
                vec![SidebarCommand::OpenFile {
                    path: item.path,
                    line: None,
                    focus: true,
                    add_to_open_editors: true,
                }]
            }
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
        if self.create_mode.is_some() {
            match code {
                KeyCode::Esc => {
                    self.create_mode = None;
                    self.create_name.clear();
                    return Vec::new();
                }
                KeyCode::Enter => {
                    self.commit_create();
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.create_name.pop();
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.create_name.push(c);
                    return Vec::new();
                }
                _ => return Vec::new(),
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.selected > 0 {
                        self.selected -= 1;
                        self.update_last_selected_root();
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                        self.update_last_selected_root();
                    }
                    return Vec::new();
                }
                KeyCode::Enter | KeyCode::Char('l') => {
                    return self.execute_by_index(self.selected, config);
                }
                KeyCode::Char('h') | KeyCode::Esc => {
                    if let Some(item) = self.items.get(self.selected) {
                        if item.is_dir && self.expanded.contains(&item.path) {
                            let path = item.path.clone();
                            self.expanded.remove(&path);
                            self.rebuild_tree();
                        }
                    }
                    return Vec::new();
                }
                KeyCode::Char(' ') => {
                    if let Some(item) = self.items.get(self.selected) {
                        if item.is_dir {
                            let path = item.path.clone();
                            if self.expanded.contains(&path) {
                                self.expanded.remove(&path);
                            } else {
                                self.expanded.insert(path);
                            }
                            self.rebuild_tree();
                        }
                    }
                    return Vec::new();
                }
                KeyCode::F(2) => {
                    if let Some((path, is_dir)) = self.get_selected_item() {
                        if is_dir {
                            return vec![SidebarCommand::RenameFolder(Some(path))];
                        } else {
                            return vec![SidebarCommand::RenameFile(Some(path))];
                        }
                    }
                    return Vec::new();
                }
                _ => {}
            }
        }

        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        let index = if self.create_mode.is_some() {
            if row == 0 {
                return Vec::new();
            }
            row - 1
        } else {
            row
        };
        self.execute_by_index(index, config)
    }

    fn get_selected_path(&self) -> Option<PathBuf> {
        self.get_selected_item().map(|(p, _)| p)
    }

    fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        self.execute_file_action(action_id)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        if let Some(ref last) = self.last_selected_root {
            if !self.roots.contains(last) {
                self.last_selected_root = None;
            }
        }
        self.rebuild_tree();
        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    fn set_workspace_name(&mut self, name: Option<String>) {
        self.workspace_name = name;
    }
}

