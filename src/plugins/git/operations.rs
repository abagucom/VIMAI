use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone)]
pub struct GitFileEntry {
    pub path: PathBuf,
    pub status: String,
    pub staged: bool,
}

pub fn query_current_branch(cwd: &Path) -> String {
    let branch_out = Command::new("git")
        .args(["branch", "--show-current"])
        .current_dir(cwd)
        .output();
    if let Ok(out) = branch_out {
        let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !b.is_empty() {
            return b;
        }
    }
    "master".to_string()
}

pub fn query_git_status(cwd: &Path) -> Vec<GitFileEntry> {
    let mut entries = Vec::new();
    let status_out = Command::new("git")
        .args(["status", "--porcelain=1", "-uall"])
        .current_dir(cwd)
        .output();
    if let Ok(out) = status_out {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            if line.len() < 3 {
                continue;
            }
            let x = &line[0..1];
            let y = &line[1..2];
            let file_str = line[3..].trim();
            let path = cwd.join(file_str);

            if x != " " && x != "?" {
                entries.push(GitFileEntry {
                    path: path.clone(),
                    status: x.to_string(),
                    staged: true,
                });
            }
            if y != " " && y != "?" {
                entries.push(GitFileEntry {
                    path: path.clone(),
                    status: y.to_string(),
                    staged: false,
                });
            } else if x == "?" {
                entries.push(GitFileEntry {
                    path,
                    status: "?".to_string(),
                    staged: false,
                });
            }
        }
    }
    entries
}

pub fn run_git_stage_all(cwd: &Path) {
    let _ = Command::new("git")
        .args(["add", "-A"])
        .current_dir(cwd)
        .status();
}

pub fn run_git_unstage_all(cwd: &Path) {
    let _ = Command::new("git")
        .args(["reset"])
        .current_dir(cwd)
        .status();
}

pub fn run_git_commit(cwd: &Path, message: &str) {
    if !message.is_empty() {
        let _ = Command::new("git")
            .args(["commit", "-m", message])
            .current_dir(cwd)
            .status();
    }
}

