use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

/// Parsed line from `git status --porcelain=1 -uall`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitPorcelainLine {
    pub index_status: char,
    pub worktree_status: char,
    pub raw_code: String,
    pub rel_path: String,
}

/// Parses one line of `git status --porcelain=1` output into index/worktree states and path.
pub fn parse_porcelain_line(line: &str) -> Option<GitPorcelainLine> {
    if line.len() < 3 {
        return None;
    }
    let raw_code = line[0..2].to_string();
    let mut chars = raw_code.chars();
    let index_status = chars.next()?;
    let worktree_status = chars.next()?;
    let rel_path = line[3..].trim().to_string();
    Some(GitPorcelainLine {
        index_status,
        worktree_status,
        raw_code,
        rel_path,
    })
}

/// Runs `git status --porcelain=1 -uall` in `cwd` and returns parsed entries, or `None` on git failure.
pub fn run_git_porcelain(cwd: &Path) -> Option<Vec<GitPorcelainLine>> {
    let out = Command::new("git")
        .args(["status", "--porcelain=1", "-uall"])
        .current_dir(cwd)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Some(stdout.lines().filter_map(parse_porcelain_line).collect())
}

/// Compares `path`'s modified timestamp against `cached`; updates `cached` and returns `true` on change.
pub fn sync_mtime(path: &Path, cached: &mut Option<SystemTime>) -> bool {
    if let Ok(meta) = std::fs::metadata(path) {
        if let Ok(mtime) = meta.modified() {
            if *cached != Some(mtime) {
                *cached = Some(mtime);
                return true;
            }
        }
    }
    false
}
