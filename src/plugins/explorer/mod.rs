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
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from(tree::WORKSPACE_HEADER_PATH));
        expanded.insert(cwd.to_path_buf());

        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            expanded,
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
            let marker = if self.selected == i { "> " } else { "  " };

            if item.depth == 0 {
                // Root workspace section header (e.g. WORKSPACE)
                let header_label = self.workspace_name
                    .as_deref()
                    .unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) { "▾" } else { "▸" };
                lines.push(format!("{}{} {}", marker, expand_arrow, header_label.to_uppercase()));
            } else {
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
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    self.commit_create();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.create_name.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.create_name.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.selected > 0 {
                        self.selected -= 1;
                        self.update_last_selected_root();
                    }
                    if let Some(item) = self.items.get(self.selected) {
                        if !item.is_dir && item.depth > 0 {
                            return vec![SidebarCommand::OpenFile {
                                path: item.path.clone(),
                                line: None,
                                focus: false,
                                add_to_open_editors: false,
                            }];
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                        self.update_last_selected_root();
                    }
                    if let Some(item) = self.items.get(self.selected) {
                        if !item.is_dir && item.depth > 0 {
                            return vec![SidebarCommand::OpenFile {
                                path: item.path.clone(),
                                line: None,
                                focus: false,
                                add_to_open_editors: false,
                            }];
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Right => {
                    if let Some(item) = self.items.get(self.selected).cloned() {
                        if item.depth == 0 {
                            return vec![SidebarCommand::FocusEditor];
                        }
                        if item.is_dir {
                            if !self.expanded.contains(&item.path) {
                                self.expanded.insert(item.path);
                                self.rebuild_tree();
                                return vec![SidebarCommand::Noop];
                            } else if self.selected + 1 < self.items.len()
                                && self.items[self.selected + 1].depth > item.depth
                            {
                                self.selected += 1;
                                self.update_last_selected_root();
                                if let Some(child) = self.items.get(self.selected) {
                                    if !child.is_dir && child.depth > 0 {
                                        return vec![SidebarCommand::OpenFile {
                                            path: child.path.clone(),
                                            line: None,
                                            focus: false,
                                            add_to_open_editors: false,
                                        }];
                                    }
                                }
                                return vec![SidebarCommand::Noop];
                            } else {
                                return vec![SidebarCommand::FocusEditor];
                            }
                        } else {
                            return self.execute_by_index(self.selected, config);
                        }
                    }
                    return vec![SidebarCommand::FocusEditor];
                }
                KeyCode::Left => {
                    if let Some(item) = self.items.get(self.selected).cloned() {
                        if item.depth == 0 {
                            return vec![SidebarCommand::FocusSidebarNav];
                        }
                        if item.is_dir && self.expanded.contains(&item.path) {
                            self.expanded.remove(&item.path);
                            self.rebuild_tree();
                            return vec![SidebarCommand::Noop];
                        } else {
                            let mut parent_idx = None;
                            for i in (0..self.selected).rev() {
                                if self.items[i].is_dir && self.items[i].depth < item.depth {
                                    parent_idx = Some(i);
                                    break;
                                }
                            }
                            if let Some(p_idx) = parent_idx {
                                self.selected = p_idx;
                                self.update_last_selected_root();
                                return vec![SidebarCommand::Noop];
                            } else {
                                return vec![SidebarCommand::FocusSidebarNav];
                            }
                        }
                    }
                    return vec![SidebarCommand::FocusSidebarNav];
                }
                KeyCode::Enter => {
                    return self.execute_by_index(self.selected, config);
                }
                KeyCode::Char('l') => {
                    if let Some(item) = self.items.get(self.selected).cloned() {
                        if item.is_dir {
                            if !self.expanded.contains(&item.path) {
                                self.expanded.insert(item.path);
                                self.rebuild_tree();
                                return vec![SidebarCommand::Noop];
                            } else if self.selected + 1 < self.items.len()
                                && self.items[self.selected + 1].depth > item.depth
                            {
                                self.selected += 1;
                                self.update_last_selected_root();
                                if let Some(child) = self.items.get(self.selected) {
                                    if !child.is_dir && child.depth > 0 {
                                        return vec![SidebarCommand::OpenFile {
                                            path: child.path.clone(),
                                            line: None,
                                            focus: false,
                                            add_to_open_editors: false,
                                        }];
                                    }
                                }
                                return vec![SidebarCommand::Noop];
                            }
                        } else {
                            return self.execute_by_index(self.selected, config);
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('h') | KeyCode::Esc => {
                    if let Some(item) = self.items.get(self.selected).cloned() {
                        if item.is_dir && self.expanded.contains(&item.path) {
                            self.expanded.remove(&item.path);
                            self.rebuild_tree();
                            return vec![SidebarCommand::Noop];
                        } else {
                            let mut parent_idx = None;
                            for i in (0..self.selected).rev() {
                                if self.items[i].is_dir && self.items[i].depth < item.depth {
                                    parent_idx = Some(i);
                                    break;
                                }
                            }
                            if let Some(p_idx) = parent_idx {
                                self.selected = p_idx;
                                self.update_last_selected_root();
                                return vec![SidebarCommand::Noop];
                            }
                        }
                    }
                    return vec![SidebarCommand::Noop];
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
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::F(2) => {
                    if let Some((path, is_dir)) = self.get_selected_item() {
                        if is_dir {
                            return vec![SidebarCommand::RenameFolder(Some(path))];
                        } else {
                            return vec![SidebarCommand::RenameFile(Some(path))];
                        }
                    }
                    return vec![SidebarCommand::Noop];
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

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if let Some(item) = self.items.get(self.selected) {
            if !item.is_dir && item.depth > 0 {
                cmds.push(SidebarCommand::OpenFile {
                    path: item.path.clone(),
                    line: None,
                    focus: false,
                    add_to_open_editors: false,
                });
            }
        }
        cmds
    }

    fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        self.execute_file_action(action_id)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        for r in &self.roots {
            self.expanded.insert(r.clone());
        }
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
        self.rebuild_tree();
    }
}
