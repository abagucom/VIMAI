use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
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
    pub items: Vec<TreeItem>,
    pub create_mode: Option<String>, // "file" or "dir"
    pub create_name: String,
    pub external_picker_mode: Option<String>, // "file" or "dir"
    pub deleted_history: Vec<DeletedItem>,
    pub git_status_cache: HashMap<PathBuf, String>,
    pub last_selected_root: Option<PathBuf>,
    pub workspace_name: Option<String>, // user-defined workspace name; None = show "WORKSPACE"
}

