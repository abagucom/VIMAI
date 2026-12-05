use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::super::types::{OpenFolderPopup, VimaiApp};

impl VimaiApp {
    pub fn show_open_folder_popup(&mut self) {
        let suggestions = self.scan_folder_suggestions();
        let count = suggestions.len();
        self.open_folder_popup = OpenFolderPopup {
            is_visible: true,
            input: String::new(),
            selected_index: 0,
            suggestions,
        };
        self.announce_polite(&format!(
            "Opened Open Folder dialog with {} suggestions. Type path or Up/Down to choose, Enter to open, Esc to cancel.",
            count
        ));
    }

    pub fn close_open_folder_popup(&mut self) {
        self.open_folder_popup.is_visible = false;
        self.open_folder_popup.input.clear();
        self.announce_polite("Closed Open Folder dialog.");
    }

    pub fn filtered_folder_suggestions(&self) -> Vec<PathBuf> {
        if self.open_folder_popup.input.trim().is_empty() {
            self.open_folder_popup.suggestions.clone()
        } else {
            let query = self.open_folder_popup.input.trim().to_lowercase();
            self.open_folder_popup
                .suggestions
                .iter()
                .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
                .cloned()
                .collect()
        }
    }

    pub fn clamp_open_folder_selection(&mut self) {
        let count = self.filtered_folder_suggestions().len();
        if count == 0 {
            self.open_folder_popup.selected_index = 0;
        } else if self.open_folder_popup.selected_index >= count {
            self.open_folder_popup.selected_index = count - 1;
        }
    }

    pub fn scan_folder_suggestions(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for root in &self.workspace_roots {
            if !dirs.contains(root) {
                dirs.push(root.clone());
            }
        }
        if let Ok(entries) = fs::read_dir(&self.cwd) {
            for entry in entries.flatten() {
                if let Ok(ft) = entry.file_type() {
                    if ft.is_dir() {
                        let path = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.starts_with('.') && !dirs.contains(&path) {
                            dirs.push(path);
                        }
                    }
                }
            }
        }
        dirs
    }

    pub fn confirm_open_folder_popup(&mut self) {
        let filtered = self.filtered_folder_suggestions();
        let target = if !self.open_folder_popup.input.trim().is_empty() {
            let input_path = PathBuf::from(self.open_folder_popup.input.trim());
            let candidate = if input_path.is_absolute() {
                input_path
            } else {
                self.cwd.join(input_path)
            };
            if candidate.exists() {
                candidate
            } else if let Some(suggested) = filtered.get(self.open_folder_popup.selected_index) {
                suggested.clone()
            } else {
                candidate
            }
        } else if let Some(suggested) = filtered.get(self.open_folder_popup.selected_index) {
            suggested.clone()
        } else {
            self.cwd.clone()
        };

        self.close_open_folder_popup();
        self.open_folder_in_new_window(&target);
    }

    pub fn open_folder_in_new_window(&mut self, folder: &Path) {
        let current_exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("vimai"));
        let folder_path = if folder.exists() {
            folder.to_path_buf()
        } else {
            let _ = fs::create_dir_all(folder);
            folder.to_path_buf()
        };

        let display_name = folder_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| folder_path.to_string_lossy().to_string());

        let is_vimai_bin = current_exe
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s == "vimai")
            .unwrap_or(false);

        if !is_vimai_bin || cfg!(test) {
            self.status_message = Some(format!("Opened '{}' in new window", display_name));
            return;
        }

        let mut spawned = false;
        let terms = [
            ("x-terminal-emulator", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("gnome-terminal", vec!["--", current_exe.to_str().unwrap_or("vimai")]),
            ("ptyxis", vec!["--", current_exe.to_str().unwrap_or("vimai")]),
            ("alacritty", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("kitty", vec![current_exe.to_str().unwrap_or("vimai")]),
            ("konsole", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
            ("wezterm", vec!["start", "--", current_exe.to_str().unwrap_or("vimai")]),
            ("xterm", vec!["-e", current_exe.to_str().unwrap_or("vimai")]),
        ];

        for (term, args) in terms {
            if Command::new(term)
                .args(&args)
                .current_dir(&folder_path)
                .spawn()
                .is_ok()
            {
                spawned = true;
                break;
            }
        }

        if !spawned {
            let _ = Command::new(&current_exe)
                .current_dir(&folder_path)
                .spawn();
        }

        self.status_message = Some(format!("Opened '{}' in new window", display_name));
    }
}

