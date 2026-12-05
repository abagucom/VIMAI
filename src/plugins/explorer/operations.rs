use std::{
    fs,
    path::PathBuf,
};

use crate::plugins::SidebarCommand;

use super::types::{DeletedItem, ExplorerPlugin};

fn is_auto_test_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("test-") {
        let num_part = rest.strip_suffix(".txt").unwrap_or(rest);
        !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

impl ExplorerPlugin {
    pub fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        match action_id {
            "create-file" => {
                self.create_mode = Some("file".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "create-dir" => {
                self.create_mode = Some("dir".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "create-auto-file" => {
                if let Some(path) = self.create_auto_file() {
                    vec![SidebarCommand::OpenFile {
                        path,
                        line: None,
                        focus: false,
                        add_to_open_editors: false,
                    }]
                } else {
                    Vec::new()
                }
            }
            "create-auto-dir" => {
                self.create_auto_dir();
                Vec::new()
            }
            "open-workspace" => {
                vec![SidebarCommand::OpenWorkspacePicker]
            }
            "add-external-folder" => {
                vec![SidebarCommand::OpenExternalFolderPicker]
            }
            "remove-folder-from-workspace" | "remove-external-folder" => {
                let target_root = if self.roots.len() <= 1 {
                    None
                } else {
                    self.get_selected_root()
                };
                vec![SidebarCommand::RemoveFolderFromWorkspace(target_root)]
            }
            "delete" => {
                self.delete_selected();
                Vec::new()
            }
            "restore" => {
                self.restore_last_deleted();
                Vec::new()
            }
            "toggle-select" => self.toggle_select_file_at(self.selected),
            "clear-selection" => {
                self.clear_selected_files();
                vec![SidebarCommand::SetStatus("Cleared selected files".to_string())]
            }
            "compare-selected" => self.compare_selected_files(),
            _ => Vec::new(),
        }
    }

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

    pub fn delete_selected(&mut self) {
        let ws_header = PathBuf::from(super::tree::WORKSPACE_HEADER_PATH);
        if let Some(item) = self.items.get(self.selected).cloned() {
            if item.path == ws_header || item.path == self.cwd || self.roots.contains(&item.path) {
                return;
            }
            if item.is_deleted {
                self.deleted_history.retain(|d| d.original_path != item.path);
                self.selected_files.retain(|p| p != &item.path);
                self.rebuild_tree();
                return;
            }
            self.selected_files.retain(|p| p != &item.path);
            if item.is_dir {
                let _ = fs::remove_dir_all(&item.path);
                self.deleted_history.push(DeletedItem {
                    original_path: item.path,
                    is_dir: true,
                    content: None,
                });
            } else {
                let content = fs::read(&item.path).ok();
                let _ = fs::remove_file(&item.path);
                self.deleted_history.push(DeletedItem {
                    original_path: item.path,
                    is_dir: false,
                    content,
                });
            }
            self.rebuild_tree();
        }
    }

    pub fn get_preview_path_for_item(&self, item: &super::types::TreeItem) -> PathBuf {
        if !item.is_deleted && item.path.exists() {
            return item.path.clone();
        }

        let content_opt = self.deleted_history.iter().rev().find_map(|d| {
            if d.original_path == item.path {
                d.content.clone()
            } else {
                None
            }
        });

        let content = if let Some(bytes) = content_opt {
            Some(bytes)
        } else {
            let rel_path = item.path.strip_prefix(&self.cwd).unwrap_or(&item.path);
            let rel_str = rel_path.to_string_lossy().to_string();
            let output = std::process::Command::new("git")
                .args(["show", &format!("HEAD:{}", rel_str)])
                .current_dir(&self.cwd)
                .output();
            if let Ok(out) = output {
                if out.status.success() {
                    Some(out.stdout)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(bytes) = content {
            let preview_dir = std::env::temp_dir()
                .join("vimai_preview")
                .join(format!("pid_{}", std::process::id()));
            let _ = fs::create_dir_all(&preview_dir);
            let filename = item.path.file_name().unwrap_or_default();
            let preview_file = preview_dir.join(filename);
            let _ = fs::write(&preview_file, bytes);
            preview_file
        } else {
            item.path.clone()
        }
    }

    pub fn restore_last_deleted(&mut self) {
        if let Some(item) = self.deleted_history.pop() {
            if item.is_dir {
                let _ = fs::create_dir_all(&item.original_path);
            } else if let Some(content) = item.content {
                if let Some(parent) = item.original_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&item.original_path, content);
            }
            self.rebuild_tree();
        }
    }

    pub fn target_directory_for_creation(&self) -> PathBuf {
        let ws_header = PathBuf::from(super::tree::WORKSPACE_HEADER_PATH);
        if let Some(item) = self.items.get(self.selected) {
            if item.path == ws_header || self.roots.contains(&item.path) || item.path == self.cwd {
                self.get_selected_root().unwrap_or_else(|| self.cwd.clone())
            } else if item.is_dir {
                let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                if is_auto_test_name(&name) {
                    item.path.parent().unwrap_or(&self.cwd).to_path_buf()
                } else {
                    item.path.clone()
                }
            } else {
                item.path.parent().unwrap_or(&self.cwd).to_path_buf()
            }
        } else {
            self.get_selected_root().unwrap_or_else(|| self.cwd.clone())
        }
    }

    pub fn create_auto_file(&mut self) -> Option<PathBuf> {
        let target_dir = self.target_directory_for_creation();
        let _ = fs::create_dir_all(&target_dir);

        let mut i = 1;
        let target_path = loop {
            let path = target_dir.join(format!("test-{}.txt", i));
            if !path.exists() {
                break path;
            }
            i += 1;
        };

        if fs::write(&target_path, "").is_ok() {
            self.expanded.insert(target_dir);
            self.rebuild_tree();
            if let Some(pos) = self.items.iter().position(|it| it.path == target_path) {
                self.selected = pos;
            }
            Some(target_path)
        } else {
            None
        }
    }

    pub fn create_auto_dir(&mut self) -> Option<PathBuf> {
        let target_dir = self.target_directory_for_creation();
        let _ = fs::create_dir_all(&target_dir);

        let mut i = 1;
        let target_path = loop {
            let path = target_dir.join(format!("test-{}", i));
            if !path.exists() {
                break path;
            }
            i += 1;
        };

        if fs::create_dir_all(&target_path).is_ok() {
            self.expanded.insert(target_dir);
            self.rebuild_tree();
            if let Some(pos) = self.items.iter().position(|it| it.path == target_path) {
                self.selected = pos;
            }
            Some(target_path)
        } else {
            None
        }
    }

    pub fn commit_create(&mut self) {
        if let Some(mode) = self.create_mode.take() {
            if !self.create_name.is_empty() {
                let target_dir = self.target_directory_for_creation();
                let target_path = target_dir.join(&self.create_name);
                if mode == "file" {
                    let _ = fs::write(&target_path, "");
                } else {
                    let _ = fs::create_dir_all(&target_path);
                }
                self.expanded.insert(target_dir);
                self.rebuild_tree();
            }
            self.create_name.clear();
        }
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
        let ws_header = PathBuf::from(super::tree::WORKSPACE_HEADER_PATH);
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
        let ws_header = PathBuf::from(super::tree::WORKSPACE_HEADER_PATH);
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
