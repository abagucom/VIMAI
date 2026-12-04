use std::{
    fs,
    path::PathBuf,
};
use walkdir::WalkDir;

use super::super::types::{OpenFilePopup, VimaiApp};

impl VimaiApp {
    pub fn show_open_file_popup(&mut self) {
        let suggestions = self.scan_file_suggestions();
        let count = suggestions.len();
        self.open_file_popup = OpenFilePopup {
            is_visible: true,
            input: String::new(),
            selected_index: 0,
            suggestions,
        };
        self.announce_polite(&format!(
            "Opened Open File dialog with {} suggestions. Type to filter, Up/Down to choose, Enter to open, Esc to cancel.",
            count
        ));
    }

    pub fn close_open_file_popup(&mut self) {
        self.open_file_popup.is_visible = false;
        self.open_file_popup.input.clear();
        self.announce_polite("Closed Open File dialog.");
    }

    pub fn filtered_file_suggestions(&self) -> Vec<PathBuf> {
        if self.open_file_popup.input.trim().is_empty() {
            self.open_file_popup.suggestions.clone()
        } else {
            let query = self.open_file_popup.input.trim().to_lowercase();
            self.open_file_popup
                .suggestions
                .iter()
                .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
                .cloned()
                .collect()
        }
    }

    pub fn clamp_open_file_selection(&mut self) {
        let count = self.filtered_file_suggestions().len();
        if count == 0 {
            self.open_file_popup.selected_index = 0;
        } else if self.open_file_popup.selected_index >= count {
            self.open_file_popup.selected_index = count - 1;
        }
    }

    pub fn scan_file_suggestions(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();

        // 1. Files in current working directory
        if let Ok(entries) = fs::read_dir(&self.cwd) {
            for entry in entries.flatten() {
                if let Ok(ft) = entry.file_type() {
                    if ft.is_file() {
                        let path = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.starts_with('.') && !files.contains(&path) {
                            files.push(path);
                        }
                    }
                }
            }
        }

        // 2. Files in workspace roots (up to depth 5)
        for root in &self.workspace_roots {
            for entry in WalkDir::new(root)
                .max_depth(5)
                .into_iter()
                .filter_entry(|e| {
                    let name = e.file_name().to_string_lossy();
                    name != ".git"
                        && name != "node_modules"
                        && name != "target"
                        && name != "dist"
                        && !name.starts_with('.')
                })
                .flatten()
            {
                if entry.file_type().is_file() {
                    let path = entry.path().to_path_buf();
                    if !files.contains(&path) {
                        files.push(path);
                        if files.len() >= 60 {
                            return files;
                        }
                    }
                }
            }
        }

        files
    }

    pub fn confirm_open_file_popup(&mut self) {
        let filtered = self.filtered_file_suggestions();

        let target = if !self.open_file_popup.input.trim().is_empty() {
            let input_str = self.open_file_popup.input.trim();
            let input_path = PathBuf::from(input_str);
            if input_path.exists() {
                if input_path.is_absolute() {
                    input_path
                } else {
                    self.cwd.join(input_path)
                }
            } else if let Some(suggested) = filtered.get(self.open_file_popup.selected_index) {
                suggested.clone()
            } else if input_path.is_absolute() {
                input_path
            } else {
                self.cwd.join(input_path)
            }
        } else if let Some(suggested) = self
            .open_file_popup
            .suggestions
            .get(self.open_file_popup.selected_index)
        {
            suggested.clone()
        } else {
            let msg = "Open File failed: enter a file path or choose a suggestion.".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            self.close_open_file_popup();
            return;
        };

        self.close_open_file_popup();
        self.open_file_in_editor_with_focus(&target, None, true);
    }
}
