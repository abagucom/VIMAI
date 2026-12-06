use tempfile::tempdir;
use vimai::app::VimaiApp;
use vimai::session::PaneOutput;

fn make_app() -> (VimaiApp, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    (app, dir)
}

#[test]
fn poll_sessions_does_not_panic_when_channel_is_empty() {
    let (mut app, _dir) = make_app();
    app.poll_sessions();
}

#[test]
fn poll_sessions_processes_output_for_known_pane() {
    let (mut app, _dir) = make_app();
    let pane_id = *app.panes.keys().next().expect("app should have at least one pane");
    while app.session_manager.output_rx.try_recv().is_ok() {}
    app.session_manager
        .output_tx
        .send(PaneOutput {
            pane_id,
            bytes: b"hello\n".to_vec(),
        })
        .expect("send should succeed");
    assert!(app.poll_sessions());
}

#[test]
fn poll_sessions_ignores_output_for_unknown_pane() {
    let (mut app, _dir) = make_app();
    app.session_manager
        .output_tx
        .send(PaneOutput {
            pane_id: 9999,
            bytes: b"ghost\n".to_vec(),
        })
        .unwrap();
    app.poll_sessions();
}

#[test]
fn poll_sessions_drains_multiple_messages() {
    let (mut app, _dir) = make_app();
    let pane_id = *app.panes.keys().next().unwrap();
    while app.session_manager.output_rx.try_recv().is_ok() {}
    for i in 0..5u8 {
        app.session_manager
            .output_tx
            .send(PaneOutput {
                pane_id,
                bytes: vec![b'a' + i],
            })
            .unwrap();
    }
    assert!(app.poll_sessions());
}

#[test]
fn poll_sessions_called_multiple_times_does_not_panic() {
    let (mut app, _dir) = make_app();
    app.poll_sessions();
    app.poll_sessions();
    app.poll_sessions();
}
