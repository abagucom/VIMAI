use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

#[derive(Debug, Clone)]
pub struct GitFileEntry {
    pub path: PathBuf,
    pub status: String,
    pub staged: bool,
}

pub struct GitPlugin {
    pub cwd: PathBuf,
    pub current_branch: String,
    pub entries: Vec<GitFileEntry>,
    pub selected: usize,
    pub commit_message: String,
    pub commit_mode: bool,
}

impl GitPlugin {
    pub fn new(cwd: &Path) -> Self {
        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            current_branch: "master".to_string(),
            entries: Vec::new(),
            selected: 0,
            commit_message: String::new(),
            commit_mode: false,
        };
        plugin.refresh();
        plugin
    }

    pub fn refresh(&mut self) {
        self.entries.clear();

        // Branch
        let branch_out = Command::new("git")
            .args(["branch", "--show-current"])
            .current_dir(&self.cwd)
            .output();
        if let Ok(out) = branch_out {
            let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !b.is_empty() {
                self.current_branch = b;
            }
        }

        // Status
        let status_out = Command::new("git")
            .args(["status", "--porcelain=1", "-uall"])
            .current_dir(&self.cwd)
            .output();
        if let Ok(out) = status_out {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if line.len() < 3 {
                    continue;
                }
                let x = &line[0..1];
                let y = &line[1..2];
                let file_str = line[3..].trim();
                let path = self.cwd.join(file_str);

                if x != " " && x != "?" {
                    self.entries.push(GitFileEntry {
                        path: path.clone(),
                        status: x.to_string(),
                        staged: true,
                    });
                }
                if y != " " && y != "?" {
                    self.entries.push(GitFileEntry {
                        path: path.clone(),
                        status: y.to_string(),
                        staged: false,
                    });
                } else if x == "?" {
                    self.entries.push(GitFileEntry {
                        path,
                        status: "?".to_string(),
                        staged: false,
                    });
                }
            }
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub fn selectable_count(&self) -> usize {
        // 3 action buttons + entries
        3 + self.entries.len()
    }

    pub fn stage_all(&mut self) {
        let _ = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&self.cwd)
            .status();
        self.refresh();
    }

    pub fn unstage_all(&mut self) {
        let _ = Command::new("git")
            .args(["reset"])
            .current_dir(&self.cwd)
            .status();
        self.refresh();
    }

    pub fn commit(&mut self) {
        if !self.commit_message.is_empty() {
            let _ = Command::new("git")
                .args(["commit", "-m", &self.commit_message])
                .current_dir(&self.cwd)
                .status();
            self.commit_message.clear();
            self.commit_mode = false;
            self.refresh();
        }
    }
}

impl SidebarPlugin for GitPlugin {
    fn id(&self) -> &'static str {
        "git"
    }

    fn label(&self) -> &'static str {
        "git"
    }

    fn icon(&self) -> &'static str {
        "🌿"
    }

    fn command_label(&self) -> String {
        "Git".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Branch: {}", self.current_branch));
        lines.push("────────────────────────────────────────".to_string());

        let actions = ["[Stage All]", "[Unstage All]", "[Commit Changes]"];
        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == i { "> " } else { "  " };
            lines.push(format!("{}{}", marker, action));
        }

        if self.commit_mode {
            lines.push(format!("Commit Msg: {}_ (Enter commit, Esc cancel)", self.commit_message));
        }

        lines.push("────────────────────────────────────────".to_string());

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;

        lines.push(format!("Changes ({} staged, {} unstaged):", staged_count, unstaged_count));

        for (i, entry) in self.entries.iter().enumerate() {
            let idx = i + 3;
            let marker = if self.selected == idx { "> " } else { "  " };
            let prefix = if entry.staged { "[STAGED] " } else { "" };
            let file_name = entry
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            lines.push(format!(
                "{}{}{}: {}",
                marker, prefix, entry.status, file_name
            ));
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        match index {
            0 => {
                self.stage_all();
                Vec::new()
            }
            1 => {
                self.unstage_all();
                Vec::new()
            }
            2 => {
                self.commit_mode = true;
                Vec::new()
            }
            _ => {
                let entry_idx = index - 3;
                if let Some(entry) = self.entries.get(entry_idx) {
                    vec![SidebarCommand::OpenFile {
                        path: entry.path.clone(),
                        line: None,
                        focus: true,
                        add_to_open_editors: true,
                    }]
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.commit_mode {
            match code {
                KeyCode::Esc => {
                    self.commit_mode = false;
                    self.commit_message.clear();
                    return Vec::new();
                }
                KeyCode::Enter => {
                    self.commit();
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.commit_message.pop();
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.commit_message.push(c);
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
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Enter => {
                    return self.execute_by_index(self.selected, config);
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.execute_by_index(row, config)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.refresh();
        vec![SidebarCommand::ClearStatus]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn git_plugin_renders_and_initializes() {
        let dir = tempdir().unwrap();
        let plugin = GitPlugin::new(dir.path());
        assert_eq!(plugin.id(), "git");
        let lines = plugin.render_lines(40);
        assert!(!lines.is_empty());
        assert!(lines.iter().any(|l| l.contains("Branch:")));
        assert!(lines.iter().any(|l| l.contains("[Stage All]")));
        assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
        assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
    }
}
