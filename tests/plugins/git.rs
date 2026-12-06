use crossterm::event::{KeyCode, KeyModifiers};
use std::process::Command;
use tempfile::tempdir;
use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::git::{
    query_branches, query_current_branch, query_git_status, run_git_checkout,
    run_git_checkout_new_branch, run_git_commit, run_git_push, run_git_stage_all,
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
    assert!(lines.iter().any(|l| l.contains("[Checkout Existing Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout New Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Git Push]")));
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
    // Minimum 6 action buttons
    assert_eq!(plugin.selectable_count(), 6);
}

#[test]
fn git_plugin_refresh_does_not_panic() {
    let dir = tempdir().unwrap();
    let mut plugin = GitPlugin::new(dir.path());
    plugin.refresh(); // non-git dir: should not panic, just refresh gracefully
}

// ──── Git Real Repository Integration Tests ──────────────────────────────────

fn init_test_git_repo(path: &std::path::Path) {
    let _ = Command::new("git").args(["init"]).current_dir(path).output();
    let _ = Command::new("git")
        .args(["config", "user.name", "TestUser"])
        .current_dir(path)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(path)
        .output();
    std::fs::write(path.join("README.md"), "# Hello").unwrap();
    let _ = Command::new("git")
        .args(["add", "README.md"])
        .current_dir(path)
        .output();
    let _ = Command::new("git")
        .args(["commit", "-m", "Initial commit"])
        .current_dir(path)
        .output();
}

#[test]
fn test_checkout_new_branch_and_checkout_existing_branch() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let mut plugin = GitPlugin::new(path);
    let initial_branch = plugin.current_branch.clone();
    assert!(!initial_branch.is_empty());

    // 1. Checkout new branch "feature-xyz" from current branch
    let res = plugin.checkout_new_branch("feature-xyz");
    assert!(res.is_ok());
    assert_eq!(plugin.current_branch, "feature-xyz");

    let branches = query_branches(path);
    assert!(branches.contains(&"feature-xyz".to_string()));
    assert!(branches.contains(&initial_branch));

    // 2. Checkout existing branch back to initial branch
    let res2 = plugin.checkout_branch(&initial_branch);
    assert!(res2.is_ok());
    assert_eq!(plugin.current_branch, initial_branch);
}

#[test]
fn test_git_plugin_interactive_new_branch_mode() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Select [Checkout New Branch] (index 4)
    plugin.execute_by_index(4, &cfg);
    assert!(plugin.checkout_new_mode);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("New Branch:")));

    // Type "my-new-branch"
    for c in "my-new-branch".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.new_branch_input, "my-new-branch");

    // Press Enter to confirm checkout
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(!plugin.checkout_new_mode);
    assert_eq!(plugin.current_branch, "my-new-branch");
}

#[test]
fn test_git_plugin_interactive_existing_branch_mode() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Create a secondary branch
    plugin.checkout_new_branch("branch-two").unwrap();
    assert_eq!(plugin.current_branch, "branch-two");

    // Select [Checkout Existing Branch] (index 3)
    plugin.execute_by_index(3, &cfg);
    assert!(plugin.checkout_existing_mode);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("Checkout Branch:")));
    assert!(lines.iter().any(|l| l.contains("branch-two")));

    // Select with arrow key and checkout
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(!plugin.checkout_existing_mode);
}

#[test]
fn test_git_plugin_push_action() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Calling push (index 5) on a repo with no remote returns a clean message without panicking
    let cmds = plugin.execute_by_index(5, &cfg);
    assert!(!cmds.is_empty());
}

#[test]
fn test_vimai_app_window_title_shows_branch() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let mut app = VimaiApp::new(path).expect("App initialization");
    let branch = app.current_git_branch();
    assert!(!branch.is_empty());

    let title = app.window_title();
    assert!(title.contains(&branch));
    assert_eq!(title, format!("VIMAI - {}", branch));

    // Now switch branch in app's git plugin and verify window_title updates
    if let Some(git) = app.sidebar_host.get_plugin_mut("git") {
        git.handle_key(KeyCode::Esc, KeyModifiers::empty(), &app.config);
    }
    let _ = run_git_checkout_new_branch(path, "demo-branch");
    app.poll_sessions();
    let updated_title = app.window_title();
    assert!(updated_title.contains("demo-branch"));
    assert_eq!(updated_title, "VIMAI - demo-branch");
}

// ──── git::operations ─────────────────────────────────────────────────────────

#[test]
fn query_current_branch_returns_string_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let branch = query_current_branch(dir.path());
    let _ = branch;
}

#[test]
fn query_branches_returns_empty_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let branches = query_branches(dir.path());
    assert!(branches.is_empty());
}

#[test]
fn query_git_status_returns_empty_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let entries = query_git_status(dir.path());
    assert!(entries.is_empty());
}

#[test]
fn run_git_stage_all_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_stage_all(dir.path());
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

#[test]
fn run_git_checkout_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_checkout(dir.path(), "master");
    assert!(res.is_err());
}

#[test]
fn run_git_checkout_new_branch_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_checkout_new_branch(dir.path(), "new-branch");
    assert!(res.is_err());
}

#[test]
fn run_git_push_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_push(dir.path());
    assert!(res.is_err());
}

#[test]
fn git_plugin_renders_and_initializes() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    assert_eq!(plugin.id(), "git");
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Branch:")));
    assert!(lines.iter().any(|l| l.contains("[Stage All]")));
    assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
    assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout Existing Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout New Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Git Push]")));
}
