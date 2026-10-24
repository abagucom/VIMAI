use std::{
    fs,
    path::PathBuf,
};

use crate::plugins::SidebarCommand;

use super::types::{DeletedItem, ExplorerPlugin};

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

    pub fn commit_create(&mut self) {
        if let Some(mode) = self.create_mode.take() {
            if !self.create_name.is_empty() {
                let ws_header = PathBuf::from(super::tree::WORKSPACE_HEADER_PATH);
                let target_dir = if let Some(item) = self.items.get(self.selected) {
                    if item.path == ws_header {
                        self.get_selected_root().unwrap_or_else(|| self.cwd.clone())
                    } else if item.is_dir {
                        item.path.clone()
                    } else {
                        item.path.parent().unwrap_or(&self.cwd).to_path_buf()
                    }
                } else {
                    self.cwd.clone()
                };

                let target_path = target_dir.join(&self.create_name);
                if mode == "file" {
                    let _ = fs::write(&target_path, "");
                } else {
                    let _ = fs::create_dir_all(&target_path);
                }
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
}
