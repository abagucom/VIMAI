use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Instant, SystemTime},
};

#[derive(Debug, Clone)]
pub struct TreeItem {
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub name: String,
    pub git_status: Option<String>,
    pub is_deleted: bool,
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
    pub selected_files: Vec<PathBuf>,
    pub items: Vec<TreeItem>,
    pub create_mode: Option<String>, // "file" or "dir"
    pub create_name: String,
    pub external_picker_mode: Option<String>, // "file" or "dir"
    pub deleted_history: Vec<DeletedItem>,
    pub git_status_cache: HashMap<PathBuf, String>,
    pub last_selected_root: Option<PathBuf>,
    pub workspace_name: Option<String>, // user-defined workspace name; None = show "WORKSPACE"

    #[cfg(target_os = "linux")]
    pub inotify_fd: Option<libc::c_int>,
    #[cfg(target_os = "linux")]
    pub watched_wds: HashMap<PathBuf, libc::c_int>,
    pub git_dirty: bool,
    pub last_git_event: Option<Instant>,
    pub last_known_index_mtime: HashMap<PathBuf, SystemTime>,
    pub last_known_head_mtime: HashMap<PathBuf, SystemTime>,
}

impl Drop for ExplorerPlugin {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd {
            unsafe {
                libc::close(fd);
            }
        }
    }
}

