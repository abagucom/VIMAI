pub mod operations;
pub mod tree;
pub mod types;


use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::swap_file::process_swap_files;

pub use types::{DeletedItem, ExplorerPlugin, TreeItem};

impl ExplorerPlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from(tree::WORKSPACE_HEADER_PATH));
        expanded.insert(cwd.to_path_buf());

        #[cfg(target_os = "linux")]
        let inotify_fd = {
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            if fd >= 0 {
                Some(fd)
            } else {
                None
            }
        };

        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            expanded,
            selected: 0,
            selected_files: Vec::new(),
            items: Vec::new(),
            create_mode: None,
            create_name: String::new(),
            external_picker_mode: None,
            deleted_history: Vec::new(),
            git_status_cache: HashMap::new(),
            last_selected_root: None,
            workspace_name: None,
            #[cfg(target_os = "linux")]
            inotify_fd,
            #[cfg(target_os = "linux")]
            watched_wds: HashMap::new(),
            git_dirty: false,
            last_git_event: None,
            last_known_index_mtime: HashMap::new(),
            last_known_head_mtime: HashMap::new(),
        };
        plugin.sync_watches();
        plugin.refresh_git_status();
        plugin.rebuild_tree();
        plugin
    }

    pub fn selectable_count(&self) -> usize {
        self.items.len()
    }

    fn preview_selected_command(&self) -> Vec<SidebarCommand> {
        if let Some(item) = self.items.get(self.selected) {
            if !item.is_dir && item.depth > 0 {
                let open_path = self.get_preview_path_for_item(item);
                return vec![SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: false,
                    add_to_open_editors: false,
                }];
            }
        }
        vec![SidebarCommand::Noop]
    }
}

impl SidebarPlugin for ExplorerPlugin {
    fn id(&self) -> &'static str {
        "explorer"
    }

    fn label(&self) -> &'static str {
        "explorer"
    }

    fn icon(&self) -> &'static str {
        "📁"
    }

    fn command_label(&self) -> String {
        "Explorer".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();

        if let Some(ref mode) = self.create_mode {
            lines.push(format!("new {}: {}_ (Enter create, Esc cancel)", mode, self.create_name));
        }

        for (i, item) in self.items.iter().enumerate() {
            let marker = if self.selected == i { "> " } else { "  " };

            if item.depth == 0 {
                // Root workspace section header (e.g. WORKSPACE)
                let header_label = self.workspace_name
                    .as_deref()
                    .unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) { "▾" } else { "▸" };
                lines.push(format!("{}{} {}", marker, expand_arrow, header_label.to_uppercase()));
            } else {
                let visual_depth = item.depth.saturating_sub(1);
                let indent = "  ".repeat(visual_depth);
                let is_multi_selected = !item.is_dir && self.selected_files.contains(&item.path);
                let icon = if item.is_dir {
                    if self.expanded.contains(&item.path) { "▾ 📁 " } else { "▸ 📁 " }
                } else if is_multi_selected {
                    "✓ 📄 "
                } else {
                    "  📄 "
                };
                let git_badge = if let Some(ref st) = item.git_status {
                    format!(" [{}]", st)
                } else {
                    String::new()
                };
                lines.push(format!("{}{}{}{}{}", marker, indent, icon, item.name, git_badge));
            }
        }

        lines
    }

    fn render_styled_lines(&self, _width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let mut lines = Vec::new();

        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let sel_bg = Color::Rgb(38, 66, 108);

        if let Some(ref mode) = self.create_mode {
            lines.push(Line::from(vec![
                Span::styled(format!("new {}: ", mode), Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{}_", self.create_name), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(" (Enter create, Esc cancel)", Style::default().fg(Color::Rgb(148, 160, 180))),
            ]));
        }

        for (i, item) in self.items.iter().enumerate() {
            let is_selected = self.selected == i;
            let marker = if is_selected { "> " } else { "  " };
            let apply_sel_bg = |s: Style| if is_selected { s.bg(sel_bg) } else { s };

            if item.depth == 0 {
                let header_label = self.workspace_name
                    .as_deref()
                    .unwrap_or(item.name.as_str());
                let expand_arrow = if self.expanded.contains(&item.path) { "▾" } else { "▸" };
                let marker_style = apply_sel_bg(if is_selected {
                    Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                });
                let hdr_fg = if is_selected { focus_fg } else { accent };
                lines.push(Line::from(vec![
                    Span::styled(marker, marker_style),
                    Span::styled(
                        format!("{} {}", expand_arrow, header_label.to_uppercase()),
                        apply_sel_bg(Style::default().fg(hdr_fg).add_modifier(Modifier::BOLD)),
                    ),
                ]));
            } else {
                let visual_depth = item.depth.saturating_sub(1);
                let indent = "  ".repeat(visual_depth);
                let is_multi_selected = !item.is_dir && self.selected_files.contains(&item.path);
                let (check_span, icon_text) = if item.is_dir {
                    let dir_icon = if self.expanded.contains(&item.path) { "▾ 📁 " } else { "▸ 📁 " };
                    (None, dir_icon)
                } else if is_multi_selected {
                    (
                        Some(Span::styled(
                            "✓ ",
                            apply_sel_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                        )),
                        "📄 ",
                    )
                } else {
                    (None, "  📄 ")
                };

                let marker_style = apply_sel_bg(if is_selected {
                    Style::default().fg(focus_fg).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                });

                let (file_style, badge_style) = if item.is_deleted || (!item.is_dir && item.git_status.as_deref() == Some("D")) {
                    (
                        Style::default().add_modifier(Modifier::CROSSED_OUT).fg(Color::Red),
                        Style::default().fg(Color::Red),
                    )
                } else if let Some(ref st) = item.git_status {
                    match st.as_str() {
                        "*" | "M" | "D" => (
                            Style::default().fg(Color::Red),
                            Style::default().fg(Color::Red),
                        ),
                        "A" | "U" | "?" => (
                            Style::default().fg(Color::Green),
                            Style::default().fg(Color::Green),
                        ),
                        _ => (Style::default(), Style::default()),
                    }
                } else {
                    (
                        if is_selected {
                            Style::default().fg(focus_fg)
                        } else {
                            Style::default()
                        },
                        Style::default(),
                    )
                };

                let mut name_style = apply_sel_bg(file_style);
                if is_selected || is_multi_selected {
                    name_style = name_style.add_modifier(Modifier::BOLD);
                }

                let mut spans = vec![
                    Span::styled(marker, marker_style),
                    Span::styled(indent, apply_sel_bg(Style::default())),
                ];
                if let Some(check) = check_span {
                    spans.push(check);
                }
                spans.push(Span::styled(icon_text, apply_sel_bg(Style::default())));
                spans.push(Span::styled(item.name.clone(), name_style));

                if let Some(ref st) = item.git_status {
                    spans.push(Span::styled(format!(" [{}]", st), apply_sel_bg(badge_style)));
                }

                lines.push(Line::from(spans));
            }
        }

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn set_selected_index(&mut self, index: usize) {
        if !self.items.is_empty() {
            self.selected = index.min(self.items.len().saturating_sub(1));
            self.update_last_selected_root();
        }
    }

    fn scroll_by(&mut self, delta: i32) {
        if !self.items.is_empty() {
            let max_idx = self.items.len().saturating_sub(1);
            if delta < 0 {
                self.selected = self.selected.saturating_sub((-delta) as usize);
            } else {
                self.selected = (self.selected + delta as usize).min(max_idx);
            }
            self.update_last_selected_root();
        }
    }

    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        self.update_last_selected_root();
        if let Some(item) = self.items.get(index).cloned() {
            if item.is_dir {
                if self.expanded.contains(&item.path) {
                    self.expanded.remove(&item.path);
                } else {
                    self.expanded.insert(item.path);
                }
                self.rebuild_tree();
                Vec::new()
            } else {
                let open_path = self.get_preview_path_for_item(&item);
                process_swap_files(&open_path, &config.explorer.swap_file_action, &self.cwd);
                vec![SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: true,
                    add_to_open_editors: true,
                }]
            }
        } else {
            Vec::new()
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.create_mode.is_some() {
            match code {
                KeyCode::Esc => {
                    self.create_mode = None;
                    self.create_name.clear();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    self.commit_create();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Backspace => {
                    self.create_name.pop();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.create_name.push(c);
                    return vec![SidebarCommand::Noop];
                }
                _ => return vec![SidebarCommand::Noop],
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up => {
                    if self.selected > 0 {
                        self.selected -= 1;
                        self.update_last_selected_root();
                    }
                    return self.preview_selected_command();
                }
                KeyCode::Down => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                        self.update_last_selected_root();
                    }
                    return self.preview_selected_command();
                }
                KeyCode::Home => {
                    self.selected = 0;
                    self.update_last_selected_root();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::End => {
                    let count = self.selectable_count();
                    if count > 0 {
                        self.selected = count - 1;
                        self.update_last_selected_root();
                    }
                    return self.preview_selected_command();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(10);
                    self.update_last_selected_root();
                    return self.preview_selected_command();
                }
                KeyCode::PageDown => {
                    let count = self.selectable_count();
                    if count > 0 {
                        self.selected = (self.selected + 10).min(count - 1);
                        self.update_last_selected_root();
                    }
                    return self.preview_selected_command();
                }
                KeyCode::Left | KeyCode::Right => {
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Esc => {
                    self.clear_selected_files();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => {
                    return self.execute_by_index(self.selected, config);
                }
                KeyCode::Char(' ') => {
                    if let Some(item) = self.items.get(self.selected) {
                        if item.is_dir {
                            let path = item.path.clone();
                            if self.expanded.contains(&path) {
                                self.expanded.remove(&path);
                            } else {
                                self.expanded.insert(path);
                            }
                            self.rebuild_tree();
                            return vec![SidebarCommand::Noop];
                        }
                    }
                    return self.toggle_select_file_at(self.selected);
                }
                KeyCode::Char('c') => {
                    return self.compare_selected_files();
                }
                KeyCode::Delete => {
                    self.delete_selected();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('d') => {
                    self.create_auto_dir();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('n') => {
                    if let Some(path) = self.create_auto_file() {
                        return vec![SidebarCommand::OpenFile {
                            path,
                            line: None,
                            focus: false,
                            add_to_open_editors: false,
                        }];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::F(2) => {
                    if let Some((path, is_dir)) = self.get_selected_item() {
                        if is_dir {
                            return vec![SidebarCommand::RenameFolder(Some(path))];
                        } else {
                            return vec![SidebarCommand::RenameFile(Some(path))];
                        }
                    }
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        } else if modifiers == KeyModifiers::SHIFT {
            match code {
                KeyCode::Up => {
                    self.select_file_at(self.selected);
                    if self.selected > 0 {
                        self.selected -= 1;
                        self.update_last_selected_root();
                    }
                    self.select_file_at(self.selected);
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Down => {
                    self.select_file_at(self.selected);
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                        self.update_last_selected_root();
                    }
                    self.select_file_at(self.selected);
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        }

        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        let index = if self.create_mode.is_some() {
            if row == 0 {
                return Vec::new();
            }
            row - 1
        } else {
            row
        };
        self.execute_by_index(index, config)
    }

    fn get_selected_path(&self) -> Option<PathBuf> {
        self.get_selected_item().map(|(p, _)| p)
    }

    fn selected_files(&self) -> &[PathBuf] {
        &self.selected_files
    }

    fn toggle_selection_at(&mut self, row: usize) -> Vec<SidebarCommand> {
        let index = if self.create_mode.is_some() {
            if row == 0 {
                return Vec::new();
            }
            row - 1
        } else {
            row
        };
        self.toggle_select_file_at(index)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if let Some(item) = self.items.get(self.selected) {
            if !item.is_dir && item.depth > 0 {
                let open_path = self.get_preview_path_for_item(item);
                cmds.push(SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: false,
                    add_to_open_editors: false,
                });
            }
        }
        cmds
    }

    fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        self.execute_file_action(action_id)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        for r in &self.roots {
            self.expanded.insert(r.clone());
        }
        if let Some(ref last) = self.last_selected_root {
            if !self.roots.contains(last) {
                self.last_selected_root = None;
            }
        }
        self.selected_files.retain(|p| {
            self.roots.iter().any(|r| p.starts_with(r))
                && (p.exists()
                    || self.deleted_history.iter().any(|d| d.original_path == *p)
                    || self.git_status_cache.get(p).is_some_and(|s| s == "D"))
        });
        self.rebuild_tree();
        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    fn set_workspace_name(&mut self, name: Option<String>) {
        self.workspace_name = name;
        self.rebuild_tree();
    }

    fn poll_events(&mut self) -> bool {
        self.poll_events()
    }
}
