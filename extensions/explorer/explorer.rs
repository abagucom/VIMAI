use std::{
    any::Any,
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, prelude::Position, text::Line};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{contains_point, cursor_position_in_area, SidebarCommand, SidebarExtension};
use crate::config::ShortcutsConfig;

pub const EXPLORER_SIDEBAR_EXTENSION_ID: &str = "explorer";
pub const SIDEBAR_NAV_ORDER: usize = 0;

pub const MAX_EXPLORER_ITEMS: usize = 5000;
pub const EXPLORER_CREATE_PROMPT_PREFIX: &str = "new ";
pub const EXPLORER_CREATE_PROMPT_SEPARATOR: &str = ": ";
pub const EXPLORER_CREATE_PROMPT_SUFFIX: &str = "_ (Enter create, Esc cancel)";
pub const EXPLORER_CREATE_PROMPT_ROW: usize = 1;

#[derive(Clone)]
struct ExplorerItem {
    is_dir: bool,
    name: String,
    path: PathBuf,
}

#[derive(Clone)]
struct ExplorerEntry {
    item: ExplorerItem,
    depth: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExplorerCreateMode {
    Directory,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct PersistedExplorerState {
    root: String,
    #[serde(default)]
    expanded: BTreeSet<String>,
}

pub struct ExplorerSidebar {
    pub(crate) root: PathBuf,
    pub(crate) selected: usize,
    pub(crate) scroll: usize,
    pub(crate) expanded: BTreeSet<PathBuf>,
    pub(crate) new_prefix_pending: bool,
    pub(crate) create_mode: Option<ExplorerCreateMode>,
    pub(crate) create_name: String,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    _config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let s = ExplorerSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(EXPLORER_SIDEBAR_EXTENSION_ID),
        persisted.explorer_root.as_deref(),
        &persisted.explorer_expanded,
    );
    crate::extensions::extension_log(EXPLORER_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl ExplorerSidebar {
    pub fn new(
        cwd: &Path,
        persisted: Option<&Value>,
        legacy_root: Option<&str>,
        legacy_expanded: &BTreeSet<String>,
    ) -> Self {
        let mut sidebar = Self {
            root: cwd.to_path_buf(),
            selected: 0,
            scroll: 0,
            expanded: BTreeSet::new(),
            new_prefix_pending: false,
            create_mode: None,
            create_name: String::new(),
        };

        if let Some(value) = persisted {
            sidebar.restore_state(cwd, Some(value));
        } else {
            sidebar.root = legacy_root
                .map(PathBuf::from)
                .filter(|path| path.is_dir())
                .unwrap_or_else(|| cwd.to_path_buf());
            sidebar.expanded = legacy_expanded.iter().map(PathBuf::from).collect();
            sidebar.retain_expanded_in_root();
        }

        sidebar
    }

    fn start_create(&mut self, mode: ExplorerCreateMode) -> Vec<SidebarCommand> {
        self.new_prefix_pending = false;
        self.create_mode = Some(mode);
        self.create_name.clear();
        match self.create_target_directory() {
            Ok(_) => vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError],
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn cancel_create(&mut self) -> Vec<SidebarCommand> {
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }

    fn create_target_directory(&self) -> io::Result<PathBuf> {
        let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
        if entries.is_empty() {
            return Ok(self.root.clone());
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        let item = &entries[selected].item;
        if item.is_dir {
            return Ok(item.path.clone());
        }
        let Some(parent) = item.path.parent() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        Ok(parent.to_path_buf())
    }

    fn submit_create(&mut self) -> Vec<SidebarCommand> {
        let Some(mode) = self.create_mode else {
            return Vec::new();
        };

        let target_directory = match self.create_target_directory() {
            Ok(path) => path,
            Err(error) => return vec![SidebarCommand::SetError(error.to_string())],
        };

        match create_explorer_entry(&target_directory, mode, &self.create_name) {
            Ok(path) => {
                self.reveal_path(&path);
                self.create_mode = None;
                self.create_name.clear();
                self.new_prefix_pending = false;
                vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
            }
            Err(error) => vec![SidebarCommand::SetError(error.to_string())],
        }
    }

    fn reveal_path(&mut self, path: &Path) {
        if !path.starts_with(&self.root) {
            return;
        }

        let mut current = path.parent();
        while let Some(parent) = current {
            if parent == self.root || !parent.starts_with(&self.root) {
                break;
            }
            self.expanded.insert(parent.to_path_buf());
            current = parent.parent();
        }

        let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
        if let Some(index) = entries.iter().position(|entry| entry.item.path == path) {
            self.selected = index;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
        if entries.is_empty() {
            self.selected = 0;
            return;
        }
        let max_index = entries.len().saturating_sub(1) as isize;
        self.selected = (self.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_parent_directory(&mut self) -> Vec<SidebarCommand> {
        let Some(parent) = self.root.parent().map(Path::to_path_buf) else {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        };
        self.root = parent;
        self.retain_expanded_in_root();
        self.selected = 0;
        vec![SidebarCommand::ClearStatus]
    }

    fn open_selected_item(&mut self) -> Vec<SidebarCommand> {
        let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
        if entries.is_empty() {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        }

        let selected = self.selected.min(entries.len().saturating_sub(1));
        let item = &entries[selected].item;
        if item.is_dir {
            if self.expanded.contains(&item.path) {
                self.expanded.remove(&item.path);
            } else {
                self.expanded.insert(item.path.clone());
            }
            return vec![SidebarCommand::ClearStatus];
        }

        vec![
            SidebarCommand::OpenFile {
                path: item.path.clone(),
                line_number: None,
            },
            SidebarCommand::ClearStatus,
            SidebarCommand::FocusTarget,
        ]
    }

    fn retain_expanded_in_root(&mut self) {
        self.expanded.retain(|path| path.starts_with(&self.root));
    }
}

impl SidebarExtension for ExplorerSidebar {
    fn id(&self) -> &'static str {
        EXPLORER_SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        "explorer"
    }

    fn command_label(&self) -> String {
        "explorer".to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        let mut lines = build_explorer_lines(
            &self.root,
            MAX_EXPLORER_ITEMS,
            self.selected,
            &self.expanded,
        )
        .into_iter()
        .map(Line::from)
        .collect::<Vec<Line<'static>>>();
        if let Some(prompt) = build_explorer_create_prompt(
            self.new_prefix_pending,
            self.create_mode,
            &self.create_name,
        ) {
            lines.insert(1, Line::from(prompt));
        }
        lines
    }

    fn scroll(&self) -> usize {
        self.scroll
    }

    fn update_viewport(&mut self, inner: Rect) {
        let inner_height = inner.height as usize;
        let mut target_line = self.selected + 1;
        if build_explorer_create_prompt(
            self.new_prefix_pending,
            self.create_mode,
            &self.create_name,
        )
        .is_some()
        {
            target_line += 1;
        }
        let scrolloff = 2;
        if target_line < self.scroll + scrolloff {
            self.scroll = target_line.saturating_sub(scrolloff);
        } else if inner_height > 0
            && target_line >= self.scroll + inner_height.saturating_sub(scrolloff)
        {
            self.scroll = target_line.saturating_sub(inner_height.saturating_sub(scrolloff + 1));
        }
    }

    fn cursor_position(&self, inner: Rect) -> Option<Position> {
        let mode = self.create_mode?;
        let column = EXPLORER_CREATE_PROMPT_PREFIX.chars().count()
            + explorer_create_mode_label(mode).chars().count()
            + EXPLORER_CREATE_PROMPT_SEPARATOR.chars().count()
            + self.create_name.chars().count();
        cursor_position_in_area(inner, column, EXPLORER_CREATE_PROMPT_ROW, self.scroll)
    }

    fn help_lines(&self, shortcuts: &ShortcutsConfig) -> Vec<String> {
        vec![
            format!(
                "Explorer: {} up | {} down",
                &shortcuts.tree_up, &shortcuts.tree_down
            ),
            format!(
                "Explorer: {} parent/cancel | {} open/toggle",
                &shortcuts.tree_parent, &shortcuts.tree_open
            ),
            format!(
                "Explorer: {} then {} new directory, {} then {} new file",
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_dir,
                &shortcuts.tree_create_dir_prefix,
                &shortcuts.tree_create_file
            ),
            "Explorer: Backspace deletes char during creation".to_string(),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        crate::extensions::extension_log(EXPLORER_SIDEBAR_EXTENSION_ID, &format!("handle_key: {:?} {:?}", code, modifiers));
        if self.create_mode.is_some() {
            return match code {
                KeyCode::Esc => self.cancel_create(),
                KeyCode::Enter => self.submit_create(),
                KeyCode::Backspace => {
                    self.create_name.pop();
                    Vec::new()
                }
                KeyCode::Char(value) if is_plain_text_input(modifiers) => {
                    if is_valid_new_entry_char(value) {
                        self.create_name.push(value);
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            };
        }

        if self.new_prefix_pending {
            if matches_key_combo(code, modifiers, "esc") {
                return self.cancel_create();
            }
            if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_dir) {
                return self.start_create(ExplorerCreateMode::Directory);
            }
            if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_file) {
                return self.start_create(ExplorerCreateMode::File);
            }
            return self.cancel_create();
        }

        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_dir_prefix) {
            self.new_prefix_pending = true;
            return vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError];
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_down) {
            self.move_selection(1);
            
            let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
            if !entries.is_empty() {
                let selected = self.selected.min(entries.len().saturating_sub(1));
                let item = &entries[selected].item;
                if !item.is_dir {
                    return vec![SidebarCommand::OpenFile {
                        path: item.path.clone(),
                        line_number: None,
                    }, SidebarCommand::ClearStatus];
                }
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_up) {
            self.move_selection(-1);
            
            let entries = build_explorer_entries(&self.root, MAX_EXPLORER_ITEMS, &self.expanded);
            if !entries.is_empty() {
                let selected = self.selected.min(entries.len().saturating_sub(1));
                let item = &entries[selected].item;
                if !item.is_dir {
                    return vec![SidebarCommand::OpenFile {
                        path: item.path.clone(),
                        line_number: None,
                    }, SidebarCommand::ClearStatus];
                }
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_parent) {
            return self.open_parent_directory();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_open) {
            return self.open_selected_item();
        }
        Vec::new()
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        let Some(selection) = explorer_selection_at_position(
            inner,
            &self.root,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            self.scroll,
            column,
            row,
        ) else {
            return Vec::new();
        };
        self.selected = selection;
        self.open_selected_item()
    }

    fn persist_state(&self) -> Option<Value> {
        serde_json::to_value(PersistedExplorerState {
            root: self.root.to_string_lossy().to_string(),
            expanded: self
                .expanded
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        self.root = cwd.to_path_buf();
        self.selected = 0;
        self.scroll = 0;
        self.expanded.clear();
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();

        let Some(state_value) = state else {
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedExplorerState>(state_value.clone())
        else {
            return;
        };
        self.root = PathBuf::from(persisted.root);
        if !self.root.is_dir() {
            self.root = cwd.to_path_buf();
        }
        self.expanded = persisted.expanded.into_iter().map(PathBuf::from).collect();
        self.retain_expanded_in_root();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn build_explorer_items(root: &Path, max_items: usize) -> Vec<ExplorerItem> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut items = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            Some(ExplorerItem {
                is_dir: file_type.is_dir(),
                name,
                path,
            })
        })
        .collect::<Vec<ExplorerItem>>();
    items.sort_by(|left, right| {
        right
            .is_dir
            .cmp(&left.is_dir)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    items.into_iter().take(max_items).collect()
}

fn build_explorer_entries(
    root: &Path,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
) -> Vec<ExplorerEntry> {
    let mut entries = Vec::new();
    append_explorer_entries(root, 0, max_items.saturating_add(1), expanded, &mut entries);
    entries
}

fn append_explorer_entries(
    root: &Path,
    depth: usize,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    entries: &mut Vec<ExplorerEntry>,
) {
    if entries.len() >= max_items {
        return;
    }
    let items = build_explorer_items(root, max_items.saturating_sub(entries.len()));
    for item in items {
        if entries.len() >= max_items {
            return;
        }
        let next_root = item.path.clone();
        let is_dir = item.is_dir;
        entries.push(ExplorerEntry { item, depth });
        if is_dir && expanded.contains(&next_root) {
            append_explorer_entries(
                &next_root,
                depth.saturating_add(1),
                max_items,
                expanded,
                entries,
            );
        }
    }
}

fn build_explorer_lines(
    root: &Path,
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
) -> Vec<String> {
    let mut lines = vec![format!("root: {}", root.display())];
    let entries = build_explorer_entries(root, max_items, expanded);
    if entries.is_empty() {
        lines.push("empty directory".to_string());
        return lines;
    }
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        let item = &entry.item;
        let marker = if index == selected { ">" } else { " " };
        let indent = "  ".repeat(entry.depth);
        if item.is_dir {
            let expand_marker = if expanded.contains(&item.path) {
                "[-]"
            } else {
                "[+]"
            };
            lines.push(format!(
                "{marker} {indent}[D]{expand_marker} {}/",
                item.name
            ));
        } else {
            lines.push(format!("{marker} {indent}[F] {}", item.name));
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
}

fn explorer_selection_at_position(
    inner: Rect,
    root: &Path,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    scroll: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    if line_index == 0 {
        return None;
    }

    let entries = build_explorer_entries(root, max_items, expanded);
    if entries.is_empty() {
        return None;
    }

    let selected = line_index.saturating_sub(1);
    (selected < entries.len().min(max_items)).then_some(selected)
}

fn build_explorer_create_prompt(
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
) -> Option<String> {
    if let Some(mode) = create_mode {
        return Some(format!(
            "{EXPLORER_CREATE_PROMPT_PREFIX}{}{EXPLORER_CREATE_PROMPT_SEPARATOR}{}{EXPLORER_CREATE_PROMPT_SUFFIX}",
            explorer_create_mode_label(mode),
            create_name
        ));
    }
    if prefix_pending {
        return Some("new> d:directory | f:file | Esc:cancel".to_string());
    }
    None
}

fn explorer_create_mode_label(mode: ExplorerCreateMode) -> &'static str {
    match mode {
        ExplorerCreateMode::Directory => "directory",
        ExplorerCreateMode::File => "file",
    }
}

fn create_explorer_entry(root: &Path, mode: ExplorerCreateMode, name: &str) -> io::Result<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }

    let path = root.join(trimmed);
    match mode {
        ExplorerCreateMode::Directory => fs::create_dir(&path)?,
        ExplorerCreateMode::File => {
            let _ = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
        }
    }
    Ok(path)
}

use crate::extensions::{is_plain_text_input, matches_key_combo, matches_shortcut_bindings};

fn is_valid_new_entry_char(character: char) -> bool {
    !character.is_control() && character != '/'
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::layout::Rect;

    fn create_temp_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time error")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{now}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn make_sidebar(dir: &PathBuf) -> ExplorerSidebar {
        ExplorerSidebar::new(dir, None, None, &BTreeSet::new())
    }

    // ── Helper function tests ──────────────────────────────────────────────

    #[test]
    fn is_valid_new_entry_char_behavior() {
        assert!(is_valid_new_entry_char('a'));
        assert!(is_valid_new_entry_char('0'));
        assert!(is_valid_new_entry_char('-'));
        assert!(!is_valid_new_entry_char('/'));
        assert!(!is_valid_new_entry_char('\n'));
        assert!(!is_valid_new_entry_char('\t'));
    }

    #[test]
    fn build_explorer_create_prompt_behaviour() {
        assert_eq!(
            build_explorer_create_prompt(true, None, "name"),
            Some("new> d:directory | f:file | Esc:cancel".to_string())
        );
        assert!(build_explorer_create_prompt(false, Some(ExplorerCreateMode::File), "abc").is_some());
        assert!(build_explorer_create_prompt(false, Some(ExplorerCreateMode::Directory), "").is_some());
        assert_eq!(build_explorer_create_prompt(false, None, ""), None);
    }

    #[test]
    fn explorer_create_mode_label_returns_correct_strings() {
        assert_eq!(explorer_create_mode_label(ExplorerCreateMode::Directory), "directory");
        assert_eq!(explorer_create_mode_label(ExplorerCreateMode::File), "file");
    }

    #[test]
    fn explorer_selection_at_position_outside_returns_none() {
        let inner = ratatui::layout::Rect::new(0, 0, 10, 4);
        let empty = BTreeSet::new();
        assert_eq!(
            explorer_selection_at_position(inner, Path::new("."), MAX_EXPLORER_ITEMS, &empty, 0, 100, 100),
            None
        );
    }

    // ── build_explorer_lines ──────────────────────────────────────────────

    #[test]
    fn build_explorer_lines_empty_dir() {
        let dir = create_temp_dir("explorer-empty");
        let expanded = BTreeSet::new();
        let lines = build_explorer_lines(&dir, 10, 0, &expanded);
        assert!(lines.len() >= 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_explorer_lines_with_files() {
        let dir = create_temp_dir("explorer-lines");
        fs::write(dir.join("foo.txt"), "").expect("write file");
        let expanded = BTreeSet::new();
        let lines = build_explorer_lines(&dir, 10, 0, &expanded);
        // First line is root header, subsequent are entries
        assert!(lines.iter().any(|l| l.contains("foo.txt")));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── ExplorerSidebar::new ──────────────────────────────────────────────

    #[test]
    fn explorer_sidebar_new_has_defaults() {
        let dir = create_temp_dir("explorer-new");
        let sidebar = make_sidebar(&dir);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.create_mode.is_none());
        assert!(sidebar.create_name.is_empty());
        assert!(!sidebar.new_prefix_pending);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── move_selection ────────────────────────────────────────────────────

    #[test]
    fn explorer_sidebar_navigation_basics() {
        let dir = create_temp_dir("explorer-nav");
        let mut sidebar = make_sidebar(&dir);
        assert_eq!(sidebar.selected, 0);
        sidebar.move_selection(1);
        assert_eq!(sidebar.selected, 0); // empty dir
        let _ = fs::create_dir(dir.join("a"));
        let _ = fs::create_dir(dir.join("b"));
        sidebar.move_selection(1);
        assert_eq!(sidebar.selected, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_selection_negative_clamps_to_zero() {
        let dir = create_temp_dir("explorer-nav-neg");
        fs::write(dir.join("f1.txt"), "").expect("write");
        fs::write(dir.join("f2.txt"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 1;
        sidebar.move_selection(-10);
        assert_eq!(sidebar.selected, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── start_create / cancel_create ─────────────────────────────────────

    #[test]
    fn start_create_sets_mode_and_clears_name() {
        let dir = create_temp_dir("explorer-start-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_name = "old".to_string();
        let effects = sidebar.start_create(ExplorerCreateMode::File);
        assert_eq!(sidebar.create_mode, Some(ExplorerCreateMode::File));
        assert!(sidebar.create_name.is_empty());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_create_clears_mode_and_name() {
        let dir = create_temp_dir("explorer-cancel-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::Directory);
        sidebar.create_name = "test".to_string();
        let effects = sidebar.cancel_create();
        assert!(sidebar.create_mode.is_none());
        assert!(sidebar.create_name.is_empty());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── submit_create ─────────────────────────────────────────────────────

    #[test]
    fn submit_create_creates_file() {
        let dir = create_temp_dir("explorer-submit-file");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        sidebar.create_name = "new_file.txt".to_string();
        let effects = sidebar.submit_create();
        assert!(dir.join("new_file.txt").exists());
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::ClearError)));
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn submit_create_creates_directory() {
        let dir = create_temp_dir("explorer-submit-dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::Directory);
        sidebar.create_name = "new_dir".to_string();
        let _ = sidebar.submit_create();
        assert!(dir.join("new_dir").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn submit_create_without_mode_returns_empty() {
        let dir = create_temp_dir("explorer-submit-nomode");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = None;
        let effects = sidebar.submit_create();
        assert!(effects.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── create_explorer_entry ─────────────────────────────────────────────

    #[test]
    fn explorer_create_entry_works() {
        let dir = create_temp_dir("explorer-create");
        let res = create_explorer_entry(&dir, ExplorerCreateMode::Directory, "new_dir");
        assert!(res.is_ok());
        assert!(dir.join("new_dir").is_dir());
        let res2 = create_explorer_entry(&dir, ExplorerCreateMode::File, "new_file");
        assert!(res2.is_ok());
        assert!(dir.join("new_file").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_explorer_entry_rejects_slash_in_name() {
        let dir = create_temp_dir("explorer-create-reject");
        let res = create_explorer_entry(&dir, ExplorerCreateMode::File, "a/b");
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_explorer_entry_rejects_empty_name() {
        let dir = create_temp_dir("explorer-create-empty");
        let res = create_explorer_entry(&dir, ExplorerCreateMode::File, "");
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── open_selected_item ────────────────────────────────────────────────

    #[test]
    fn open_selected_item_returns_open_file_for_file() {
        let dir = create_temp_dir("explorer-open-file");
        fs::write(dir.join("test.rs"), "").expect("write");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 0;
        let effects = sidebar.open_selected_item();
        assert!(effects.iter().any(|e| matches!(e, SidebarCommand::OpenFile { .. })));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_selected_item_toggles_directory() {
        let dir = create_temp_dir("explorer-open-dir");
        let sub = dir.join("subdir");
        fs::create_dir(&sub).expect("create dir");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 0;
        assert!(!sidebar.expanded.contains(&sub));
        let _ = sidebar.open_selected_item();
        assert!(sidebar.expanded.contains(&sub));
        let _ = sidebar.open_selected_item();
        assert!(!sidebar.expanded.contains(&sub));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── reveal_path ───────────────────────────────────────────────────────

    #[test]
    fn reveal_path_selects_correct_entry() {
        let dir = create_temp_dir("explorer-reveal");
        let sub = dir.join("sub");
        fs::create_dir(&sub).expect("create sub dir");
        let file = sub.join("file.txt");
        fs::write(&file, "").expect("write file");
        let mut sidebar = make_sidebar(&dir);
        sidebar.reveal_path(&file);
        // expanded should contain sub so it's visible
        assert!(sidebar.expanded.contains(&sub));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reveal_path_outside_root_is_ignored() {
        let dir = create_temp_dir("explorer-reveal-outside");
        let outside = PathBuf::from("/tmp/completely-outside-path");
        let mut sidebar = make_sidebar(&dir);
        let selected_before = sidebar.selected;
        sidebar.reveal_path(&outside);
        assert_eq!(sidebar.selected, selected_before);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── open_parent_directory ────────────────────────────────────────────

    #[test]
    fn open_parent_directory_moves_root_up() {
        let dir = create_temp_dir("explorer-open-parent");
        let subdir = dir.join("level1");
        fs::create_dir(&subdir).expect("create level1");
        let mut sidebar = make_sidebar(&subdir);
        sidebar.open_parent_directory();
        assert_eq!(sidebar.root, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── retain_expanded_in_root ───────────────────────────────────────────

    #[test]
    fn retain_expanded_in_root_removes_paths_outside_root() {
        let dir = create_temp_dir("explorer-retain");
        let inside = dir.join("inside");
        let outside = PathBuf::from("/tmp/outside-path-9999");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(inside.clone());
        sidebar.expanded.insert(outside.clone());
        sidebar.retain_expanded_in_root();
        assert!(sidebar.expanded.contains(&inside));
        assert!(!sidebar.expanded.contains(&outside));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── State persistence tests ───────────────────────────────────────────

    #[test]
    fn explorer_sidebar_state_persistence() {
        let dir = create_temp_dir("explorer-persist");
        let mut sidebar = make_sidebar(&dir);
        sidebar.expanded.insert(dir.join("a"));
        let state = sidebar.persist_state().expect("should persist");
        let mut sidebar2 = make_sidebar(&dir);
        sidebar2.restore_state(&dir, Some(&state));
        assert!(sidebar2.expanded.contains(&dir.join("a")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_state_with_none_resets_to_defaults() {
        let dir = create_temp_dir("explorer-restore-none");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 5;
        sidebar.scroll = 3;
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        sidebar.restore_state(&dir, None);
        assert_eq!(sidebar.selected, 0);
        assert_eq!(sidebar.scroll, 0);
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_state_with_nonexistent_root_falls_back_to_cwd() {
        let dir = create_temp_dir("explorer-restore-fallback");
        let mut sidebar = make_sidebar(&dir);
        let bad_state = serde_json::json!({
            "root": "/nonexistent/path/that/does/not/exist",
            "expanded": []
        });
        sidebar.restore_state(&dir, Some(&bad_state));
        assert_eq!(sidebar.root, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── cursor_position ───────────────────────────────────────────────────

    #[test]
    fn cursor_position_returns_none_without_create_mode() {
        let dir = create_temp_dir("explorer-cursor-none");
        let sidebar = make_sidebar(&dir);
        let inner = Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cursor_position_returns_some_when_in_create_mode() {
        let dir = create_temp_dir("explorer-cursor-some");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let inner = Rect::new(0, 0, 80, 40);
        assert!(sidebar.cursor_position(inner).is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── update_viewport ───────────────────────────────────────────────────

    #[test]
    fn update_viewport_keeps_scroll_at_zero_for_small_content() {
        let dir = create_temp_dir("explorer-viewport");
        let mut sidebar = make_sidebar(&dir);
        sidebar.selected = 0;
        let inner = Rect::new(0, 0, 80, 40);
        sidebar.update_viewport(inner);
        assert_eq!(sidebar.scroll, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── handle_key ─────────────────────────────────────────────────────────

    #[test]
    fn handle_key_in_create_mode_types_and_cancels() {
        let dir = create_temp_dir("explorer-hk-create");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let shortcuts = crate::config::ShortcutsConfig::default();

        sidebar.handle_key(KeyCode::Char('a'), KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.create_name, "a");

        sidebar.handle_key(KeyCode::Backspace, KeyModifiers::NONE, &shortcuts);
        assert_eq!(sidebar.create_name, "");

        sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &shortcuts);
        assert!(sidebar.create_mode.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_key_rejects_slash_in_create_name() {
        let dir = create_temp_dir("explorer-hk-slash");
        let mut sidebar = make_sidebar(&dir);
        sidebar.create_mode = Some(ExplorerCreateMode::File);
        let shortcuts = crate::config::ShortcutsConfig::default();
        sidebar.handle_key(KeyCode::Char('/'), KeyModifiers::NONE, &shortcuts);
        assert!(sidebar.create_name.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── handle_click ──────────────────────────────────────────────────────

    #[test]
    fn handle_click_outside_bounds_returns_empty() {
        let dir = create_temp_dir("explorer-click-empty");
        let mut sidebar = make_sidebar(&dir);
        let inner = Rect::new(0, 0, 20, 10);
        let effects = sidebar.handle_click(inner, 100, 100);
        assert!(effects.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── id / label checks ─────────────────────────────────────────────────

    #[test]
    fn id_label_command_label_are_correct() {
        let dir = create_temp_dir("explorer-id");
        let sidebar = make_sidebar(&dir);
        assert_eq!(sidebar.id(), EXPLORER_SIDEBAR_EXTENSION_ID);
        assert_eq!(sidebar.label(), "explorer");
        assert_eq!(sidebar.command_label(), "explorer");
        let _ = fs::remove_dir_all(&dir);
    }
}

