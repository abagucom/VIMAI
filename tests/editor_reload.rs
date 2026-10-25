use std::fs;
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID};

#[test]
fn opening_file_attaches_file_watcher() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("tracked.txt");
    fs::write(&file, "line 1").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_file_in_editor_with_focus(&file, None, true);

    assert_eq!(app.active_file.as_deref(), Some(file.as_path()));
    assert_eq!(app.file_watcher.watched_file.as_deref(), Some(file.as_path()));
}

#[test]
fn modifying_tracked_file_triggers_reload() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("reload_test.txt");
    fs::write(&file, "first version").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_file_in_editor_with_focus(&file, None, true);

    // Initial poll: no file changes
    assert!(!app.file_watcher.poll_file_changed());

    // Modify file externally on disk
    fs::write(&file, "second version changed on disk").unwrap();

    // Event-driven check detects change
    assert!(app.file_watcher.poll_file_changed());

    // try_reload_active_file succeeds when unmodified in editor
    let reloaded = app.try_reload_active_file();
    assert!(reloaded);
}

#[test]
fn modified_buffer_is_protected_from_external_reload() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("protect_test.txt");
    fs::write(&file, "clean version").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_file_in_editor_with_focus(&file, None, true);

    // Simulate user editing buffer in Vim (statusline shows [+])
    if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
        let rows = session.terminal.screen().size().0;
        let msg = format!("\x1b[{};1Hprotect_test.txt [+] 1,1 All", rows);
        session.process_output(msg.as_bytes());
    }

    assert!(app.is_active_file_modified());

    // Modify file externally on disk
    fs::write(&file, "conflict version on disk").unwrap();

    // File changed on disk, but try_reload_active_file must NOT reload over user edits!
    let reloaded = app.try_reload_active_file();
    assert!(!reloaded, "Must not reload over unsaved buffer edits");
}
