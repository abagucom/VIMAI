pub mod input;
pub mod operations;
pub mod render;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::{filter_case_insensitive_contains, sync_mtime};
use crate::ui::icons::ICON_GIT;

pub use operations::{
    query_branches, query_current_branch, query_git_status, run_git_checkout,
    run_git_checkout_new_branch, run_git_commit, run_git_push, run_git_stage_all,
    run_git_unstage_all, GitFileEntry,
};

pub struct GitPlugin {
    pub cwd: PathBuf,
    pub current_branch: String,
    pub entries: Vec<GitFileEntry>,
    pub selected: usize,
    pub commit_message: String,
    pub commit_mode: bool,
    pub checkout_existing_mode: bool,
    pub existing_branches: Vec<String>,
    pub selected_branch_idx: usize,
    pub checkout_existing_input: String,
    pub checkout_new_mode: bool,
    pub new_branch_input: String,
    pub last_known_index_mtime: Option<std::time::SystemTime>,
    pub last_known_head_mtime: Option<std::time::SystemTime>,
    pub last_known_head_content: Option<String>,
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
            checkout_existing_mode: false,
            existing_branches: Vec::new(),
            selected_branch_idx: 0,
            checkout_existing_input: String::new(),
            checkout_new_mode: false,
            new_branch_input: String::new(),
            last_known_index_mtime: None,
            last_known_head_mtime: None,
            last_known_head_content: None,
        };
        plugin.refresh();
        plugin
    }

    pub fn refresh(&mut self) {
        self.current_branch = query_current_branch(&self.cwd);
        self.entries = query_git_status(&self.cwd);
        let head_path = self.cwd.join(".git").join("HEAD");
        if let Ok(content) = std::fs::read_to_string(&head_path) {
            self.last_known_head_content = Some(content);
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub fn selectable_count(&self) -> usize {
        6 + self.entries.len()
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

    pub fn start_checkout_existing(&mut self) {
        self.commit_mode = false;
        self.checkout_new_mode = false;
        self.checkout_existing_mode = true;
        self.checkout_existing_input.clear();
        self.existing_branches = query_branches(&self.cwd);
        self.selected_branch_idx = self
            .existing_branches
            .iter()
            .position(|b| b == &self.current_branch)
            .unwrap_or(0);
    }

    pub fn start_checkout_new(&mut self) {
        self.commit_mode = false;
        self.checkout_existing_mode = false;
        self.checkout_new_mode = true;
        self.new_branch_input.clear();
    }

    pub fn checkout_branch(&mut self, branch: &str) -> Result<String, String> {
        let res = run_git_checkout(&self.cwd, branch);
        self.refresh();
        res
    }

    pub fn checkout_new_branch(&mut self, new_branch: &str) -> Result<String, String> {
        let res = run_git_checkout_new_branch(&self.cwd, new_branch);
        self.refresh();
        res
    }

    pub fn push(&mut self) -> Result<String, String> {
        run_git_push(&self.cwd)
    }

    pub fn push_action(&mut self) -> Vec<SidebarCommand> {
        self.commit_mode = false;
        self.checkout_existing_mode = false;
        self.checkout_new_mode = false;
        let res = self.push();
        self.refresh();
        match res {
            Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
            Err(err) => vec![SidebarCommand::SetStatus(format!("Push failed: {}", err))],
        }
    }

    pub fn filtered_existing_branches(&self) -> Vec<String> {
        filter_case_insensitive_contains(&self.existing_branches, &self.checkout_existing_input)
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
        ICON_GIT
    }

    fn command_label(&self) -> String {
        "Git".to_string()
    }

    fn current_branch(&self) -> Option<String> {
        Some(self.current_branch.clone())
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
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
                self.checkout_existing_mode = false;
                self.checkout_new_mode = false;
                Vec::new()
            }
            3 => {
                self.start_checkout_existing();
                Vec::new()
            }
            4 => {
                self.start_checkout_new();
                Vec::new()
            }
            5 => self.push_action(),
            _ => {
                let entry_idx = index - 6;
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
        self.handle_git_key(code, modifiers, config)
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_git_click(row, config)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.refresh();
        vec![SidebarCommand::ClearStatus]
    }

    fn poll_events(&mut self) -> bool {
        let mut changed = false;
        let index_path = self.cwd.join(".git").join("index");
        if sync_mtime(&index_path, &mut self.last_known_index_mtime) {
            changed = true;
        }
        let head_path = self.cwd.join(".git").join("HEAD");
        if sync_mtime(&head_path, &mut self.last_known_head_mtime) {
            changed = true;
        }
        if let Ok(content) = std::fs::read_to_string(&head_path) {
            if Some(&content) != self.last_known_head_content.as_ref() {
                self.last_known_head_content = Some(content);
                changed = true;
            }
        }
        if changed {
            self.refresh();
        }
        changed
    }
}
