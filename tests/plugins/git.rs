use tempfile::tempdir;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::git::{
    query_current_branch, query_git_status, run_git_commit, run_git_stage_all,
    run_git_unstage_all,
};
use vimai::plugins::SidebarPlugin;

// ──── GitPlugin ───────────────────────────────────────────────────────────────

#[test]
fn git_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    assert_eq!(plugin.id(), "git");
}

#[test]
fn git_plugin_renders_with_branch_info() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Branch:")));
}

#[test]
fn git_plugin_renders_action_buttons() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("[Stage All]")));
    assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
    assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
}

#[test]
fn git_plugin_renders_non_empty_for_any_dir() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(20);
    // Even without a git repo, it should show something
    assert!(!lines.is_empty());
}

#[test]
fn git_plugin_selectable_count_is_positive() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    // At minimum branch + action buttons are selectable
    assert!(plugin.selectable_count() > 0);
}

#[test]
fn git_plugin_refresh_does_not_panic() {
    let dir = tempdir().unwrap();
    let mut plugin = GitPlugin::new(dir.path());
    plugin.refresh(); // non-git dir: should not panic, just refresh gracefully
}

// ──── git::operations ─────────────────────────────────────────────────────────

#[test]
fn query_current_branch_returns_string_for_non_git_dir() {
    let dir = tempdir().unwrap();
    // Not a git repo; should return some fallback string, not panic
    let branch = query_current_branch(dir.path());
    // Any string is valid — including empty or "unknown"
    let _ = branch;
}

#[test]
fn query_git_status_returns_empty_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let entries = query_git_status(dir.path());
    // Non-git dir yields no entries
    assert!(entries.is_empty());
}

#[test]
fn run_git_stage_all_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_stage_all(dir.path()); // should complete without panicking
}

#[test]
fn run_git_unstage_all_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_unstage_all(dir.path());
}

#[test]
fn run_git_commit_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_commit(dir.path(), "test commit");
}
