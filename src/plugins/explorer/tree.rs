use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

use super::types::{ExplorerPlugin, TreeItem};

pub const WORKSPACE_HEADER_PATH: &str = "__WORKSPACE_HEADER__";

pub fn resolve_root_folder_name(root: &Path) -> String {
    let default_name = root.file_name().unwrap_or_default().to_string_lossy().to_string();
    if default_name.is_empty() || default_name == "workspace" {
        // 1. Explicit env vars
        if let Ok(name) = std::env::var("VIMAI_WORKSPACE_NAME") {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Ok(name) = std::env::var("WORKSPACE_NAME") {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }

        // 2. Try git remote repository name if .git exists
        if let Ok(git_cfg) = fs::read_to_string(root.join(".git").join("config")) {
            for line in git_cfg.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("url") {
                    if let Some((_, url)) = trimmed.split_once('=') {
                        let url_trim = url.trim().trim_end_matches(".git");
                        if let Some((_, repo_name)) = url_trim.rsplit_once('/') {
                            if !repo_name.is_empty() {
                                return repo_name.to_string();
                            }
                        }
                    }
                }
            }
        }

        // 3. Try Cargo.toml package name if available
        if let Ok(cargo_str) = fs::read_to_string(root.join("Cargo.toml")) {
            for line in cargo_str.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("name") {
                    if let Some((_, val)) = trimmed.split_once('=') {
                        let pkg = val.trim().trim_matches('"').trim_matches('\'').trim();
                        if !pkg.is_empty() {
                            return pkg.to_string();
                        }
                    }
                }
            }
        }
    }

    if default_name.is_empty() {
        "workspace".to_string()
    } else {
        default_name
    }
}

impl ExplorerPlugin {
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
        let roots_to_check = if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        };

        for root in roots_to_check {
            let output = Command::new("git")
                .args(["status", "--porcelain=1", "-uall"])
                .current_dir(&root)
                .output();

            if let Ok(out) = output {
                if !out.status.success() {
                    continue;
                }
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines() {
                    if line.len() < 3 {
                        continue;
                    }
                    let status_code = &line[0..2];
                    let file_part = line[3..].trim();
                    let full_path = root.join(file_part);

                    let marker = if status_code.contains('D') {
                        "D"
                    } else if status_code.contains('A') {
                        "A"
                    } else if status_code.contains('?') {
                        "U"
                    } else if status_code.contains('M') {
                        "M"
                    } else {
                        "*"
                    };
                    self.git_status_cache.insert(full_path, marker.to_string());
                }
            }
        }
    }

    /// Aggregates git status for folders based on descendant files and deleted history.
    /// Modified/deleted files give folder status "M", untracked/added give "U" or "A".
    pub fn build_folder_git_status_map(&self) -> HashMap<PathBuf, String> {
        let mut map: HashMap<PathBuf, String> = HashMap::new();

        // 1. Process git_status_cache
        for (path, status) in &self.git_status_cache {
            let is_modified = matches!(status.as_str(), "*" | "M" | "D");

            // If the path itself is a directory in git status
            if path.is_dir() {
                if is_modified {
                    map.insert(path.clone(), "M".to_string());
                } else {
                    map.entry(path.clone()).or_insert_with(|| status.clone());
                }
            }

            // Walk up all ancestor directories
            let mut current = path.parent();
            while let Some(dir) = current {
                if is_modified {
                    map.insert(dir.to_path_buf(), "M".to_string());
                } else if !map.get(dir).map(|s| s == "M" || s == "*").unwrap_or(false) {
                    map.insert(dir.to_path_buf(), status.clone());
                }
                current = dir.parent();
            }
        }

        // 2. Process deleted_history
        for item in &self.deleted_history {
            if !item.original_path.exists() {
                let mut current = item.original_path.parent();
                while let Some(dir) = current {
                    map.insert(dir.to_path_buf(), "M".to_string());
                    current = dir.parent();
                }
            }
        }

        map
    }

    pub fn sync_watches(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd {
            let mut desired = HashSet::new();
            let roots = if self.roots.is_empty() {
                vec![self.cwd.clone()]
            } else {
                self.roots.clone()
            };

            for r in &roots {
                if r.is_dir() {
                    desired.insert(r.clone());
                    let git_dir = r.join(".git");
                    if git_dir.is_dir() {
                        desired.insert(git_dir);
                    }
                }
            }

            for exp in &self.expanded {
                if exp.is_dir() && !exp.starts_with(WORKSPACE_HEADER_PATH) {
                    desired.insert(exp.clone());
                }
            }

            // Remove watches for paths that are no longer in desired set
            self.watched_wds.retain(|path, &mut wd| {
                if !desired.contains(path) {
                    unsafe {
                        libc::inotify_rm_watch(fd, wd);
                    }
                    false
                } else {
                    true
                }
            });

            // Add watches for newly desired paths
            let mask = libc::IN_MODIFY
                | libc::IN_CLOSE_WRITE
                | libc::IN_MOVED_TO
                | libc::IN_MOVED_FROM
                | libc::IN_CREATE
                | libc::IN_DELETE
                | libc::IN_ATTRIB;

            for path in desired {
                if !self.watched_wds.contains_key(&path) {
                    if let Ok(c_path) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) {
                        let wd = unsafe { libc::inotify_add_watch(fd, c_path.as_ptr(), mask) };
                        if wd >= 0 {
                            self.watched_wds.insert(path, wd);
                        }
                    }
                }
            }
        }
    }

    pub fn poll_events(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd {
            let mut buf = [0u8; 4096];
            let n = unsafe {
                libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len())
            };

            if n > 0 {
                // Drain any additional events in the inotify queue
                while unsafe {
                    libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len())
                } > 0 {}

                self.git_dirty = true;
                self.last_git_event = Some(Instant::now());
            }

            if self.git_dirty {
                if let Some(last) = self.last_git_event {
                    if last.elapsed() >= std::time::Duration::from_millis(80) {
                        self.git_dirty = false;
                        self.last_git_event = None;
                        self.rebuild_tree();
                        return true;
                    }
                }
            }

            return self.poll_fallback_git_status();
        }

        self.poll_fallback_git_status()
    }

    pub fn poll_fallback_git_status(&mut self) -> bool {
        let mut changed = false;
        let roots = if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        };

        for r in &roots {
            let index_path = r.join(".git").join("index");
            if let Ok(meta) = fs::metadata(&index_path) {
                if let Ok(mtime) = meta.modified() {
                    let prev = self.last_known_index_mtime.get(&index_path).copied();
                    if prev != Some(mtime) {
                        self.last_known_index_mtime.insert(index_path, mtime);
                        changed = true;
                    }
                }
            }

            let head_path = r.join(".git").join("HEAD");
            if let Ok(meta) = fs::metadata(&head_path) {
                if let Ok(mtime) = meta.modified() {
                    let prev = self.last_known_head_mtime.get(&head_path).copied();
                    if prev != Some(mtime) {
                        self.last_known_head_mtime.insert(head_path, mtime);
                        changed = true;
                    }
                }
            }
        }

        if changed {
            self.rebuild_tree();
            true
        } else {
            false
        }
    }

    pub fn rebuild_tree(&mut self) {
        self.refresh_git_status();
        self.sync_watches();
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
                is_deleted: false,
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
                        is_deleted: false,
                    });
                }
            }
            return;
        }

        // Section header for workspace (depth 0)
        let ws_header_path = PathBuf::from(WORKSPACE_HEADER_PATH);
        let header_name = self.workspace_name.clone().unwrap_or_else(|| "WORKSPACE".to_string());
        self.items.push(TreeItem {
            path: ws_header_path.clone(),
            is_dir: true,
            depth: 0,
            name: header_name,
            git_status: None,
            is_deleted: false,
        });

        // When workspace is expanded, show root folders (depth 1)
        if self.expanded.contains(&ws_header_path) {
            let folder_status_map = self.build_folder_git_status_map();
            let roots = self.roots.clone();
            for (root_idx, root) in roots.iter().enumerate() {
                let root_folder_name = resolve_root_folder_name(root);
                let display_name = if roots.len() > 1 {
                    format!("[{}] {}", root_idx + 1, root_folder_name)
                } else {
                    root_folder_name
                };

                let git_status = folder_status_map.get(root).cloned();

                self.items.push(TreeItem {
                    path: root.clone(),
                    is_dir: true,
                    depth: 1,
                    name: display_name,
                    git_status,
                    is_deleted: false,
                });

                if self.expanded.contains(root) {
                    self.populate_dir(root, 2, &folder_status_map);
                }
            }
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub(crate) fn populate_dir(
        &mut self,
        dir: &Path,
        depth: usize,
        folder_status_map: &HashMap<PathBuf, String>,
    ) {
        if !self.expanded.contains(dir) {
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
                if crate::swap_file::is_vim_temporary_file(&name) {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                entries.push((path, entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false), name));
            }
        }

        // Include deleted files from deleted_history
        for item in &self.deleted_history {
            if item.original_path.parent() == Some(dir) && !item.original_path.exists() {
                if !entries.iter().any(|(p, _, _)| p == &item.original_path) {
                    let name = item.original_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    entries.push((item.original_path.clone(), item.is_dir, name));
                }
            }
        }

        // Include deleted files from git_status_cache
        for (path, marker) in &self.git_status_cache {
            if marker == "D" && path.parent() == Some(dir) && !path.exists() {
                if !entries.iter().any(|(p, _, _)| p == path) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    entries.push((path.clone(), false, name));
                }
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
            let is_in_deleted_history = self.deleted_history.iter().any(|d| d.original_path == path && !path.exists());
            let is_git_deleted = self.git_status_cache.get(&path).map(|s| s == "D").unwrap_or(false) && !path.exists();
            let is_deleted = is_in_deleted_history || is_git_deleted;

            let git_status = if is_deleted {
                Some("D".to_string())
            } else if is_dir {
                folder_status_map.get(&path).cloned()
            } else {
                self.git_status_cache.get(&path).cloned()
            };

            self.items.push(TreeItem {
                path: path.clone(),
                is_dir,
                depth,
                name,
                git_status,
                is_deleted,
            });

            if is_dir && self.expanded.contains(&path) {
                self.populate_dir(&path, depth + 1, folder_status_map);
            }
        }
    }
}
