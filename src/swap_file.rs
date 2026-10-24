use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSwapFileResult {
    pub swap_files_found: Vec<PathBuf>,
    pub deleted_swap_files: Vec<PathBuf>,
    pub action_taken: String,
}

pub fn is_any_swap_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    if lower.contains(".sw") {
        if lower.ends_with(".swp") || lower.ends_with(".swo") || lower.ends_with(".swn") {
            return true;
        }
        if let Some(pos) = lower.rfind(".sw") {
            let suffix = &lower[pos + 3..];
            if suffix.is_empty() || suffix.chars().all(|c| c.is_ascii_alphanumeric()) {
                return true;
            }
        }
    }
    false
}

pub fn is_vim_temporary_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    is_any_swap_file(file_name)
        || (lower.starts_with(".viminf") && lower.ends_with(".tmp"))
        || lower == ".viminfo.tmp"
        || lower == ".viminfo.swp"
}

pub fn clean_blank_swap_files(dir: &Path, active_file: Option<&Path>, is_active_modified: bool) {
    if !dir.exists() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_file() {
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if is_vim_temporary_file(&name_str) {
                        if let Some(active) = active_file {
                            if is_active_modified && is_swap_file_for_target(&name_str, active) {
                                continue;
                            }
                        }
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }
}

pub fn is_swap_file_for_target(file_name: &str, target_path: &Path) -> bool {
    if !is_any_swap_file(file_name) {
        return false;
    }

    let basename = target_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if basename.is_empty() {
        return true;
    }

    if basename == file_name {
        return true;
    }

    let stem = target_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(basename);
    let resolved_str = target_path.to_string_lossy();
    let encoded_path = resolved_str.replace('/', "%");

    file_name.contains(basename)
        || file_name.contains(stem)
        || file_name.contains(&encoded_path)
        || file_name.starts_with(&format!(".{}.sw", basename))
}

pub fn find_swap_files(file_path: &Path, cwd: &Path) -> Vec<PathBuf> {
    let resolved = if file_path.is_absolute() {
        file_path.to_path_buf()
    } else {
        cwd.join(file_path)
    };

    let dir = resolved.parent().unwrap_or(cwd);
    let mut found = HashSet::new();

    // 1. Check target file local directory
    if dir.exists() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_file() {
                        let name = entry.file_name();
                        let name_str = name.to_string_lossy();
                        if is_swap_file_for_target(&name_str, &resolved) {
                            found.insert(entry.path());
                        }
                    }
                }
            }
        }
    }

    // 2. Scan standard swap directories
    let mut candidate_bases = vec![cwd.to_path_buf(), cwd.join(".vimai")];
    if dir != cwd {
        candidate_bases.push(dir.to_path_buf());
        candidate_bases.push(dir.join(".vimai"));
    }

    let swap_subdirs = [
        "vim/swap",
        "vim/state/swap",
        ".vim/swap",
        "nvim/data/nvim/swap",
        "nvim/state/nvim/swap",
        "nvim/cache/nvim/swap",
        "data/nvim/swap",
        "state/nvim/swap",
        "cache/nvim/swap",
        "swap",
    ];

    let mut swap_roots = Vec::new();
    for base in candidate_bases {
        for sub in &swap_subdirs {
            swap_roots.push(base.join(sub));
        }
    }

    if let Some(home) = dirs::home_dir() {
        swap_roots.push(home.join(".local/share/nvim/swap"));
        swap_roots.push(home.join(".local/state/nvim/swap"));
        swap_roots.push(home.join(".cache/nvim/swap"));
        swap_roots.push(home.join(".local/share/vim/swap"));
        swap_roots.push(home.join(".vim/swap"));
    }

    for root in swap_roots {
        if root.exists() {
            scan_swap_dir(&root, 0, &mut found);
        }
    }

    let mut result: Vec<PathBuf> = found.into_iter().collect();
    result.sort();
    result
}

fn scan_swap_dir(dir: &Path, depth: usize, found: &mut HashSet<PathBuf>) {
    if depth > 1 || !dir.exists() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() {
                    scan_swap_dir(&entry.path(), depth + 1, found);
                } else if ft.is_file() {
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if is_any_swap_file(&name_str) {
                        found.insert(entry.path());
                    }
                }
            }
        }
    }
}

pub fn process_swap_files(file_path: &Path, action: &str, cwd: &Path) -> ProcessSwapFileResult {
    let swap_files_found = find_swap_files(file_path, cwd);
    let mut deleted_swap_files = Vec::new();

    if !swap_files_found.is_empty() && action == "delete" {
        for swap in &swap_files_found {
            if swap.exists() {
                let _ = fs::remove_file(swap);
            }
            deleted_swap_files.push(swap.clone());
        }
    }

    ProcessSwapFileResult {
        swap_files_found,
        deleted_swap_files,
        action_taken: action.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_and_deletes_swap_file() {
        let dir = tempdir().unwrap();
        let target_file = dir.path().join("main.rs");
        fs::write(&target_file, "fn main() {}").unwrap();

        let swap_file = dir.path().join(".main.rs.swp");
        fs::write(&swap_file, "b0VIM").unwrap();

        let found = find_swap_files(&target_file, dir.path());
        assert!(found.contains(&swap_file));

        let result = process_swap_files(&target_file, "delete", dir.path());
        assert_eq!(result.deleted_swap_files.len(), 1);
        assert!(!swap_file.exists());
    }
}

