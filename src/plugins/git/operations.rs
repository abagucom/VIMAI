use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::shared::run_git_porcelain;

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

pub fn query_branches(cwd: &Path) -> Vec<String> {
    let mut branches = Vec::new();
    let out = Command::new("git")
        .args(["branch", "--format=%(refname:short)"])
        .current_dir(cwd)
        .output();
    if let Ok(o) = out {
        let stdout = String::from_utf8_lossy(&o.stdout);
        for line in stdout.lines() {
            let b = line.trim();
            if !b.is_empty() && !branches.contains(&b.to_string()) {
                branches.push(b.to_string());
            }
        }
    }
    branches
}

pub fn query_git_status(cwd: &Path) -> Vec<GitFileEntry> {
    let mut entries = Vec::new();
    let Some(parsed) = run_git_porcelain(cwd) else {
        return entries;
    };
    for item in parsed {
        let path = cwd.join(&item.rel_path);
        if item.index_status != ' ' && item.index_status != '?' {
            entries.push(GitFileEntry {
                path: path.clone(),
                status: item.index_status.to_string(),
                staged: true,
            });
        }
        if item.worktree_status != ' ' && item.worktree_status != '?' {
            entries.push(GitFileEntry {
                path: path.clone(),
                status: item.worktree_status.to_string(),
                staged: false,
            });
        } else if item.index_status == '?' {
            entries.push(GitFileEntry {
                path,
                status: "?".to_string(),
                staged: false,
            });
        }
    }
    entries
}

pub fn run_git_stage_all(cwd: &Path) {
    let _ = Command::new("git").args(["add", "-A"]).current_dir(cwd).status();
}

pub fn run_git_unstage_all(cwd: &Path) {
    let _ = Command::new("git").args(["reset"]).current_dir(cwd).status();
}

pub fn run_git_commit(cwd: &Path, message: &str) {
    if !message.is_empty() {
        let _ = Command::new("git")
            .args(["commit", "-m", message])
            .current_dir(cwd)
            .status();
    }
}

fn format_git_stderr_result(
    out: std::io::Result<Output>,
    ok_fallback: String,
    err_fallback: String,
) -> Result<String, String> {
    match out {
        Ok(o) => {
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if o.status.success() {
                Ok(if msg.is_empty() { ok_fallback } else { msg })
            } else {
                Err(if msg.is_empty() { err_fallback } else { msg })
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn run_git_checkout(cwd: &Path, branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", branch])
        .current_dir(cwd)
        .output();
    format_git_stderr_result(
        out,
        format!("Switched to branch '{}'", branch),
        format!("Failed to checkout branch '{}'", branch),
    )
}

pub fn run_git_checkout_new_branch(cwd: &Path, new_branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", "-b", new_branch])
        .current_dir(cwd)
        .output();
    format_git_stderr_result(
        out,
        format!("Switched to a new branch '{}'", new_branch),
        format!("Failed to create branch '{}'", new_branch),
    )
}

pub fn run_git_push(cwd: &Path) -> Result<String, String> {
    let out = Command::new("git").args(["push"]).current_dir(cwd).output();
    match out {
        Ok(o) => {
            if o.status.success() {
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Ok(if msg.is_empty() {
                    "Push successful".to_string()
                } else {
                    msg
                })
            } else {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.contains("has no upstream branch") || err.contains("--set-upstream") {
                    let current_branch = query_current_branch(cwd);
                    let out2 = Command::new("git")
                        .args(["push", "--set-upstream", "origin", &current_branch])
                        .current_dir(cwd)
                        .output();
                    match out2 {
                        Ok(o2) if o2.status.success() => Ok(format!(
                            "Push successful (set upstream to origin/{})",
                            current_branch
                        )),
                        Ok(o2) => Err(String::from_utf8_lossy(&o2.stderr).trim().to_string()),
                        Err(e2) => Err(e2.to_string()),
                    }
                } else if err.is_empty() {
                    Err("Push failed".to_string())
                } else {
                    Err(err)
                }
            }
        }
        Err(e) => Err(e.to_string()),
    }
}
