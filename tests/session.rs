/// Integration tests for src/session.rs
/// Covers: PaneSession (new, write_bytes, resize, process_output, kill),
///         SessionManager (new, default).
///
/// Note: PaneSession::new spawns a real PTY process, so these tests require
/// a POSIX environment with `sh` or `bash` available.
use vimai::session::{PaneSession, SessionManager, DEFAULT_COLS, DEFAULT_ROWS};

// ──── DEFAULT_ROWS / DEFAULT_COLS ─────────────────────────────────────────────

#[test]
fn default_rows_is_24() {
    assert_eq!(DEFAULT_ROWS, 24);
}

#[test]
fn default_cols_is_80() {
    assert_eq!(DEFAULT_COLS, 80);
}

// ──── SessionManager::new / Default ──────────────────────────────────────────

#[test]
fn session_manager_new_creates_channel() {
    let mgr = SessionManager::new();
    // Channel should start empty – try_recv returns an error (empty)
    assert!(mgr.output_rx.try_recv().is_err());
}

#[test]
fn session_manager_default_is_equivalent_to_new() {
    let mgr: SessionManager = Default::default();
    assert!(mgr.output_rx.try_recv().is_err());
}

#[test]
fn session_manager_sender_and_receiver_are_connected() {
    use vimai::session::PaneOutput;
    let mgr = SessionManager::new();
    mgr.output_tx
        .send(PaneOutput {
            pane_id: 99,
            bytes: b"hello".to_vec(),
        })
        .unwrap();
    let msg = mgr.output_rx.recv().unwrap();
    assert_eq!(msg.pane_id, 99);
    assert_eq!(msg.bytes, b"hello");
}


// ──── PaneSession::new ────────────────────────────────────────────────────────

/// Helper: create a PaneSession running `sh` in the given dir.
fn make_session(dir: &std::path::Path) -> (PaneSession, vimai::session::SessionManager) {
    let mgr = SessionManager::new();
    let session = PaneSession::new(1, "sh", dir, &[], mgr.output_tx.clone())
        .expect("PaneSession::new should succeed with 'sh'");
    (session, mgr)
}

#[test]
fn pane_session_new_succeeds() {
    let dir = tempfile::tempdir().unwrap();
    let mgr = SessionManager::new();
    let result = PaneSession::new(42, "sh", dir.path(), &[], mgr.output_tx.clone());
    assert!(result.is_ok(), "PaneSession::new should return Ok");
    let session = result.unwrap();
    assert_eq!(session.pane_id, 42);
    assert_eq!(session.launch_command, "sh");
    assert_eq!(session.cursor_x, 0);
    assert_eq!(session.cursor_y, 0);
}

#[test]
fn pane_session_new_with_env_vars() {
    let dir = tempfile::tempdir().unwrap();
    let mgr = SessionManager::new();
    let envs = vec![("MY_VAR".to_string(), "42".to_string())];
    let result = PaneSession::new(1, "sh", dir.path(), &envs, mgr.output_tx.clone());
    assert!(result.is_ok());
}

#[test]
fn pane_session_new_falls_back_when_command_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let mgr = SessionManager::new();
    // An unknown program should trigger the bash/sh fallback.
    let result = PaneSession::new(5, "nonexistent_program_xyz", dir.path(), &[], mgr.output_tx);
    assert!(result.is_ok(), "fallback to sh/bash should succeed");
}

// ──── PaneSession::write_bytes ────────────────────────────────────────────────

#[test]
fn pane_session_write_bytes_does_not_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    // Writing a newline to the shell should not fail.
    let result = session.write_bytes(b"\n");
    assert!(result.is_ok(), "write_bytes should return Ok");
}

#[test]
fn pane_session_write_bytes_multiple_calls() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    assert!(session.write_bytes(b"echo hello\n").is_ok());
    assert!(session.write_bytes(b"echo world\n").is_ok());
}

// ──── PaneSession::resize ─────────────────────────────────────────────────────

#[test]
fn pane_session_resize_does_not_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    let result = session.resize(30, 120);
    assert!(result.is_ok(), "resize should return Ok");
}

#[test]
fn pane_session_resize_clamps_zero_to_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    // Passing 0 rows / cols must not panic (clamped to 1 inside resize).
    let result = session.resize(0, 0);
    assert!(result.is_ok());
}

#[test]
fn pane_session_resize_large_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    assert!(session.resize(200, 500).is_ok());
}

// ──── PaneSession::process_output ────────────────────────────────────────────

#[test]
fn pane_session_process_output_updates_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    // Feed a VT100 sequence that moves the cursor to row 2, col 5.
    // ESC[3;6H — 1-based, so row=3, col=6 → internal 0-based: row=2, col=5
    session.process_output(b"\x1b[3;6H");
    assert_eq!(session.cursor_y, 2);
    assert_eq!(session.cursor_x, 5);
}

#[test]
fn pane_session_process_output_plain_text_does_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    // Feeding plain ASCII should be accepted without panic.
    session.process_output(b"hello world\n");
}

#[test]
fn pane_session_process_output_empty_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    session.process_output(b"");
    // Cursor stays at initial position
    assert_eq!(session.cursor_x, 0);
    assert_eq!(session.cursor_y, 0);
}

// ──── PaneSession::kill ───────────────────────────────────────────────────────

#[test]
fn pane_session_kill_returns_ok() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    let result = session.kill();
    assert!(result.is_ok(), "kill should return Ok");
}

#[test]
fn pane_session_kill_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _mgr) = make_session(dir.path());
    assert!(session.kill().is_ok());
    // A second kill on an already-dead child should still return Ok
    // (the implementation silently ignores the error from child.kill()).
    assert!(session.kill().is_ok());
}
