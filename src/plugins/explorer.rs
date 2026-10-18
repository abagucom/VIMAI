use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::swap_file::process_swap_files;

#[derive(Debug, Clone)]
pub struct TreeItem {
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub name: String,
    pub git_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DeletedItem {
    pub original_path: PathBuf,
    pub is_dir: bool,
    pub content: Option<Vec<u8>>,
}

pub struct ExplorerPlugin {
    pub cwd: PathBuf,
    pub roots: Vec<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub selected: usize,
    pub items: Vec<TreeItem>,
    pub create_mode: Option<String>, // "file" or "dir"
    pub create_name: String,
    pub external_picker_mode: Option<String>, // "file" or "dir"
    pub deleted_history: Vec<DeletedItem>,
    pub git_status_cache: HashMap<PathBuf, String>,
    pub last_selected_root: Option<PathBuf>,
}

impl ExplorerPlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            expanded: HashSet::new(),
            selected: 0,
            items: Vec::new(),
            create_mode: None,
            create_name: String::new(),
            external_picker_mode: None,
            deleted_history: Vec::new(),
            git_status_cache: HashMap::new(),
            last_selected_root: None,
        };
        plugin.refresh_git_status();
        plugin.rebuild_tree();
        plugin
    }

    pub fn set_external_picker_mode(&mut self, mode: Option<String>) {
        self.external_picker_mode = mode;
        self.rebuild_tree();
    }

    pub fn exit_external_picker_mode(&mut self) {
        self.external_picker_mode = None;
        self.rebuild_tree();
    }

    pub fn refresh_git_status(&mut self) {
        self.git_status_cache.clear();
        let output = Command::new("git")
            .args(["status", "--porcelain=1", "-uall"])
            .current_dir(&self.cwd)
            .output();

        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if line.len() < 3 {
                    continue;
                }
                let status_code = &line[0..2];
                let file_part = line[3..].trim();
                let full_path = self.cwd.join(file_part);

                let marker = if status_code.contains('A') {
                    "A"
                } else if status_code.contains('?') {
                    "U"
                } else {
                    "*"
                };
                self.git_status_cache.insert(full_path, marker.to_string());
            }
        }
    }

    pub fn rebuild_tree(&mut self) {
        self.items.clear();

        if self.external_picker_mode.is_some() {
            // In external picker mode, browse filesystem starting from root or home
            let root_to_browse = PathBuf::from("/");
            self.items.push(TreeItem {
                path: root_to_browse.clone(),
                is_dir: true,
                depth: 0,
                name: "/ (root)".to_string(),
                git_status: None,
            });
            if let Ok(entries) = fs::read_dir(&root_to_browse) {
                let mut list: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                list.sort();
                for p in list {
                    let is_dir = p.is_dir();
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    self.items.push(TreeItem {
                        path: p,
                        is_dir,
                        depth: 1,
                        name,
                        git_status: None,
                    });
                }
            }
            return;
        }

        let roots = self.roots.clone();
        for (root_idx, root) in roots.iter().enumerate() {
            let root_name = root.file_name().unwrap_or_default().to_string_lossy().to_string();
            self.items.push(TreeItem {
                path: root.clone(),
                is_dir: true,
                depth: 0,
                name: if roots.len() > 1 {
                    format!("[{}] {}", root_idx + 1, root_name)
                } else {
                    root_name
                },
                git_status: None,
            });

            self.populate_dir(root, 1);
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    fn populate_dir(&mut self, dir: &Path, depth: usize) {
        if !self.expanded.contains(dir) && depth > 1 {
            return;
        }

        let mut entries = Vec::new();
        if let Ok(read_dir) = fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name == ".git" || name == "node_modules" || name == "target" || name == "dist" {
                    continue;
                }
                entries.push((path, entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false), name));
            }
        }

        entries.sort_by(|a, b| {
            if a.1 == b.1 {
                a.2.cmp(&b.2)
            } else if a.1 {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        });

        for (path, is_dir, name) in entries {
            let git_status = self.git_status_cache.get(&path).cloned();
            self.items.push(TreeItem {
                path: path.clone(),
                is_dir,
                depth,
                name,
                git_status,
            });

            if is_dir && self.expanded.contains(&path) {
                self.populate_dir(&path, depth + 1);
            }
        }
    }

    pub fn selectable_count(&self) -> usize {
        // 7 action buttons + items
        7 + self.items.len()
    }

    pub fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        match action_id {
            "create-file" => {
                self.create_mode = Some("file".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "create-dir" => {
                self.create_mode = Some("dir".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "open-workspace" => {
                vec![SidebarCommand::OpenWorkspacePicker]
            }
            "add-external-folder" => {
                vec![SidebarCommand::OpenExternalFolderPicker]
            }
            "remove-folder-from-workspace" | "remove-external-folder" => {
                let target_root = self.get_selected_root();
                vec![SidebarCommand::RemoveFolderFromWorkspace(target_root)]
            }
            "delete" => {
                self.delete_selected();
                Vec::new()
            }
            "restore" => {
                self.restore_last_deleted();
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    pub fn get_selected_root(&self) -> Option<PathBuf> {
        if self.selected >= 7 {
            let item_idx = self.selected - 7;
            if let Some(item) = self.items.get(item_idx) {
                for root in self.roots.iter().rev() {
                    if item.path == *root || item.path.starts_with(root) {
                        return Some(root.clone());
                    }
                }
            }
        }
        if let Some(ref root) = self.last_selected_root {
            if self.roots.contains(root) {
                return Some(root.clone());
            }
        }
        if self.roots.len() > 1 {
            self.roots.last().cloned()
        } else {
            None
        }
    }

    pub fn delete_selected(&mut self) {
        if self.selected >= 7 {
            let item_idx = self.selected - 7;
            if let Some(item) = self.items.get(item_idx).cloned() {
                if item.path == self.cwd || self.roots.contains(&item.path) {
                    return;
                }
                if item.is_dir {
                    let _ = fs::remove_dir_all(&item.path);
                    self.deleted_history.push(DeletedItem {
                        original_path: item.path,
                        is_dir: true,
                        content: None,
                    });
                } else {
                    let content = fs::read(&item.path).ok();
                    let _ = fs::remove_file(&item.path);
                    self.deleted_history.push(DeletedItem {
                        original_path: item.path,
                        is_dir: false,
                        content,
                    });
                }
                self.rebuild_tree();
            }
        }
    }

    pub fn restore_last_deleted(&mut self) {
        if let Some(item) = self.deleted_history.pop() {
            if item.is_dir {
                let _ = fs::create_dir_all(&item.original_path);
            } else if let Some(content) = item.content {
                if let Some(parent) = item.original_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&item.original_path, content);
            }
            self.rebuild_tree();
        }
    }

    pub fn commit_create(&mut self) {
        if let Some(mode) = self.create_mode.take() {
            if !self.create_name.is_empty() {
                let target_dir = if self.selected >= 7 {
                    let item_idx = self.selected - 7;
                    if let Some(item) = self.items.get(item_idx) {
                        if item.is_dir {
                            item.path.clone()
                        } else {
                            item.path.parent().unwrap_or(&self.cwd).to_path_buf()
                        }
                    } else {
                        self.cwd.clone()
                    }
                } else {
                    self.cwd.clone()
                };

                let target_path = target_dir.join(&self.create_name);
                if mode == "file" {
                    let _ = fs::write(&target_path, "");
                } else {
                    let _ = fs::create_dir_all(&target_path);
                }
                self.rebuild_tree();
            }
            self.create_name.clear();
        }
    }

    pub fn update_last_selected_root(&mut self) {
        if self.selected >= 7 {
            let item_idx = self.selected - 7;
            if let Some(item) = self.items.get(item_idx) {
                for root in &self.roots {
                    if item.path == *root || item.path.starts_with(root) {
                        self.last_selected_root = Some(root.clone());
                        break;
                    }
                }
            }
        }
    }

    pub fn get_selected_item(&self) -> Option<(PathBuf, bool)> {
        if self.selected >= 7 {
            let item_idx = self.selected - 7;
            self.items.get(item_idx).map(|item| (item.path.clone(), item.is_dir))
        } else {
            None
        }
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

        // Action buttons
        let actions = [
            "+ New File",
            "+ New Folder",
            "🗑 Delete",
            "↺ Restore Deleted",
            "📁 Open Folder",
            "＋ Add Folder to Workspace",
            "− Remove Folder from Workspace",
        ];

        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == i { "> " } else { "  " };
            lines.push(format!("{}{}", marker, action));
        }

        lines.push("────────────────────────────────────────".to_string());

        if let Some(ref mode) = self.create_mode {
            lines.push(format!("new {}: {}_ (Enter create, Esc cancel)", mode, self.create_name));
        }

        for (i, item) in self.items.iter().enumerate() {
            let select_idx = i + 7;
            let marker = if self.selected == select_idx { "> " } else { "  " };
            let indent = "  ".repeat(item.depth);
            let icon = if item.is_dir {
                if self.expanded.contains(&item.path) {
                    "▾ 📁 "
                } else {
                    "▸ 📁 "
                }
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

        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        self.update_last_selected_root();
        if index < 7 {
            let action_id = match index {
                0 => "create-file",
                1 => "create-dir",
                2 => "delete",
                3 => "restore",
                4 => "open-workspace",
                5 => "add-external-folder",
                6 => "remove-folder-from-workspace",
                _ => "",
            };
            self.execute_file_action(action_id)
        } else {
            let item_idx = index - 7;
            if let Some(item) = self.items.get(item_idx).cloned() {
                if item.is_dir {
                    if self.expanded.contains(&item.path) {
                        self.expanded.remove(&item.path);
                    } else {
                        self.expanded.insert(item.path);
                    }
                    self.rebuild_tree();
                    Vec::new()
                } else {
                    process_swap_files(&item.path, &config.explorer.swap_file_action, &self.cwd);
                    vec![SidebarCommand::OpenFile {
                        path: item.path,
                        line: None,
                        focus: true,
                        add_to_open_editors: true,
                    }]
                }
            } else {
                Vec::new()
            }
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
                    return Vec::new();
                }
                KeyCode::Enter => {
                    self.commit_create();
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    self.create_name.pop();
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.create_name.push(c);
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
                        self.update_last_selected_root();
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.selected + 1 < self.selectable_count() {
                        self.selected += 1;
                        self.update_last_selected_root();
                    }
                    return Vec::new();
                }
                KeyCode::Enter | KeyCode::Char('l') => {
                    return self.execute_by_index(self.selected, config);
                }
                KeyCode::Char('h') | KeyCode::Esc => {
                    if self.selected >= 7 {
                        let item_idx = self.selected - 7;
                        if let Some(item) = self.items.get(item_idx) {
                            if item.is_dir && self.expanded.contains(&item.path) {
                                let path = item.path.clone();
                                self.expanded.remove(&path);
                                self.rebuild_tree();
                            }
                        }
                    }
                    return Vec::new();
                }
                KeyCode::Char(' ') => {
                    if self.selected >= 7 {
                        let item_idx = self.selected - 7;
                        if let Some(item) = self.items.get(item_idx) {
                            if item.is_dir {
                                let path = item.path.clone();
                                if self.expanded.contains(&path) {
                                    self.expanded.remove(&path);
                                } else {
                                    self.expanded.insert(path);
                                }
                                self.rebuild_tree();
                            }
                        }
                    }
                    return Vec::new();
                }
                KeyCode::F(2) => {
                    if let Some((path, is_dir)) = self.get_selected_item() {
                        if is_dir {
                            return vec![SidebarCommand::RenameFolder(Some(path))];
                        } else {
                            return vec![SidebarCommand::RenameFile(Some(path))];
                        }
                    }
                    return Vec::new();
                }
                _ => {}
            }
        }

        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.execute_by_index(row, config)
    }

    fn get_selected_path(&self) -> Option<PathBuf> {
        self.get_selected_item().map(|(p, _)| p)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        if let Some(ref last) = self.last_selected_root {
            if !self.roots.contains(last) {
                self.last_selected_root = None;
            }
        }
        self.rebuild_tree();
        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn explorer_plugin_actions_and_tree() {
        let dir = tempdir().unwrap();
        let path = dir.path();
        let cfg = Config::default();

        // Create a subfolder and a file
        let sub = path.join("subdir");
        fs::create_dir(&sub).unwrap();
        let test_file = sub.join("test.txt");
        fs::write(&test_file, "hello world").unwrap();

        let mut plugin = ExplorerPlugin::new(path, &cfg);
        assert_eq!(plugin.id(), "explorer");

        // Action buttons check
        let lines = plugin.render_lines(40);
        assert!(lines.iter().any(|l| l.contains("+ New File")));
        assert!(lines.iter().any(|l| l.contains("+ New Folder")));
        assert!(lines.iter().any(|l| l.contains("🗑 Delete")));
        assert!(lines.iter().any(|l| l.contains("↺ Restore Deleted")));
        assert!(lines.iter().any(|l| l.contains("− Remove Folder from Workspace")));
        assert!(!lines.iter().any(|l| l.contains("Remove External Folder")));
        assert!(!lines.iter().any(|l| l.contains("📁 📁")), "Should not have double folder icons");

        // Test Remove Folder from Workspace action
        let cmd = plugin.execute_by_index(6, &cfg);
        assert_eq!(cmd, vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);

        // Test with multiple roots
        let extra_dir = tempdir().unwrap();
        plugin.on_roots_changed(&[path.to_path_buf(), extra_dir.path().to_path_buf()]);
        assert_eq!(plugin.roots.len(), 2);
        let cmd_multi = plugin.execute_by_index(6, &cfg);
        assert_eq!(cmd_multi, vec![SidebarCommand::RemoveFolderFromWorkspace(Some(extra_dir.path().to_path_buf()))]);

        // Create file action
        plugin.execute_file_action("create-file");
        assert_eq!(plugin.create_mode.as_deref(), Some("file"));
        plugin.create_name = "created.txt".to_string();
        plugin.commit_create();
        assert!(path.join("created.txt").exists());

        // Create dir action
        plugin.execute_file_action("create-dir");
        assert_eq!(plugin.create_mode.as_deref(), Some("dir"));
        plugin.create_name = "created_dir".to_string();
        plugin.commit_create();
        assert!(path.join("created_dir").is_dir());

        // Expand subdir
        let subdir_pos = plugin.items.iter().position(|i| i.path == sub);
        assert!(subdir_pos.is_some());
        let item_idx = subdir_pos.unwrap() + 7;
        plugin.execute_by_index(item_idx, &cfg);
        assert!(plugin.expanded.contains(&sub));

        // Rebuild tree should show test.txt
        plugin.rebuild_tree();
        assert!(plugin.items.iter().any(|i| i.path == test_file));

        // Test delete and restore
        let test_file_pos = plugin.items.iter().position(|i| i.path == test_file).unwrap();
        plugin.selected = test_file_pos + 7;
        plugin.delete_selected();
        assert!(!test_file.exists());
        assert_eq!(plugin.deleted_history.len(), 1);

        plugin.restore_last_deleted();
        assert!(test_file.exists());
    }
}
