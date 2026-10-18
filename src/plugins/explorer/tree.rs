use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::types::{ExplorerPlugin, TreeItem};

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

    pub(crate) fn populate_dir(&mut self, dir: &Path, depth: usize) {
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
}

