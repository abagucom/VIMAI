use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

pub mod operations;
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
        // 6 action buttons + entries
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
        let query = self.checkout_existing_input.trim().to_lowercase();
        if query.is_empty() {
            self.existing_branches.clone()
        } else {
            self.existing_branches
                .iter()
                .filter(|b| b.to_lowercase().contains(&query))
                .cloned()
                .collect()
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
        "⎇"
    }

    fn command_label(&self) -> String {
        "Git".to_string()
    }

    fn current_branch(&self) -> Option<String> {
        Some(self.current_branch.clone())
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Branch: {}", self.current_branch));
        lines.push("────────────────────────────────────────".to_string());

        let actions = [
            "[Stage All]",
            "[Unstage All]",
            "[Commit Changes]",
            "[Checkout Existing Branch]",
            "[Checkout New Branch]",
            "[Git Push]",
        ];
        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == i { "> " } else { "  " };
            lines.push(format!("{}{}", marker, action));
        }

        if self.commit_mode {
            lines.push(format!("Commit Msg: {}_ (Enter commit, Esc cancel)", self.commit_message));
        }

        if self.checkout_new_mode {
            lines.push(format!("New Branch: {}_ (Enter create, Esc cancel)", self.new_branch_input));
        }

        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(format!(
                "Checkout Branch: {}_ (Arrows select, Enter checkout, Esc cancel)",
                self.checkout_existing_input
            ));
            if filtered.is_empty() {
                lines.push("  (no matching branches)".to_string());
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let marker = if self.selected_branch_idx == i { "> " } else { "  " };
                    let current_marker = if branch == &self.current_branch { " (current)" } else { "" };
                    lines.push(format!("{}{}{}", marker, branch, current_marker));
                }
            }
        }

        lines.push("────────────────────────────────────────".to_string());

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;

        lines.push(format!("Changes ({} staged, {} unstaged):", staged_count, unstaged_count));

        for (i, entry) in self.entries.iter().enumerate() {
            let idx = i + 6;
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

    fn render_styled_lines(&self, _width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let border_fg = Color::Rgb(92, 106, 132);
        let success_fg = Color::Rgb(102, 217, 142);
        let danger_fg = Color::Rgb(247, 118, 142);
        let info_fg = Color::Rgb(130, 170, 255);
        let sel_bg = Color::Rgb(38, 66, 108);

        let mut lines = Vec::new();
        lines.push(Line::from(vec![
            Span::styled("Branch: ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
            Span::styled(self.current_branch.clone(), Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
        ]));
        lines.push(Line::from(Span::styled(
            "────────────────────────────────────────".to_string(),
            Style::default().fg(border_fg),
        )));

        let actions = [
            ("[Stage All]", success_fg),
            ("[Unstage All]", Color::Rgb(255, 203, 107)),
            ("[Commit Changes]", accent),
            ("[Checkout Existing Branch]", info_fg),
            ("[Checkout New Branch]", info_fg),
            ("[Git Push]", Color::Rgb(199, 146, 234)),
        ];
        for (i, (action, action_color)) in actions.iter().enumerate() {
            let is_sel = self.selected == i;
            let row_bg = if is_sel { Some(sel_bg) } else { None };
            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
            lines.push(Line::from(vec![
                Span::styled(
                    if is_sel { "> " } else { "  " },
                    apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                ),
                Span::styled(
                    (*action).to_string(),
                    apply_bg(
                        Style::default()
                            .fg(if is_sel { focus_fg } else { *action_color })
                            .add_modifier(Modifier::BOLD),
                    ),
                ),
            ]));
        }

        if self.commit_mode {
            lines.push(Line::from(vec![
                Span::styled("Commit Msg: ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{}_", self.commit_message), Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                Span::styled(" (Enter commit, Esc cancel)", Style::default().fg(muted_fg)),
            ]));
        }

        if self.checkout_new_mode {
            lines.push(Line::from(vec![
                Span::styled("New Branch: ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{}_", self.new_branch_input), Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                Span::styled(" (Enter create, Esc cancel)", Style::default().fg(muted_fg)),
            ]));
        }

        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(Line::from(vec![
                Span::styled("Checkout Branch: ", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{}_", self.checkout_existing_input), Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                Span::styled(" (Arrows select, Enter checkout, Esc cancel)", Style::default().fg(muted_fg)),
            ]));
            if filtered.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  (no matching branches)".to_string(),
                    Style::default().fg(muted_fg),
                )));
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let is_sel = self.selected_branch_idx == i;
                    let is_cur = branch == &self.current_branch;
                    let row_bg = if is_sel { Some(sel_bg) } else { None };
                    let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
                    let mut spans = vec![
                        Span::styled(
                            if is_sel { "> " } else { "  " },
                            apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                        ),
                        Span::styled(
                            branch.clone(),
                            apply_bg(
                                Style::default()
                                    .fg(if is_sel { focus_fg } else { primary_fg })
                                    .add_modifier(if is_sel || is_cur { Modifier::BOLD } else { Modifier::empty() }),
                            ),
                        ),
                    ];
                    if is_cur {
                        spans.push(Span::styled(
                            " (current)",
                            apply_bg(Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
        }

        lines.push(Line::from(Span::styled(
            "────────────────────────────────────────".to_string(),
            Style::default().fg(border_fg),
        )));

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;

        lines.push(Line::from(vec![
            Span::styled("Changes (", Style::default().fg(primary_fg).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} staged", staged_count), Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
            Span::styled(", ", Style::default().fg(muted_fg)),
            Span::styled(format!("{} unstaged", unstaged_count), Style::default().fg(Color::Rgb(255, 203, 107)).add_modifier(Modifier::BOLD)),
            Span::styled("):", Style::default().fg(primary_fg).add_modifier(Modifier::BOLD)),
        ]));

        for (i, entry) in self.entries.iter().enumerate() {
            let idx = i + 6;
            let is_sel = self.selected == idx;
            let row_bg = if is_sel { Some(sel_bg) } else { None };
            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
            let file_name = entry
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let status_color = match entry.status.as_str() {
                "D" => danger_fg,
                "A" | "??" => success_fg,
                _ => Color::Rgb(255, 203, 107),
            };
            let mut spans = vec![Span::styled(
                if is_sel { "> " } else { "  " },
                apply_bg(Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
            )];
            if entry.staged {
                spans.push(Span::styled(
                    "[STAGED] ",
                    apply_bg(Style::default().fg(success_fg).add_modifier(Modifier::BOLD)),
                ));
            }
            spans.push(Span::styled(
                format!("{}: ", entry.status),
                apply_bg(Style::default().fg(status_color).add_modifier(Modifier::BOLD)),
            ));
            let mut name_style = Style::default().fg(if is_sel { focus_fg } else { primary_fg });
            if entry.status == "D" {
                name_style = name_style.add_modifier(Modifier::CROSSED_OUT);
            }
            if is_sel {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }
            spans.push(Span::styled(file_name, apply_bg(name_style)));
            lines.push(Line::from(spans));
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
            5 => {
                self.push_action()
            }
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
                KeyCode::Home => {
                    self.selected_branch_idx = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    let count = self.filtered_existing_branches().len();
                    if count > 0 {
                        self.selected_branch_idx = count - 1;
                    }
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

        if self.checkout_new_mode {
            match code {
                KeyCode::Esc => {
                    self.checkout_new_mode = false;
                    self.new_branch_input.clear();
                    return Vec::new();
                }
                KeyCode::Enter => {
                    let branch = self.new_branch_input.trim().to_string();
                    if branch.is_empty() {
                        return vec![SidebarCommand::SetStatus("Branch name cannot be empty".to_string())];
                    }
                    let res = self.checkout_new_branch(&branch);
                    self.checkout_new_mode = false;
                    self.new_branch_input.clear();
                    self.refresh();
                    return match res {
                        Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
                        Err(err) => vec![SidebarCommand::SetStatus(format!("Error: {}", err))],
                    };
                }
                KeyCode::Home => {
                    self.selected_branch_idx = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    let count = self.filtered_existing_branches().len();
                    if count > 0 {
                        self.selected_branch_idx = count - 1;
                    }
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.new_branch_input.pop();
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.new_branch_input.push(c);
                    return Vec::new();
                }
                _ => return Vec::new(),
            }
        }

        if self.checkout_existing_mode {
            match code {
                KeyCode::Esc => {
                    self.checkout_existing_mode = false;
                    self.checkout_existing_input.clear();
                    return Vec::new();
                }
                KeyCode::Enter => {
                    let filtered = self.filtered_existing_branches();
                    let target = if let Some(b) = filtered.get(self.selected_branch_idx) {
                        b.clone()
                    } else if !self.checkout_existing_input.trim().is_empty() {
                        self.checkout_existing_input.trim().to_string()
                    } else {
                        return Vec::new();
                    };
                    self.checkout_existing_mode = false;
                    self.checkout_existing_input.clear();
                    let res = self.checkout_branch(&target);
                    self.refresh();
                    return match res {
                        Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
                        Err(err) => vec![SidebarCommand::SetStatus(format!("Error: {}", err))],
                    };
                }
                KeyCode::Up | KeyCode::BackTab => {
                    if self.selected_branch_idx > 0 {
                        self.selected_branch_idx -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Tab => {
                    let count = self.filtered_existing_branches().len();
                    if count > 0 && self.selected_branch_idx + 1 < count {
                        self.selected_branch_idx += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Home => {
                    self.selected_branch_idx = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    let count = self.filtered_existing_branches().len();
                    if count > 0 {
                        self.selected_branch_idx = count - 1;
                    }
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.checkout_existing_input.pop();
                    self.selected_branch_idx = 0;
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.checkout_existing_input.push(c);
                    self.selected_branch_idx = 0;
                    return Vec::new();
                }
                _ => return Vec::new(),
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up => {
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Home => {
                    self.selected = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    let total = self.selectable_count();
                    if total > 0 {
                        self.selected = total - 1;
                    }
                    return Vec::new();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(8);
                    return Vec::new();
                }
                KeyCode::PageDown => {
                    let total = self.selectable_count();
                    if total > 0 {
                        self.selected = (self.selected + 8).min(total - 1);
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
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            if row >= 9 && row < 9 + filtered.len() {
                let target = filtered[row - 9].clone();
                self.checkout_existing_mode = false;
                self.checkout_existing_input.clear();
                let res = self.checkout_branch(&target);
                self.refresh();
                return match res {
                    Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
                    Err(err) => vec![SidebarCommand::SetStatus(format!("Error: {}", err))],
                };
            }
        }

        if row >= 2 && row <= 7 {
            self.execute_by_index(row - 2, config)
        } else if row >= 10 && !self.commit_mode && !self.checkout_new_mode && !self.checkout_existing_mode {
            self.execute_by_index(6 + (row - 10), config)
        } else if row < 6 {
            self.execute_by_index(row, config)
        } else {
            Vec::new()
        }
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
        if let Ok(content) = std::fs::read_to_string(&head_path) {
            if Some(&content) != self.last_known_head_content.as_ref() {
                self.last_known_head_content = Some(content);
                changed = true;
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
        assert!(lines.iter().any(|l| l.contains("[Checkout Existing Branch]")));
        assert!(lines.iter().any(|l| l.contains("[Checkout New Branch]")));
        assert!(lines.iter().any(|l| l.contains("[Git Push]")));
    }
}
