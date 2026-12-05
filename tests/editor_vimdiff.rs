use std::fs;
use std::process::Command;
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};

fn setup_git_repo(path: &std::path::Path) {
    Command::new("git")
        .args(["init"])
        .current_dir(path)
        .output()
        .expect("git init failed");
    Command::new("git")
        .args(["config", "user.name", "Test User"])
        .current_dir(path)
        .output()
        .expect("git config user.name failed");
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(path)
        .output()
        .expect("git config user.email failed");
}

fn git_commit_file(repo: &std::path::Path, file_name: &str, content: &str) {
    let file_path = repo.join(file_name);
    fs::write(&file_path, content).expect("write file failed");
    Command::new("git")
        .args(["add", file_name])
        .current_dir(repo)
        .output()
        .expect("git add failed");
    Command::new("git")
        .args(["commit", "-m", &format!("commit {}", file_name)])
        .current_dir(repo)
        .output()
        .expect("git commit failed");
}

#[test]
fn unchanged_file_uses_vim_and_changed_file_uses_vimdiff() {
    let dir = tempdir().unwrap();
    let repo_path = dir.path();
    setup_git_repo(repo_path);

    // Commit file1 and file2
    git_commit_file(repo_path, "clean.rs", "fn clean() -> bool { true }\n");
    git_commit_file(repo_path, "modified.rs", "fn old() {}\n");

    let mut app = VimaiApp::new(repo_path).unwrap();

    let clean_path = repo_path.join("clean.rs");
    let modified_path = repo_path.join("modified.rs");

    // 1. Unchanged file check
    assert!(!app.is_file_changed(&clean_path));

    // 2. Modify modified.rs on disk
    fs::write(&modified_path, "fn modified_new() {}\n").unwrap();
    assert!(app.is_file_changed(&modified_path));

    // 3. get_original_file_for_diff returns original HEAD content
    let orig_head_file = app.get_original_file_for_diff(&modified_path).expect("orig diff file");
    let orig_content = fs::read_to_string(&orig_head_file).expect("read head file");
    assert_eq!(orig_content, "fn old() {}\n");

    // 4. Open clean file: launches standard vim
    app.open_file_in_editor_with_focus(&clean_path, None, true);
    assert_eq!(app.active_file.as_deref(), Some(clean_path.as_path()));
    if let Some(session) = app.panes.get(&PRIMARY_PANE_ID) {
        let launch = &session.launch_command;
        assert!(launch.starts_with("vim") || launch.starts_with("vi"), "Expected vim, got: {}", launch);
        assert!(!launch.contains("vimdiff"), "Clean file should not use vimdiff: {}", launch);
    }

    // 5. Check pane tab name
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "clean.rs");

    // 6. Open modified file: switches to vimdiff side by side
    app.open_file_in_editor_with_focus(&modified_path, None, true);
    assert_eq!(app.active_file.as_deref(), Some(modified_path.as_path()));
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "modified.rs [DIFF]");

    // 7. Restart editor directly on modified file: launches vimdiff
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let _ = session.kill();
    }
    app.ensure_editor_running();
    if let Some(session) = app.panes.get(&PRIMARY_PANE_ID) {
        let launch = &session.launch_command;
        assert!(launch.contains("vimdiff") || launch.contains(" -d "), "Modified file must launch vimdiff: {}", launch);
        assert!(launch.contains("HEAD_modified.rs"), "Vimdiff command must include original HEAD file: {}", launch);
        assert!(launch.contains("modified.rs"), "Vimdiff command must include target modified file: {}", launch);
    }
}

#[test]
fn untracked_new_file_uses_vim() {
    let dir = tempdir().unwrap();
    let repo_path = dir.path();
    setup_git_repo(repo_path);

    // Commit a baseline file so HEAD exists
    git_commit_file(repo_path, "base.txt", "base\n");

    let mut app = VimaiApp::new(repo_path).unwrap();

    // Untracked new file on disk
    let untracked = repo_path.join("untracked.txt");
    fs::write(&untracked, "new untracked file").unwrap();

    assert!(!app.is_file_changed(&untracked));
    assert!(app.get_original_file_for_diff(&untracked).is_none());

    app.open_file_in_editor_with_focus(&untracked, None, true);
    if let Some(session) = app.panes.get(&PRIMARY_PANE_ID) {
        let launch = &session.launch_command;
        assert!(!launch.contains("vimdiff"), "Untracked file should use vim, not vimdiff: {}", launch);
    }
}

#[test]
fn compare_multiple_files_launches_vimdiff_and_updates_tab_title() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let f1 = root.join("one.rs");
    let f2 = root.join("two.rs");
    let f3 = root.join("three.rs");
    fs::write(&f1, "fn one() {}\n").unwrap();
    fs::write(&f2, "fn two() {}\n").unwrap();
    fs::write(&f3, "fn three() {}\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();

    // Kill primary session so compare_files_in_editor spawns vimdiff directly
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let _ = session.kill();
    }

    app.compare_files_in_editor(&[f1.clone(), f2.clone()]);
    assert_eq!(app.comparing_files, vec![f1.clone(), f2.clone()]);
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "one.rs <-> two.rs [DIFF]");
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    if let Some(session) = app.panes.get(&PRIMARY_PANE_ID) {
        let launch = &session.launch_command;
        assert!(
            launch.contains("vimdiff") || launch.contains(" -d "),
            "Multi-file compare must launch vimdiff: {}",
            launch
        );
        assert!(launch.contains("one.rs"), "Command must include first file: {}", launch);
        assert!(launch.contains("two.rs"), "Command must include second file: {}", launch);
    }

    // Comparing 3 files shows count badge in tab title
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let _ = session.kill();
    }
    app.compare_files_in_editor(&[f1.clone(), f2.clone(), f3.clone()]);
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "COMPARE (3 files) [DIFF]");

    // try_reload_active_file keeps multi-file comparison intact
    assert!(app.try_reload_active_file());
    assert_eq!(app.comparing_files.len(), 3);

    // Opening a single file clears multi-file comparison state
    app.open_file_in_editor_with_focus(&f1, None, true);
    assert!(app.comparing_files.is_empty());
    assert_eq!(app.pane_tab_name(PRIMARY_PANE_ID), "one.rs");
}
