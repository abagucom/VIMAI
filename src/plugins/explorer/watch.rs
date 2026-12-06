use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Instant, SystemTime},
};

use crate::shared::sync_mtime;

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::ExplorerPlugin;

fn check_map_mtime(map: &mut HashMap<PathBuf, SystemTime>, path: PathBuf) -> bool {
    let mut cached = map.get(&path).copied();
    if sync_mtime(&path, &mut cached) {
        if let Some(mtime) = cached {
            map.insert(path, mtime);
        }
        true
    } else {
        false
    }
}

impl ExplorerPlugin {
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
            let n =
                unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };

            if n > 0 {
                while unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) }
                    > 0
                {}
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
            if check_map_mtime(&mut self.last_known_index_mtime, r.join(".git").join("index")) {
                changed = true;
            }
            if check_map_mtime(&mut self.last_known_head_mtime, r.join(".git").join("HEAD")) {
                changed = true;
            }
        }

        if changed {
            self.rebuild_tree();
            true
        } else {
            false
        }
    }
}
