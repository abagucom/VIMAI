use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

pub mod operations;
pub use operations::{
    query_current_branch, query_git_status, run_git_commit, run_git_stage_all,
    run_git_unstage_all, GitFileEntry,
};

pub struct GitPlugin {
    pub cwd: PathBuf,
    pub current_branch: String,
    pub entries: Vec<GitFileEntry>,
    pub selected: usize,
    pub commit_message: String,
    pub commit_mode: bool,
    pub last_known_index_mtime: Option<std::time::SystemTime>,
    pub last_known_head_mtime: Option<std::time::SystemTime>,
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
            last_known_index_mtime: None,
            last_known_head_mtime: None,
        };
        plugin.refresh();
        plugin
    }

    pub fn refresh(&mut self) {
        self.current_branch = query_current_branch(&self.cwd);
        self.entries = query_git_status(&self.cwd);

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub fn selectable_count(&self) -> usize {
        // 3 action buttons + entries
        3 + self.entries.len()
    }

    pub fn stage_all(&mut self) {
        run_git_stage_all(&self.cwd);
        self.refresh();
    }

    pub fn unstage_all(&mut self) {
        run_git_unstage_all(&self.cwd);
        self.refresh();
    }

    pub fn commit(&mut self) {
        if !self.commit_message.is_empty() {
            run_git_commit(&self.cwd, &self.commit_message);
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

    fn poll_events(&mut self) -> bool {
        let mut changed = false;
        let index_path = self.cwd.join(".git").join("index");
        if let Ok(meta) = std::fs::metadata(&index_path) {
            if let Ok(mtime) = meta.modified() {
                if Some(mtime) != self.last_known_index_mtime {
                    self.last_known_index_mtime = Some(mtime);
                    changed = true;
                }
            }
        }
        let head_path = self.cwd.join(".git").join("HEAD");
        if let Ok(meta) = std::fs::metadata(&head_path) {
            if let Ok(mtime) = meta.modified() {
                if Some(mtime) != self.last_known_head_mtime {
                    self.last_known_head_mtime = Some(mtime);
                    changed = true;
                }
            }
        }
        if changed {
            self.refresh();
            true
        } else {
            false
        }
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

