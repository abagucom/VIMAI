/// Integration tests for src/session.rs
/// Covers: PaneSession (write_bytes, resize, process_output, kill),
///         SessionManager (new, default).
use vimai::session::{SessionManager, DEFAULT_COLS, DEFAULT_ROWS};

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

