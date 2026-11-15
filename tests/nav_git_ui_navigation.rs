use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn test_nav_git_ui_arrow_keys_navigation_and_clamping() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = GitPlugin::new(root);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow navigates through Git actions 0..5 ───────────────────────
    // Index 0: Stage All
    // Index 1: Unstage All
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));

    // Index 2: Commit...
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(2));

    // Index 3: Checkout...
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(3));

    // Index 4: New Branch...
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(4));

    // Index 5: Push
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(5));

    // ── 2. Up Arrow navigates back up ─────────────────────────────────────────
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(4));

    for _ in 0..10 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(0), "Up arrow clamps at 0");
}

#[test]
fn test_nav_git_ui_enter_triggers_modes_and_visual_prompts() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = GitPlugin::new(root);

    // ── 1. Enter on Commit action opens commit mode ───────────────────────────
    plugin.selected = 2;
    assert!(!plugin.commit_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.commit_mode, "Enter on Commit action must enter commit mode");

    let lines = plugin.render_lines(60);
    assert!(lines.join("\n").contains("Commit Msg:"), "Commit mode must render input prompt");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.commit_mode, "Esc must exit commit mode");

    // ── 2. Enter on New Branch action opens branch creation mode ──────────────
    plugin.selected = 4;
    assert!(!plugin.checkout_new_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.checkout_new_mode, "Enter on New Branch must enter checkout_new_mode");

    let branch_lines = plugin.render_lines(60);
    assert!(branch_lines.join("\n").contains("New Branch:"), "New branch mode must render prompt");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_new_mode, "Esc must exit checkout_new_mode");

    // ── 3. Enter on Checkout action opens checkout existing mode ──────────────
    plugin.selected = 3;
    assert!(!plugin.checkout_existing_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.checkout_existing_mode, "Enter on Checkout must enter checkout_existing_mode");

    let checkout_lines = plugin.render_lines(60);
    assert!(checkout_lines.join("\n").contains("Checkout Branch:"), "Checkout mode must render checkout branch prompt");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_existing_mode, "Esc must exit checkout_existing_mode");
}
