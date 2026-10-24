use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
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

        // Section header for workspace (depth 0)
        let ws_header_path = PathBuf::from(WORKSPACE_HEADER_PATH);
        let header_name = self.workspace_name.clone().unwrap_or_else(|| "WORKSPACE".to_string());
        self.items.push(TreeItem {
            path: ws_header_path.clone(),
            is_dir: true,
            depth: 0,
            name: header_name,
            git_status: None,
        });

        // When workspace is expanded, show root folders (depth 1)
        if self.expanded.contains(&ws_header_path) {
            let roots = self.roots.clone();
            for (root_idx, root) in roots.iter().enumerate() {
                let root_folder_name = resolve_root_folder_name(root);
                let display_name = if roots.len() > 1 {
                    format!("[{}] {}", root_idx + 1, root_folder_name)
                } else {
                    root_folder_name
                };

                self.items.push(TreeItem {
                    path: root.clone(),
                    is_dir: true,
                    depth: 1,
                    name: display_name,
                    git_status: None,
                });

                if self.expanded.contains(root) {
                    self.populate_dir(root, 2);
                }
            }
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub(crate) fn populate_dir(&mut self, dir: &Path, depth: usize) {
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
}
