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

pub fn run_git_checkout(cwd: &Path, branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", branch])
        .current_dir(cwd)
        .output();
    match out {
        Ok(o) => {
            if o.status.success() {
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if msg.is_empty() {
                    Ok(format!("Switched to branch '{}'", branch))
                } else {
                    Ok(msg)
                }
            } else {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.is_empty() {
                    Err(format!("Failed to checkout branch '{}'", branch))
                } else {
                    Err(err)
                }
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn run_git_checkout_new_branch(cwd: &Path, new_branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", "-b", new_branch])
        .current_dir(cwd)
        .output();
    match out {
        Ok(o) => {
            if o.status.success() {
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if msg.is_empty() {
                    Ok(format!("Switched to a new branch '{}'", new_branch))
                } else {
                    Ok(msg)
                }
            } else {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.is_empty() {
                    Err(format!("Failed to create branch '{}'", new_branch))
                } else {
                    Err(err)
                }
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn run_git_push(cwd: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .args(["push"])
        .current_dir(cwd)
        .output();
    match out {
        Ok(o) => {
            if o.status.success() {
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if msg.is_empty() {
                    Ok("Push successful".to_string())
                } else {
                    Ok(msg)
                }
            } else {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.contains("has no upstream branch") || err.contains("--set-upstream") {
                    let current_branch = query_current_branch(cwd);
                    let out2 = Command::new("git")
                        .args(["push", "--set-upstream", "origin", &current_branch])
                        .current_dir(cwd)
                        .output();
                    match out2 {
                        Ok(o2) if o2.status.success() => {
                            Ok(format!("Push successful (set upstream to origin/{})", current_branch))
                        }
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

