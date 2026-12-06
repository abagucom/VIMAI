use std::{
    fs,
    path::{Path, PathBuf},
};

use super::super::types::{RenamePopup, VimaiApp, PRIMARY_PANE_ID};

impl VimaiApp {
    fn sidebar_selected_path(&self) -> Option<PathBuf> {
        if self.focused == "sidebar" {
            self.sidebar_host
                .get_active_view()
                .and_then(|v| v.get_selected_path())
        } else {
            None
        }
    }

    fn resolve_rename_target(
        &self,
        target: Option<PathBuf>,
        is_dir_hint: Option<bool>,
    ) -> (PathBuf, bool) {
        let fallback_dir = || {
            self.active_file
                .as_ref()
                .map(|a| a.parent().unwrap_or(&self.cwd).to_path_buf())
                .or_else(|| self.workspace_roots.first().cloned())
                .unwrap_or_else(|| self.cwd.clone())
        };
        let fallback_file = || {
            self.active_file
                .clone()
                .or_else(|| self.find_first_workspace_file())
                .unwrap_or_else(|| self.cwd.clone())
        };

        match is_dir_hint {
            Some(true) => {
                let path = target.unwrap_or_else(|| match self.sidebar_selected_path() {
                    Some(p) if p.is_dir() => p,
                    Some(p) => p.parent().unwrap_or(&self.cwd).to_path_buf(),
                    None => fallback_dir(),
                });
                (path, true)
            }
            Some(false) => {
                let path = target.unwrap_or_else(|| match self.sidebar_selected_path() {
                    Some(p) if !p.is_dir() => p,
                    Some(p) => self
                        .active_file
                        .clone()
                        .or_else(|| self.find_first_workspace_file())
                        .unwrap_or(p),
                    None => fallback_file(),
                });
                (path, false)
            }
            None => {
                let path = target.unwrap_or_else(|| {
                    self.sidebar_selected_path().unwrap_or_else(fallback_file)
                });
                let is_dir = path.is_dir();
                (path, is_dir)
            }
        }
    }

    fn update_active_file_after_rename(&mut self, updated: &Path) {
        self.active_file = Some(updated.to_path_buf());
        self.file_watcher.watch_file(updated);
        if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
            let cmd = format!(":file {}\r:w\r", updated.display());
            let _ = session.write_bytes(cmd.as_bytes());
        }
    }

    pub fn show_rename_popup(&mut self, target: Option<PathBuf>, is_dir_hint: Option<bool>) {
        let (resolved_target, is_dir) = self.resolve_rename_target(target, is_dir_hint);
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

        if let Some(active) = self.active_file.clone() {
            if active == old_path {
                self.update_active_file_after_rename(&new_path);
            } else if let Ok(suffix) = active.strip_prefix(&old_path) {
                self.update_active_file_after_rename(&new_path.join(suffix));
            }
        }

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
