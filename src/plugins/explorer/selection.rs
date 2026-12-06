use std::path::PathBuf;

use crate::plugins::SidebarCommand;

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::ExplorerPlugin;

impl ExplorerPlugin {
    pub fn get_selected_root(&self) -> Option<PathBuf> {
        if let Some(item) = self.items.get(self.selected) {
            for root in self.roots.iter().rev() {
                if item.path == *root || item.path.starts_with(root) {
                    return Some(root.clone());
                }
            }
        }
        if let Some(ref root) = self.last_selected_root {
            if self.roots.contains(root) {
                return Some(root.clone());
            }
        }
        self.roots.first().cloned()
    }

    pub fn update_last_selected_root(&mut self) {
        if let Some(item) = self.items.get(self.selected) {
            for root in &self.roots {
                if item.path == *root || item.path.starts_with(root) {
                    self.last_selected_root = Some(root.clone());
                    break;
                }
            }
        }
    }

    pub fn get_selected_item(&self) -> Option<(PathBuf, bool)> {
        let ws_header = PathBuf::from(WORKSPACE_HEADER_PATH);
        if let Some(item) = self.items.get(self.selected) {
            if item.path != ws_header && !self.roots.contains(&item.path) && item.path != self.cwd {
                return Some((item.path.clone(), item.is_dir));
            }
        }
        for item in &self.items {
            if item.path != ws_header && !self.roots.contains(&item.path) && item.path != self.cwd {
                return Some((item.path.clone(), item.is_dir));
            }
        }
        None
    }

    fn selectable_file_path_at(&self, index: usize) -> Option<PathBuf> {
        let ws_header = PathBuf::from(WORKSPACE_HEADER_PATH);
        let item = self.items.get(index)?;
        if !item.is_dir
            && item.depth > 0
            && item.path != ws_header
            && !self.roots.contains(&item.path)
            && item.path != self.cwd
        {
            Some(item.path.clone())
        } else {
            None
        }
    }

    /// Toggles multi-selection on the file at `index`.
    pub fn toggle_select_file_at(&mut self, index: usize) -> Vec<SidebarCommand> {
        if index < self.items.len() {
            self.selected = index;
            self.update_last_selected_root();
        }
        let Some(path) = self.selectable_file_path_at(index) else {
            return vec![SidebarCommand::SetStatus(
                "Highlight a file in Explorer to select for compare".to_string(),
            )];
        };
        if let Some(pos) = self.selected_files.iter().position(|p| p == &path) {
            self.selected_files.remove(pos);
        } else {
            self.selected_files.push(path);
        }
        vec![SidebarCommand::Noop]
    }

    /// Adds the file at `index` to multi-selection if not already selected.
    pub fn select_file_at(&mut self, index: usize) {
        if let Some(path) = self.selectable_file_path_at(index) {
            if !self.selected_files.contains(&path) {
                self.selected_files.push(path);
            }
        }
    }

    pub fn clear_selected_files(&mut self) {
        self.selected_files.clear();
    }

    /// Builds a `CompareFiles` command from the multi-selected files (requires at least 2).
    pub fn compare_selected_files(&self) -> Vec<SidebarCommand> {
        let mut paths = Vec::new();
        for p in &self.selected_files {
            let resolved = if let Some(item) = self.items.iter().find(|it| &it.path == p && it.is_deleted) {
                Some(self.get_preview_path_for_item(item))
            } else if p.is_file() {
                Some(p.clone())
            } else {
                None
            };
            if let Some(target) = resolved {
                if !paths.contains(&target) {
                    paths.push(target);
                }
            }
        }

        if paths.len() < 2 {
            vec![SidebarCommand::SetStatus(
                "Select at least 2 files to compare (Space to select)".to_string(),
            )]
        } else {
            vec![SidebarCommand::CompareFiles(paths)]
        }
    }
}
