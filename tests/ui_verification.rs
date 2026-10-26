#[path = "ui_verification/clicks.rs"]
mod clicks;
#[path = "ui_verification/navigation.rs"]
mod navigation;
#[path = "ui_verification/shortcuts.rs"]
mod shortcuts;

use tempfile::tempdir;
use vimai::app::VimaiApp;

#[test]
fn test_exhaustive_ui_clicks_and_shortcuts() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();

    let mut app = VimaiApp::new(cwd).expect("App initialization should succeed");

    // Section 1: UI Layout and Panel Clicks
    clicks::verify_ui_clicks(&mut app);

    // Section 2: Keyboard Shortcuts
    shortcuts::verify_shortcuts(&mut app, cwd);

    // Section 3: Directional Keyboard Navigation
    navigation::verify_navigation(&mut app);
}
