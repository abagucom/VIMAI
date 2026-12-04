use std::{
    fs,
    path::PathBuf,
};

use super::super::types::{RenamePopup, PRIMARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub fn show_rename_popup(&mut self, target: Option<PathBuf>, is_dir_hint: Option<bool>) {
        let (resolved_target, is_dir) = if let Some(hint) = is_dir_hint {
            if hint {
                // Rename folder requested
                let path = if let Some(p) = target {
                    p
                } else if self.focused == "sidebar" {
                    if let Some(p) = self
                        .sidebar_host
                        .get_active_view()
                        .and_then(|v| v.get_selected_path())
                    {
                        if p.is_dir() {
                            p
                        } else {
                            p.parent().unwrap_or(&self.cwd).to_path_buf()
                        }
                    } else if let Some(ref active) = self.active_file {
                        active.parent().unwrap_or(&self.cwd).to_path_buf()
                    } else {
                        self.workspace_roots
                            .first()
                            .cloned()
                            .unwrap_or_else(|| self.cwd.clone())
                    }
                } else if let Some(ref active) = self.active_file {
                    active.parent().unwrap_or(&self.cwd).to_path_buf()
                } else {
                    self.workspace_roots
                        .first()
                        .cloned()
                        .unwrap_or_else(|| self.cwd.clone())
                };
                (path, true)
            } else {
                // Rename file requested
                let path = if let Some(p) = target {
                    p
                } else if self.focused == "sidebar" {
                    if let Some(p) = self
                        .sidebar_host
                        .get_active_view()
                        .and_then(|v| v.get_selected_path())
                    {
                        if !p.is_dir() {
                            p
                        } else if let Some(ref active) = self.active_file {
                            active.clone()
                        } else {
                            self.find_first_workspace_file().unwrap_or(p)
                        }
                    } else if let Some(ref active) = self.active_file {
                        active.clone()
                    } else {
                        self.find_first_workspace_file()
                            .unwrap_or_else(|| self.cwd.clone())
                    }
                } else if let Some(ref active) = self.active_file {
                    active.clone()
                } else {
                    self.find_first_workspace_file()
                        .unwrap_or_else(|| self.cwd.clone())
                };
                (path, false)
            }
        } else {
            // No hint (e.g. F2 pressed)
            let path = if let Some(p) = target {
                p
            } else if self.focused == "sidebar" {
                if let Some(p) = self
                    .sidebar_host
                    .get_active_view()
                    .and_then(|v| v.get_selected_path())
                {
                    p
                } else if let Some(ref active) = self.active_file {
                    active.clone()
                } else {
                    self.find_first_workspace_file()
                        .unwrap_or_else(|| self.cwd.clone())
                }
            } else if let Some(ref active) = self.active_file {
                active.clone()
            } else {
                self.find_first_workspace_file()
                    .unwrap_or_else(|| self.cwd.clone())
            };
            let is_d = path.is_dir();
            (path, is_d)
        };

        let initial_name = resolved_target
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        self.rename_popup = RenamePopup {
            is_visible: true,
            target_path: resolved_target,
            is_dir,
            input: initial_name.clone(),
        };
        let item_type = if is_dir { "folder" } else { "file" };
        self.announce_polite(&format!(
            "Opened Rename {} dialog for '{}'. Type new name and press Enter, or Esc to cancel.",
            item_type, initial_name
        ));
    }

    pub fn close_rename_popup(&mut self) {
        self.rename_popup.is_visible = false;
        self.rename_popup.input.clear();
        self.announce_polite("Closed Rename dialog.");
    }

    pub fn confirm_rename_popup(&mut self) {
        let new_name = self.rename_popup.input.trim().to_string();
        let old_path = self.rename_popup.target_path.clone();
        let is_dir = self.rename_popup.is_dir;
        self.rename_popup.is_visible = false;
        self.rename_popup.input.clear();

        if new_name.is_empty() {
            let msg = "Rename failed: new name cannot be empty.".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }

        let old_name = old_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        if new_name == old_name {
            self.announce_polite("Rename cancelled: name unchanged.");
            return;
        }

        let parent = old_path.parent().unwrap_or(&self.cwd);
        let new_path = parent.join(&new_name);

        if let Some(new_parent) = new_path.parent() {
            let _ = fs::create_dir_all(new_parent);
        }

        if let Err(err) = fs::rename(&old_path, &new_path) {
            let msg = format!("Failed to rename '{}': {}", old_name, err);
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }

        // Update active_file if renamed
        if let Some(ref active) = self.active_file {
            if active == &old_path {
                self.active_file = Some(new_path.clone());
                self.file_watcher.watch_file(&new_path);
                if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                    let cmd = format!(":file {}\r:w\r", new_path.display());
                    let _ = session.write_bytes(cmd.as_bytes());
                }
            } else if active.starts_with(&old_path) {
                if let Ok(suffix) = active.strip_prefix(&old_path) {
                    let updated = new_path.join(suffix);
                    self.active_file = Some(updated.clone());
                    self.file_watcher.watch_file(&updated);
                    if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                        let cmd = format!(":file {}\r:w\r", updated.display());
                        let _ = session.write_bytes(cmd.as_bytes());
                    }
                }
            }
        }

        // Update workspace_roots if renamed
        for root in &mut self.workspace_roots {
            if root == &old_path {
                *root = new_path.clone();
            }
        }

        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
        let item_type = if is_dir { "folder" } else { "file" };
        let ok_msg = format!("Renamed {} '{}' to '{}'", item_type, old_name, new_name);
        self.status_message = Some(ok_msg.clone());
        self.announce(&ok_msg);
    }

    pub(crate) fn find_first_workspace_file(&self) -> Option<PathBuf> {
        for root in &self.workspace_roots {
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    if let Ok(ft) = entry.file_type() {
                        if ft.is_file() {
                            return Some(entry.path());
                        }
                    }
                }
            }
        }
        None
    }
}

