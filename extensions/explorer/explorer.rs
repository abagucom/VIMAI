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
use crate::config::{ShortcutBindings, ShortcutsConfig};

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
enum ExplorerEntryKind {
    Section { id: String, label: String },
    OpenFile { path: PathBuf, name: String },
    Directory { item: ExplorerItem, depth: usize },
    File { item: ExplorerItem, depth: usize },
    ToggleAdd { is_active: bool },
}

#[derive(Clone)]
struct ExplorerEntry {
    kind: ExplorerEntryKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExplorerCreateMode {
    Directory,
    File,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ExplorerConfig {
    pub show_second_explorer_toggle: bool,
    #[serde(default)]
    pub shortcuts: ExplorerShortcutsConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ExplorerShortcutsConfig {
    pub tree_up: ShortcutBindings,
    pub tree_down: ShortcutBindings,
    pub tree_open: ShortcutBindings,
    pub tree_toggle: ShortcutBindings,
    pub tree_parent: ShortcutBindings,
    pub tree_create_dir_prefix: ShortcutBindings,
    pub tree_create_dir: ShortcutBindings,
    pub tree_create_file: ShortcutBindings,
}

impl ExplorerConfig {
    pub fn expand_placeholders(&mut self, base: &str) {
        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }

        fn expand(bindings: &mut ShortcutBindings, base: &str) {
            for s in bindings.0.iter_mut() {
                *s = s.replace("${base_shortcut}", base);
            }
        }

        expand(&mut self.shortcuts.tree_up, base);
        expand(&mut self.shortcuts.tree_down, base);
        expand(&mut self.shortcuts.tree_open, base);
        expand(&mut self.shortcuts.tree_toggle, base);
        expand(&mut self.shortcuts.tree_parent, base);
        expand(&mut self.shortcuts.tree_create_dir_prefix, base);
        expand(&mut self.shortcuts.tree_create_dir, base);
        expand(&mut self.shortcuts.tree_create_file, base);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct PersistedExplorerState {
    #[serde(default)]
    roots: Vec<String>,
    root: String,
    #[serde(default)]
    expanded: BTreeSet<String>,
    #[serde(default)]
    section_expanded: BTreeSet<String>,
}

pub struct ExplorerSidebar {
    pub(crate) config: ExplorerConfig,
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) open_files: Vec<PathBuf>,
    pub(crate) selected: usize,
    pub(crate) scroll: usize,
    pub(crate) expanded: BTreeSet<PathBuf>,
    pub(crate) section_expanded: BTreeSet<String>,
    pub(crate) new_prefix_pending: bool,
    pub(crate) create_mode: Option<ExplorerCreateMode>,
    pub(crate) create_name: String,
    pub(crate) second_explorer_visible: bool,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let mut explorer_config: ExplorerConfig = config.get_extension_config(EXPLORER_SIDEBAR_EXTENSION_ID);
    explorer_config.expand_placeholders(&config.shortcuts.base_shortcut);

    let s = ExplorerSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(EXPLORER_SIDEBAR_EXTENSION_ID),
        persisted.explorer_root.as_deref(),
        &persisted.explorer_expanded,
        explorer_config,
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
        config: ExplorerConfig,
    ) -> Self {
        let mut section_expanded = BTreeSet::new();
        section_expanded.insert("open_editors".to_string());
        section_expanded.insert("folders".to_string());

        let mut sidebar = Self {
            config,
            roots: vec![cwd.to_path_buf()],
            open_files: Vec::new(),
            selected: 0,
            scroll: 0,
            expanded: BTreeSet::new(),
            section_expanded,
            new_prefix_pending: false,
            create_mode: None,
            create_name: String::new(),
            second_explorer_visible: false,
        };

        if let Some(value) = persisted {
            sidebar.restore_state(cwd, Some(value));
        } else {
            let root = legacy_root
                .map(PathBuf::from)
                .filter(|path| path.is_dir())
                .unwrap_or_else(|| cwd.to_path_buf());
            sidebar.roots = vec![root.clone()];
            sidebar.expanded = legacy_expanded.iter().map(PathBuf::from).collect();
            sidebar.expanded.insert(root);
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
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
        );
        if entries.is_empty() {
            return self.roots.first().cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound));
        }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::Directory { item, .. } => Ok(item.path.clone()),
            ExplorerEntryKind::File { item, .. } => {
                item.path.parent().map(Path::to_path_buf).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            }
            ExplorerEntryKind::OpenFile { path, .. } => {
                path.parent().map(Path::to_path_buf).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            }
            _ => {
                // If on section header, use the first root
                self.roots.first().cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            }
        }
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
        let Some(root) = self.roots.iter().find(|r| path.starts_with(r)) else {
            return;
        };

        let mut current = path.parent();
        while let Some(parent) = current {
            if parent == root || !parent.starts_with(root) {
                break;
            }
            self.expanded.insert(parent.to_path_buf());
            current = parent.parent();
        }

        self.section_expanded.insert("folders".to_string());
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
        );
        if let Some(index) = entries.iter().position(|entry| match &entry.kind {
            ExplorerEntryKind::Directory { item, .. } | ExplorerEntryKind::File { item, .. } => item.path == path,
            ExplorerEntryKind::OpenFile { path: open_path, .. } => open_path == path,
            _ => false,
        }) {
            self.selected = index;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
        );
        if entries.is_empty() {
            self.selected = 0;
            return;
        }
        let max_index = entries.len().saturating_sub(1) as isize;
        self.selected = (self.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_parent_directory(&mut self) -> Vec<SidebarCommand> {
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
        );
        if entries.is_empty() {
            return Vec::new();
        }

        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::Directory { item, .. } | ExplorerEntryKind::File { item, .. } => {
                if let Some(root_idx) = self.roots.iter().position(|r| item.path.starts_with(r)) {
                    if &item.path == &self.roots[root_idx] {
                        if let Some(parent) = self.roots[root_idx].parent().map(Path::to_path_buf) {
                            self.roots[root_idx] = parent;
                            self.retain_expanded_in_root();
                            return vec![SidebarCommand::SetWorkspaceRoots(self.roots.clone())];
                        }
                    } else if let Some(parent) = item.path.parent() {
                        if let Some(p_idx) = entries.iter().position(|e| match &e.kind {
                            ExplorerEntryKind::Directory { item, .. } => item.path == parent,
                            _ => false,
                        }) {
                            self.selected = p_idx;
                        }
                    }
                }
            }
            _ => {}
        }
        vec![SidebarCommand::ClearStatus]
    }

    fn open_selected_item(&mut self) -> Vec<SidebarCommand> {
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
        );
        if entries.is_empty() {
            return vec![SidebarCommand::SetStatus(
                io::Error::from(io::ErrorKind::NotFound).to_string(),
            )];
        }

        let selected = self.selected.min(entries.len().saturating_sub(1));
        match &entries[selected].kind {
            ExplorerEntryKind::Section { id, .. } => {
                if self.section_expanded.contains(id) {
                    self.section_expanded.remove(id);
                } else {
                    self.section_expanded.insert(id.clone());
                }
                vec![SidebarCommand::ClearStatus]
            }
            ExplorerEntryKind::OpenFile { path, .. } => {
                vec![
                    SidebarCommand::OpenFile {
                        path: path.clone(),
                        line_number: None,
                    },
                    SidebarCommand::ClearStatus,
                    SidebarCommand::FocusTarget,
                ]
            }
            ExplorerEntryKind::Directory { item, .. } => {
                if !self.roots.contains(&item.path) {
                    self.roots.push(item.path.clone());
                    return vec![
                        SidebarCommand::SetWorkspaceRoots(self.roots.clone()),
                        SidebarCommand::ClearStatus,
                    ];
                }
                vec![SidebarCommand::ClearStatus]
            }
            ExplorerEntryKind::File { item, .. } => {
                vec![
                    SidebarCommand::OpenFile {
                        path: item.path.clone(),
                        line_number: None,
                    },
                    SidebarCommand::ClearStatus,
                    SidebarCommand::FocusTarget,
                ]
            }
            ExplorerEntryKind::ToggleAdd { .. } => {
                self.second_explorer_visible = !self.second_explorer_visible;
                vec![SidebarCommand::ClearStatus]
            }
        }
    }

    fn toggle_directory(&mut self) -> Vec<SidebarCommand> {
        let entries = build_explorer_entries(
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
        );
        if entries.is_empty() { return Vec::new(); }
        let selected = self.selected.min(entries.len().saturating_sub(1));
        if let ExplorerEntryKind::Directory { item, .. } = &entries[selected].kind {
            if self.expanded.contains(&item.path) {
                self.expanded.remove(&item.path);
            } else {
                self.expanded.insert(item.path.clone());
            }
        }
        vec![SidebarCommand::ClearStatus]
    }

    fn retain_expanded_in_root(&mut self) {
        self.expanded.retain(|path| self.roots.iter().any(|root| path.starts_with(root)));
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
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            self.selected,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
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

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &self.config.shortcuts;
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
        _config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &self.config.shortcuts;
        let global_shortcuts = &_config.shortcuts;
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

        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_toggle) {
            return self.toggle_directory();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_create_dir_prefix) {
            self.new_prefix_pending = true;
            return vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError];
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_down) {
            self.move_selection(1);
            
            let entries = build_explorer_entries(
                &self.roots,
                &self.open_files,
                MAX_EXPLORER_ITEMS,
                &self.expanded,
                &self.section_expanded,
                self.config.show_second_explorer_toggle,
                self.second_explorer_visible,
            );
            if !entries.is_empty() {
                let selected = self.selected.min(entries.len().saturating_sub(1));
                match &entries[selected].kind {
                    ExplorerEntryKind::File { item, .. } | ExplorerEntryKind::OpenFile { path: item_path, .. } => {
                        let path = match &entries[selected].kind {
                            ExplorerEntryKind::File { item, .. } => item.path.clone(),
                            ExplorerEntryKind::OpenFile { path, .. } => path.clone(),
                            _ => unreachable!(),
                        };
                        return vec![SidebarCommand::OpenFile {
                            path,
                            line_number: None,
                        }, SidebarCommand::ClearStatus];
                    }
                    _ => {}
                }
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.tree_up) {
            self.move_selection(-1);
            
            let entries = build_explorer_entries(
                &self.roots,
                &self.open_files,
                MAX_EXPLORER_ITEMS,
                &self.expanded,
                &self.section_expanded,
                self.config.show_second_explorer_toggle,
                self.second_explorer_visible,
            );
            if !entries.is_empty() {
                let selected = self.selected.min(entries.len().saturating_sub(1));
                match &entries[selected].kind {
                    ExplorerEntryKind::File { item, .. } | ExplorerEntryKind::OpenFile { path: item_path, .. } => {
                        let path = match &entries[selected].kind {
                            ExplorerEntryKind::File { item, .. } => item.path.clone(),
                            ExplorerEntryKind::OpenFile { path, .. } => path.clone(),
                            _ => unreachable!(),
                        };
                        return vec![SidebarCommand::OpenFile {
                            path,
                            line_number: None,
                        }, SidebarCommand::ClearStatus];
                    }
                    _ => {}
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
            &self.roots,
            &self.open_files,
            MAX_EXPLORER_ITEMS,
            &self.expanded,
            &self.section_expanded,
            self.config.show_second_explorer_toggle,
            self.second_explorer_visible,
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
            roots: self.roots.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            root: self.roots.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            expanded: self
                .expanded
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
            section_expanded: self.section_expanded.clone(),
        })
        .ok()
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>) {
        self.roots = vec![cwd.to_path_buf()];
        self.selected = 0;
        self.scroll = 0;
        self.expanded.clear();
        self.section_expanded.clear();
        self.section_expanded.insert("open_editors".to_string());
        self.section_expanded.insert("folders".to_string());
        self.new_prefix_pending = false;
        self.create_mode = None;
        self.create_name.clear();

        let Some(state_value) = state else {
            if let Some(first) = self.roots.first().cloned() {
                self.expanded.insert(first);
            }
            return;
        };
        let Ok(persisted) = serde_json::from_value::<PersistedExplorerState>(state_value.clone())
        else {
            return;
        };
        
        if !persisted.roots.is_empty() {
            self.roots = persisted.roots.into_iter().map(PathBuf::from).collect();
        } else if !persisted.root.is_empty() {
            self.roots = vec![PathBuf::from(persisted.root)];
        }

        self.roots.retain(|p| p.is_dir());
        if self.roots.is_empty() {
            self.roots = vec![cwd.to_path_buf()];
        }
        
        self.expanded = persisted.expanded.into_iter().map(PathBuf::from).collect();
        if !persisted.section_expanded.is_empty() {
            self.section_expanded = persisted.section_expanded;
        }
        
        // Ensure roots are expanded if expanded is empty
        if self.expanded.is_empty() {
            for root in &self.roots {
                self.expanded.insert(root.clone());
            }
        }

        self.retain_expanded_in_root();
    }

    fn on_open_files_changed(&mut self, files: Vec<PathBuf>) {
        self.open_files = files;
    }

    fn on_roots_changed(&mut self, roots: Vec<PathBuf>) {
        if !roots.is_empty() {
            self.roots = roots;
            self.retain_expanded_in_root();
        }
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
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    section_expanded: &BTreeSet<String>,
    show_toggle_button: bool,
    second_explorer_visible: bool,
) -> Vec<ExplorerEntry> {
    let mut entries = Vec::new();

    // Section 1: Open Editors
    entries.push(ExplorerEntry {
        kind: ExplorerEntryKind::Section {
            id: "open_editors".to_string(),
            label: "OPEN EDITORS".to_string(),
        },
    });

    if section_expanded.contains("open_editors") {
        for path in open_files {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::OpenFile { path: path.clone(), name },
            });
        }
    }

    // Section 2: Folders
    entries.push(ExplorerEntry {
        kind: ExplorerEntryKind::Section {
            id: "folders".to_string(),
            label: "FOLDERS".to_string(),
        },
    });

    if section_expanded.contains("folders") {
        for root in roots {
            let name = root.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| root.display().to_string());
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::Directory {
                    item: ExplorerItem {
                        is_dir: true,
                        name,
                        path: root.clone(),
                    },
                    depth: 0,
                },
            });
            if expanded.contains(root) {
                append_explorer_entries(root, 1, max_items.saturating_add(1), expanded, &mut entries);
            }
        }
    }

    if show_toggle_button && roots.len() > 1 {
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::ToggleAdd {
                is_active: second_explorer_visible,
            },
        });

        if second_explorer_visible {
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::Section {
                    id: "folders_split".to_string(),
                    label: "FOLDERS (SPLIT)".to_string(),
                },
            });
            for root in roots {
                let name = root
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| root.display().to_string());
                entries.push(ExplorerEntry {
                    kind: ExplorerEntryKind::Directory {
                        item: ExplorerItem {
                            is_dir: true,
                            name,
                            path: root.clone(),
                        },
                        depth: 0,
                    },
                });
                if expanded.contains(root) {
                    append_explorer_entries(
                        root,
                        1,
                        max_items.saturating_add(1),
                        expanded,
                        &mut entries,
                    );
                }
            }
        }
    }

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
        let kind = if is_dir {
            ExplorerEntryKind::Directory { item, depth }
        } else {
            ExplorerEntryKind::File { item, depth }
        };
        entries.push(ExplorerEntry { kind });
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
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    section_expanded: &BTreeSet<String>,
    show_toggle_button: bool,
    second_explorer_visible: bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    let entries = build_explorer_entries(
        roots,
        open_files,
        max_items,
        expanded,
        section_expanded,
        show_toggle_button,
        second_explorer_visible,
    );

    for (index, entry) in entries.iter().take(max_items).enumerate() {
        let marker = if index == selected { "> " } else { "  " };
        match &entry.kind {
            ExplorerEntryKind::Section { id, label } => {
                let expand_marker = if section_expanded.contains(id) {
                    "▼ "
                } else {
                    "▶ "
                };
                lines.push(format!("{marker}{expand_marker}{label}"));
            }
            ExplorerEntryKind::ToggleAdd { is_active } => {
                let symbol = if *is_active { "-" } else { "+" };
                lines.push(format!("{marker}  {} (Press Enter to Toggle)", symbol));
            }
            ExplorerEntryKind::OpenFile { path, name } => {
                lines.push(format!("{marker}  {}", name));
            }
            ExplorerEntryKind::Directory { item, depth } => {
                let indent = "  ".repeat(*depth + 1);
                let expand_marker = if expanded.contains(&item.path) {
                    "▼ "
                } else {
                    "▶ "
                };
                lines.push(format!("{marker}{indent}{expand_marker}{}/", item.name));
            }
            ExplorerEntryKind::File { item, depth } => {
                let indent = "  ".repeat(*depth + 1);
                lines.push(format!("{marker}{indent}  {}", item.name));
            }
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
}

fn explorer_selection_at_position(
    inner: Rect,
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    section_expanded: &BTreeSet<String>,
    show_toggle_button: bool,
    second_explorer_visible: bool,
    scroll: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;

    let entries = build_explorer_entries(
        roots,
        open_files,
        max_items,
        expanded,
        section_expanded,
        show_toggle_button,
        second_explorer_visible,
    );
    if entries.is_empty() {
        return None;
    }

    (line_index < entries.len().min(max_items)).then_some(line_index)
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
        let sect = BTreeSet::from(["folders".to_string()]);
        assert_eq!(
            explorer_selection_at_position(inner, &[PathBuf::from(".")], &[], MAX_EXPLORER_ITEMS, &empty, &sect, 0, 100, 100),
            None
        );
    }

    // ── build_explorer_lines ──────────────────────────────────────────────

    #[test]
    fn build_explorer_lines_empty_dir() {
        let dir = create_temp_dir("explorer-empty");
        let expanded = BTreeSet::new();
        let section_expanded = BTreeSet::from(["folders".to_string()]);
        let lines = build_explorer_lines(&[dir.clone()], &[], 10, 0, &expanded, &section_expanded);
        assert!(lines.len() >= 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_explorer_lines_with_files() {
        let dir = create_temp_dir("explorer-lines");
        fs::write(dir.join("foo.txt"), "").expect("write file");
        let expanded = BTreeSet::from([dir.clone()]);
        let section_expanded = BTreeSet::from(["folders".to_string()]);
        let lines = build_explorer_lines(&[dir.clone()], &[], 10, 0, &expanded, &section_expanded);
        // First line is section header, second is root, third is entry (if expanded)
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
        // Selected should be 0 (OPEN EDITORS header)
        assert_eq!(sidebar.selected, 0);
        sidebar.move_selection(1);
        // Should be 1 (FOLDERS header) because open files is empty
        assert_eq!(sidebar.selected, 1);
        let _ = fs::create_dir(dir.join("a"));
        let _ = fs::create_dir(dir.join("b"));
        sidebar.move_selection(1);
        // Should be 2 (the root folder itself)
        assert_eq!(sidebar.selected, 2);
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
        // Expand root
        sidebar.expanded.insert(dir.clone());
        // Select the file: 0: OPEN EDITORS, 1: FOLDERS, 2: root, 3: test.rs
        sidebar.selected = 3;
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
        // Expand root
        sidebar.expanded.insert(dir.clone());
        // Select subdir: 0: OPEN EDITORS, 1: FOLDERS, 2: root, 3: subdir
        sidebar.selected = 3;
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
        assert_eq!(sidebar.roots[0], dir);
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
        assert_eq!(sidebar.roots[0], dir);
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

