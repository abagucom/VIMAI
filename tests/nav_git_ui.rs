use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::SidebarPlugin;

/// Helper: make test terminal and render full app into a string.
fn render_app_to_string(app: &mut VimaiApp, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn test_nav_git_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("git");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-GIT
    assert!(rendered.contains("NAV-GIT"), "Must render NAV-GIT header");

    // 2. Verify Action buttons are rendered
    assert!(rendered.contains("Stage All"), "Must render Stage All action");
    assert!(rendered.contains("Commit"), "Must render Commit action");
    assert!(rendered.contains("Checkout"), "Must render Checkout action");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("git").unwrap();
    assert_eq!(plugin.id(), "git");
    assert_eq!(plugin.label(), "git");
    assert_eq!(plugin.icon(), "🌿");
}

#[test]
fn test_nav_git_ui_arrow_keys_and_enter_navigation() {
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

    // ── 3. Enter on Commit action opens commit mode ───────────────────────────
    plugin.selected = 2;
    assert!(!plugin.commit_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.commit_mode, "Enter on Commit action must enter commit mode");

    // Verify rendered output in commit mode
    let lines = plugin.render_lines(60);
    let full = lines.join("\n");
    assert!(full.contains("Commit Msg:"), "Commit mode must render input prompt");

    // Cancel commit mode with Esc
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.commit_mode, "Esc must exit commit mode");

    // ── 4. Enter on New Branch action opens branch creation mode ──────────────
    plugin.selected = 4;
    assert!(!plugin.checkout_new_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.checkout_new_mode, "Enter on New Branch must enter checkout_new_mode");

    let branch_lines = plugin.render_lines(60);
    assert!(branch_lines.join("\n").contains("New Branch:"), "New branch mode must render prompt");

    // Cancel with Esc
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_new_mode, "Esc must exit checkout_new_mode");

    // ── 5. Enter on Checkout action opens checkout existing mode ──────────────
    plugin.selected = 3;
    assert!(!plugin.checkout_existing_mode);
    plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(plugin.checkout_existing_mode, "Enter on Checkout must enter checkout_existing_mode");

    let checkout_lines = plugin.render_lines(60);
    assert!(checkout_lines.join("\n").contains("Checkout Branch:"), "Checkout mode must render checkout branch prompt");

    // Cancel with Esc
    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_existing_mode, "Esc must exit checkout_existing_mode");
}

#[test]
fn test_nav_git_ui_shortcuts_typing_and_cursor_clicks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = GitPlugin::new(root);

    // ── 1. Commit Mode Typing, Backspace, and Enter ───────────────────────────
    plugin.commit_mode = true;
    plugin.commit_message.clear();

    for ch in "feat: add ui tests".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.commit_message, "feat: add ui tests");

    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.commit_message, "feat: add ui test");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.commit_mode);
    assert!(plugin.commit_message.is_empty());

    // ── 2. New Branch Mode Typing and Esc ─────────────────────────────────────
    plugin.checkout_new_mode = true;
    plugin.new_branch_input.clear();

    for ch in "feature/fast-search".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.new_branch_input, "feature/fast-search");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_new_mode);
    assert!(plugin.new_branch_input.is_empty());

    // ── 3. Cursor Click on Stage All button (row 2) ───────────────────────────
    // Row 0: Git Status
    // Row 1: ──────────
    // Row 2: [+] Stage All
    let click_stage = plugin.handle_click(2, &cfg);
    assert!(click_stage.is_empty());
    assert_eq!(plugin.selected, 0);

    // ── 4. Cursor Click on Commit button (row 4) ──────────────────────────────
    let _ = plugin.handle_click(4, &cfg);
    assert!(plugin.commit_mode, "Clicking Commit button row must activate commit mode");
    plugin.commit_mode = false;

    // ── 5. Cursor Click on New Branch button (row 6) ──────────────────────────
    let _ = plugin.handle_click(6, &cfg);
    assert!(plugin.checkout_new_mode, "Clicking New Branch row must activate new branch mode");
    plugin.checkout_new_mode = false;
}
