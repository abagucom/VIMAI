use ratatui::layout::Rect;
use std::collections::HashMap;
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::config::Config;
use vimai::layout::SplitDirection;
use vimai::plugins::SidebarCommand;

// ──── VimaiApp::new ───────────────────────────────────────────────────────────

#[test]
fn new_creates_app_with_default_state() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.panes.is_empty());
    assert_eq!(app.focused, "sidebar");
}

// ──── builtin_plugin_ids ──────────────────────────────────────────────────────

#[test]
fn builtin_plugin_ids_returns_all_expected_ids() {
    assert_eq!(
        VimaiApp::builtin_plugin_ids(),
        vec![
            "explorer",
            "search",
            "file_search",
            "git",
            "aicoder",
            "layout",
            "command_palette",
        ]
    );
}

// ──── resolve_startup_commands ────────────────────────────────────────────────

#[test]
fn resolve_startup_commands_uses_persisted_over_defaults() {
    let mut map = HashMap::new();
    map.insert(PRIMARY_PANE_ID, "hx".to_string());
    map.insert(SECONDARY_PANE_ID, "git status".to_string());
    let (p, s) = VimaiApp::resolve_startup_commands("nvim", "htop", &map);
    assert_eq!(p, "hx");
    assert_eq!(s, "git status");
}

#[test]
fn resolve_startup_commands_falls_back_to_defaults() {
    let map = HashMap::new();
    let (p, s) = VimaiApp::resolve_startup_commands("nvim", "htop", &map);
    assert_eq!(p, "nvim");
    assert_eq!(s, "htop");
}

// ──── resolve_initial_sidebar_view ───────────────────────────────────────────

#[test]
fn resolve_initial_sidebar_view_returns_saved_view() {
    let saved = Some("git".to_string());
    let view = VimaiApp::resolve_initial_sidebar_view("nvim", "explorer", saved.as_deref());
    assert_eq!(view, "git");
}

#[test]
fn resolve_initial_sidebar_view_defaults_to_explorer() {
    let view = VimaiApp::resolve_initial_sidebar_view("nvim", "explorer", None);
    assert_eq!(view, "explorer");
}

// ──── resolve_open_target_pane_id ────────────────────────────────────────────

#[test]
fn resolve_open_target_pane_id_returns_first_non_active() {
    let panes = vec![PRIMARY_PANE_ID, SECONDARY_PANE_ID];
    let target = VimaiApp::resolve_open_target_pane_id(&panes, SECONDARY_PANE_ID);
    assert_eq!(target, PRIMARY_PANE_ID);
}

// ──── build_focus_targets ─────────────────────────────────────────────────────

#[test]
fn build_focus_targets_includes_all_panes() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    assert_eq!(
        targets,
        vec![
            "sidebarNav".to_string(),
            "sidebar".to_string(),
            PRIMARY_PANE_ID.to_string(),
            SECONDARY_PANE_ID.to_string()
        ]
    );
}

// ──── resolve_relative_focus_target ──────────────────────────────────────────

#[test]
fn resolve_relative_focus_target_next() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    let next = VimaiApp::resolve_relative_focus_target(&targets, "sidebar", 1);
    assert_eq!(next, PRIMARY_PANE_ID.to_string());
}

#[test]
fn resolve_relative_focus_target_previous() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    let prev = VimaiApp::resolve_relative_focus_target(&targets, "sidebar", -1);
    assert_eq!(prev, "sidebarNav".to_string());
}

// ──── build_sidebar_panel_label ───────────────────────────────────────────────

#[test]
fn build_sidebar_panel_label_active() {
    assert_eq!(VimaiApp::build_sidebar_panel_label("nav", true), " * NAV ");
}

#[test]
fn build_sidebar_panel_label_inactive() {
    assert_eq!(
        VimaiApp::build_sidebar_panel_label("explorer", false),
        "   EXPLORER "
    );
}

// ──── build_nav_sidebar_label ─────────────────────────────────────────────────

#[test]
fn build_nav_sidebar_label_active_explorer() {
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("explorer", true),
        " * NAV-EXPLORER "
    );
}

#[test]
fn build_nav_sidebar_label_inactive_search() {
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("search", false),
        "   NAV-SEARCH "
    );
}

#[test]
fn build_nav_sidebar_label_aicoder_active_and_inactive() {
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("aicoder", true),
        " * NAV-AICoder: "
    );
    assert_eq!(
        VimaiApp::build_nav_sidebar_label("aicoder", false),
        "   NAV-AICoder: "
    );
}

#[test]
fn build_nav_sidebar_label_empty_view() {
    assert_eq!(VimaiApp::build_nav_sidebar_label("", true), " * NAV ");
}

// ──── build_pane_label ────────────────────────────────────────────────────────

#[test]
fn build_pane_label_primary_unfocused() {
    assert_eq!(
        VimaiApp::build_pane_label(PRIMARY_PANE_ID, false),
        "   EDITOR "
    );
}

#[test]
fn build_pane_label_primary_focused() {
    assert_eq!(
        VimaiApp::build_pane_label(PRIMARY_PANE_ID, true),
        " * EDITOR "
    );
}

#[test]
fn build_pane_label_secondary_unfocused() {
    assert_eq!(
        VimaiApp::build_pane_label(SECONDARY_PANE_ID, false),
        "   TERMINAL "
    );
}

#[test]
fn build_pane_label_generic_pane() {
    assert_eq!(VimaiApp::build_pane_label(5, false), "   PANE 5 ");
    assert_eq!(VimaiApp::build_pane_label(5, true), " * PANE 5 ");
}

// ──── resolve_sidebar_nav_icon ────────────────────────────────────────────────

#[test]
fn resolve_sidebar_nav_icon_known_ids() {
    let icon = VimaiApp::resolve_sidebar_nav_icon("explorer");
    assert!(!icon.is_empty());
    let icon2 = VimaiApp::resolve_sidebar_nav_icon("git");
    assert!(!icon2.is_empty());
    let icon3 = VimaiApp::resolve_sidebar_nav_icon("aicoder");
    assert_eq!(icon3, "✦");
}

// ──── build_sidebar_navigation_lines ─────────────────────────────────────────

#[test]
fn build_sidebar_navigation_lines_non_empty() {
    let ids: Vec<String> = VimaiApp::builtin_plugin_ids()
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    let lines = VimaiApp::build_sidebar_navigation_lines(&ids, "explorer", 40);
    assert!(!lines.is_empty());
}

// ──── build_shortcut_help_lines ───────────────────────────────────────────────

#[test]
fn build_shortcut_help_lines_non_empty() {
    let cfg = Config::default();
    let lines = VimaiApp::build_shortcut_help_lines(&cfg);
    assert!(!lines.is_empty());
}

// ──── build_status_bar_content ────────────────────────────────────────────────

#[test]
fn build_status_bar_content_non_empty() {
    let cfg = Config::default();
    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(!content.is_empty());
    assert!(content.contains("Close alt+w"));
    assert!(!content.contains("Base "));
    assert!(!content.contains("base+"));
}

// ──── layout_height ───────────────────────────────────────────────────────────

#[test]
fn layout_height_subtracts_status_bar() {
    let h = VimaiApp::layout_height(24);
    assert!(h < 24);
}

// ──── compute_body_layout ─────────────────────────────────────────────────────

#[test]
fn compute_body_layout_proportions() {
    let area = Rect::new(0, 0, 100, 40);
    let (icons, nav, panes) = VimaiApp::compute_body_layout(area);
    assert_eq!(icons.width, 20);
    assert_eq!(icons.height, 3);
    assert_eq!(icons.y, 0);
    assert_eq!(nav.width, 20);
    assert_eq!(nav.height, 37);
    assert_eq!(nav.y, 3);
    assert_eq!(panes.width, 80);
}

#[test]
fn compute_body_layout_with_custom_width() {
    let area = Rect::new(0, 0, 100, 40);
    let (icons, nav, panes) = VimaiApp::compute_body_layout_with_width(area, 30);
    assert_eq!(icons.width, 30);
    assert_eq!(icons.height, 3);
    assert_eq!(icons.y, 0);
    assert_eq!(nav.width, 30);
    assert_eq!(nav.height, 37);
    assert_eq!(nav.y, 3);
    assert_eq!(panes.width, 70);
}

// ──── panes: get_active_pane_id ───────────────────────────────────────────────

#[test]
fn get_active_pane_id_returns_focused_pane() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = PRIMARY_PANE_ID.to_string();
    assert_eq!(app.get_active_pane_id(), PRIMARY_PANE_ID);
}

// ──── focus_next_pane / focus_previous_pane ───────────────────────────────────

#[test]
fn focus_next_and_previous_pane() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = "sidebarNav".to_string();
    app.focus_next_pane();
    assert_eq!(app.focused, "sidebar");
    app.focus_previous_pane();
    assert_eq!(app.focused, "sidebarNav");
}

// ──── focus_target ────────────────────────────────────────────────────────────

#[test]
fn focus_target_sets_focused() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focus_target("sidebarNav");
    assert_eq!(app.focused, "sidebarNav");
}

// ──── save_workspace_state ────────────────────────────────────────────────────

#[test]
fn save_workspace_state_creates_state_file() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.save_workspace_state().unwrap();
    assert!(dir.path().join(".vimai-state.json").exists());
}

// ──── split_active_pane ───────────────────────────────────────────────────────

#[test]
fn split_active_pane_vertical_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.split_active_pane(SplitDirection::Vertical);
    assert_eq!(app.panes.len(), initial + 1);
}

#[test]
fn split_active_pane_horizontal_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.split_active_pane(SplitDirection::Horizontal);
    assert_eq!(app.panes.len(), initial + 1);
}

// ──── add_new_tab ─────────────────────────────────────────────────────────────

#[test]
fn add_new_tab_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.add_new_tab();
    assert_eq!(app.panes.len(), initial + 1);
}

// ──── close_focused_pane ─────────────────────────────────────────────────────

#[test]
fn close_focused_pane_decreases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    let initial = app.panes.len();
    app.close_focused_pane();
    assert_eq!(app.panes.len(), initial - 1);
}

// ──── reset_layout ────────────────────────────────────────────────────────────

#[test]
fn reset_layout_restores_two_default_panes() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.split_active_pane(SplitDirection::Vertical);
    app.split_active_pane(SplitDirection::Horizontal);
    app.reset_layout();
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert!(app.panes.contains_key(&SECONDARY_PANE_ID));
}

// ──── remove_folder_from_workspace ───────────────────────────────────────────

#[test]
fn remove_folder_from_workspace_prevents_removing_last_root() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.workspace_roots.len(), 1);
    app.remove_folder_from_workspace(None);
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace must contain at least one folder")
    );
}

#[test]
fn remove_folder_from_workspace_removes_second_root() {
    let dir = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let new_roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
    app.workspace_roots = new_roots.clone();
    app.sidebar_host.notify_roots_changed(&new_roots);
    app.remove_folder_from_workspace(Some(dir2.path()));
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_ref().unwrap().starts_with("Removed '"));
}

// ──── apply_sidebar_command ───────────────────────────────────────────────────

#[test]
fn apply_sidebar_command_open_folder_in_new_window_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenFolderInNewWindow(None));
    assert!(app.open_folder_popup.is_visible);
}

#[test]
fn apply_sidebar_command_rename_file_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFile(None));
    assert!(app.rename_popup.is_visible);
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn apply_sidebar_command_rename_folder_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFolder(None));
    assert!(app.rename_popup.is_visible);
    assert!(app.rename_popup.is_dir);
}

// ──── editor functions ────────────────────────────────────────────────────────

#[test]
fn open_file_in_editor_sets_editing_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
    let file_path = dir.path().join("test.txt");
    app.open_file_in_editor(&file_path, None);
    assert!(app.is_editing_file());
    assert_eq!(app.active_file, Some(file_path));
}

#[test]
fn new_file_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.new_file_in_editor();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn save_file_as_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let save_target = dir.path().join("my_new_file.txt");
    app.save_file_as_in_editor(&save_target);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn is_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
}

#[test]
fn set_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_editing_file(true);
    assert!(app.is_editing_file());
    app.set_editing_file(false);
    assert!(!app.is_editing_file());
}

#[test]
fn is_terminal_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_terminal_editing_file());
}

#[test]
fn set_terminal_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_terminal_editing_file(true);
    assert!(app.is_terminal_editing_file());
    app.set_terminal_editing_file(false);
    assert!(!app.is_terminal_editing_file());
}

// ──── popups: folder popup ────────────────────────────────────────────────────

#[test]
fn show_and_close_open_file_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_file_popup.is_visible);
    app.show_open_file_popup();
    assert!(app.open_file_popup.is_visible);
    app.close_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
}

#[test]
fn scan_file_suggestions_returns_files() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test_file.txt");
    std::fs::write(&file, "hello").unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    let suggestions = app.scan_file_suggestions();
    assert!(suggestions.iter().any(|p| p == &file));
}

#[test]
fn confirm_open_file_popup_opens_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("doc.rs");
    std::fs::write(&file, "// doc").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_file_popup();
    app.open_file_popup.input = file.to_string_lossy().to_string();
    app.confirm_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
    assert_eq!(app.active_file, Some(file));
}

#[test]
fn show_and_close_open_folder_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_folder_popup.is_visible);
    app.show_open_folder_popup();
    assert!(app.open_folder_popup.is_visible);
    app.close_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn scan_folder_suggestions_returns_dirs() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    std::fs::create_dir(&sub).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    let suggestions = app.scan_folder_suggestions();
    assert!(suggestions.iter().any(|p| p == &sub));
}

#[test]
fn confirm_open_folder_popup_closes_and_sets_status() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    app.confirm_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn open_folder_in_new_window_sets_status_message() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_in_new_window(dir.path());
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

// ──── popups: rename popup ────────────────────────────────────────────────────

#[test]
fn show_rename_popup_for_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old_name.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path.clone()), Some(false));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_name.txt");
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn show_rename_popup_for_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path.clone()), Some(true));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_folder");
    assert!(app.rename_popup.is_dir);
}

#[test]
fn close_rename_popup_hides_popup() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("file.txt");
    std::fs::write(&file_path, "").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path), Some(false));
    assert!(app.rename_popup.is_visible);
    app.close_rename_popup();
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path.clone()), Some(false));
    app.rename_popup.input = "new.txt".to_string();
    app.confirm_rename_popup();
    assert!(!file_path.exists());
    assert!(dir.path().join("new.txt").exists());
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path.clone()), Some(true));
    app.rename_popup.input = "new_folder".to_string();
    app.confirm_rename_popup();
    assert!(!folder_path.exists());
    assert!(dir.path().join("new_folder").is_dir());
    assert!(!app.rename_popup.is_visible);
}

// ──── default focused state ───────────────────────────────────────────────────

#[test]
fn default_focused_pane_is_nav_aicoder() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.focused, "sidebar");
    assert_eq!(app.sidebar_host.get_active_view_id(), "aicoder");
}

#[test]
fn default_view_with_workspace_vimai_toml_is_aicoder() {
    let app = VimaiApp::new(std::path::Path::new(".")).unwrap();
    assert_eq!(app.sidebar_host.get_active_view_id(), "aicoder");
}

// ──── Pane IDs & Incremental creation ────────────────────────────────────────

#[test]
fn pane_ids_are_ordered_from_zero_incrementally() {
    use vimai::app::{ICONS_PANE_ID, NAV_PANE_ID};

    assert_eq!(ICONS_PANE_ID, 0);
    assert_eq!(NAV_PANE_ID, 1);
    assert_eq!(PRIMARY_PANE_ID, 2);
    assert_eq!(SECONDARY_PANE_ID, 3);

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.next_pane_id, 4);

    // Initial panes are 2 (editor) and 3 (terminal)
    assert!(app.panes.contains_key(&2));
    assert!(app.panes.contains_key(&3));

    // Splitting active pane creates pane 4
    app.focused = "2".to_string();
    app.split_active_pane(vimai::layout::SplitDirection::Vertical);
    assert!(app.panes.contains_key(&4));
    assert_eq!(app.next_pane_id, 5);

    // Splitting again creates pane 5
    app.split_active_pane(vimai::layout::SplitDirection::Horizontal);
    assert!(app.panes.contains_key(&5));
    assert_eq!(app.next_pane_id, 6);

    // Adding a new tab creates pane 6
    app.add_new_tab();
    assert!(app.panes.contains_key(&6));
    assert_eq!(app.next_pane_id, 7);
}

#[test]
fn pane_id_by_name_and_name_by_id() {
    use vimai::app::{ICONS_PANE_ID, NAV_PANE_ID};

    assert_eq!(VimaiApp::pane_id_by_name("icons"), Some(ICONS_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("navigation"), Some(ICONS_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("nav-explorer"), Some(NAV_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("editor"), Some(PRIMARY_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("terminal"), Some(SECONDARY_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("pane 4"), Some(4));

    assert_eq!(VimaiApp::pane_name_by_id(0), "icons");
    assert_eq!(VimaiApp::pane_name_by_id(1), "nav-explorer");
    assert_eq!(VimaiApp::pane_name_by_id(2), "editor");
    assert_eq!(VimaiApp::pane_name_by_id(3), "terminal");
    assert_eq!(VimaiApp::pane_name_by_id(4), "pane");
}

#[test]
fn focused_pane_id_maps_all_panes() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.focused = "sidebarNav".to_string();
    assert_eq!(app.get_focused_pane_id(), 0);

    app.focused = "0".to_string();
    assert_eq!(app.get_focused_pane_id(), 0);

    app.focused = "sidebar".to_string();
    assert_eq!(app.get_focused_pane_id(), 1);

    app.focused = "1".to_string();
    assert_eq!(app.get_focused_pane_id(), 1);

    app.focused = "2".to_string();
    assert_eq!(app.get_focused_pane_id(), 2);

    app.focused = "3".to_string();
    assert_eq!(app.get_focused_pane_id(), 3);

    app.focused = "4".to_string();
    assert_eq!(app.get_focused_pane_id(), 4);
}

#[test]
fn tab_bar_line_renders_browser_tabs_and_plus() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab(); // Pane 4 in same tab group as Pane 3

    let line = app.build_tab_bar_line(4, true);
    let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();

    assert!(rendered.contains("1: TERMINAL"));
    assert!(rendered.contains("* 2: PANE 4"));
    assert!(rendered.contains("[+]"));
}

#[test]
fn tab_click_action_detects_tabs_and_plus() {
    use vimai::app::TabClickAction;

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab(); // Pane 4 in same group as Pane 3

    let rect = Rect::new(20, 10, 80, 20);

    // Click on tab 1 (SECONDARY_PANE_ID = 3)
    let action_tab1 = app.find_tab_click_action(4, rect, 25);
    assert_eq!(action_tab1, Some(TabClickAction::SelectTab(SECONDARY_PANE_ID)));

    // Click on tab 2 (PANE 4)
    let action_tab2 = app.find_tab_click_action(4, rect, 40);
    assert_eq!(action_tab2, Some(TabClickAction::SelectTab(4)));

    // Click on [+] button
    let action_plus = app.find_tab_click_action(4, rect, 50);
    assert_eq!(action_plus, Some(TabClickAction::NewTab(4)));
}

#[test]
fn cycle_focused_tab_navigates_between_sibling_tabs() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab(); // Now pane 4 is active and focused

    assert_eq!(app.focused, "4");

    // Cycle forward wraps back to pane 3
    app.cycle_focused_tab(true);
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Cycle forward again goes to pane 4
    app.cycle_focused_tab(true);
    assert_eq!(app.focused, "4");

    // Cycle backward goes to pane 3
    app.cycle_focused_tab(false);
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn close_focused_pane_focuses_sibling_tab() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    app.add_new_tab(); // Pane 4 added to same group as Pane 3
    assert_eq!(app.focused, "4");

    app.close_focused_pane();
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
}

#[test]
fn status_bar_includes_new_tab_and_reset_layout_with_alt_prefix() {
    let mut cfg = Config::default();
    cfg.shortcuts.base_shortcut = "alt".to_string();

    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(content.contains("New Tab alt+t"), "Expected New Tab alt+t in status bar");
    assert!(content.contains("Reset Layout alt+r"), "Expected Reset Layout alt+r in status bar");
    assert!(!content.contains("Base "), "Expected Base removed from status bar");
    assert!(!content.contains("base+"), "Expected no base+ prefix in status bar");

    // Even if base_shortcut is set to ctrl, status bar uses alt+
    cfg.shortcuts.base_shortcut = "ctrl".to_string();
    let content_forced = VimaiApp::build_status_bar_content(&cfg);
    assert!(content_forced.contains("New Tab alt+t"));
    assert!(!content_forced.contains("Base ctrl"));
    assert!(!content_forced.contains("ctrl+"));
}

#[test]
fn app_command_palette_create_and_delete_operations() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Create folder via command palette command
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::CreateFolder);
    assert!(dir.path().join("test-1").is_dir(), "test-1 folder should exist");

    // Create another folder
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::CreateFolder);
    assert!(dir.path().join("test-2").is_dir(), "test-2 folder should exist");

    // Create file via command palette command
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::CreateFile);
    assert!(dir.path().join("test-1.txt").is_file(), "test-1.txt file should exist");

    // Create another file
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::CreateFile);
    assert!(dir.path().join("test-2.txt").is_file(), "test-2.txt file should exist");

    // Delete selected file via command palette command
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::DeleteSelected);
    assert!(!dir.path().join("test-2.txt").exists(), "test-2.txt should have been deleted");
}

#[test]
fn test_sidebar_scroll_and_set_scroll() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // With max_scroll = 50
    let max_scroll = 50;
    assert_eq!(app.sidebar_scroll_offset, 0);

    // Scroll down by 3
    app.scroll_sidebar(3, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 3);

    // Scroll down by 10
    app.scroll_sidebar(10, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 13);

    // Scroll up by 5
    app.scroll_sidebar(-5, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 8);

    // Scroll up beyond 0
    app.scroll_sidebar(-20, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 0);

    // Scroll down beyond max_scroll
    app.scroll_sidebar(100, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 50);

    // Set scroll directly
    app.set_sidebar_scroll(25, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 25);

    // Set scroll clamped to max_scroll
    app.set_sidebar_scroll(999, max_scroll);
    assert_eq!(app.sidebar_scroll_offset, 50);

    // If max_scroll is 0
    app.scroll_sidebar(5, 0);
    assert_eq!(app.sidebar_scroll_offset, 0);
}

#[test]
fn test_sidebar_scrollbar_dragging_flag() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    assert!(!app.sidebar_scrollbar_dragging);
    app.sidebar_scrollbar_dragging = true;
    assert!(app.sidebar_scrollbar_dragging);
    app.sidebar_scrollbar_dragging = false;
    assert!(!app.sidebar_scrollbar_dragging);
}

#[test]
fn test_sidebar_max_scroll_calculation() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.sidebar_host.activate_view("aicoder");

    let total = app.get_sidebar_total_lines(40);
    assert!(total > 0);

    let max_scroll_large = app.get_sidebar_max_scroll(40, total + 10);
    assert_eq!(max_scroll_large, 0);

    let inner_height = 5;
    if total > inner_height {
        let max_scroll = app.get_sidebar_max_scroll(40, inner_height);
        assert_eq!(max_scroll, total - inner_height);
    }
}

#[test]
fn test_default_split_ratio_decreases_terminal_height_by_5_percent() {
    use vimai::layout::DEFAULT_SPLIT_RATIO;
    assert!((DEFAULT_SPLIT_RATIO - 0.60).abs() < 1e-4);

    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    if let vimai::layout::LayoutNode::Split { ratio, .. } = app.layout {
        assert!((ratio - 0.60).abs() < 1e-4);
    } else {
        panic!("Expected Split layout node");
    }

    let panes_area = Rect::new(0, 0, 100, 40);
    let mut rects = Vec::new();
    vimai::layout::compute_layout_rects(&app.layout, panes_area, &mut rects);
    assert_eq!(rects.len(), 2);
    // Primary pane (Editor, top) takes 60% of height (24 rows)
    // Secondary pane (Terminal, bottom) takes 40% of height (16 rows)
    let (_, editor_rect) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID).unwrap();
    let (_, term_rect) = rects.iter().find(|(id, _)| *id == SECONDARY_PANE_ID).unwrap();
    assert_eq!(editor_rect.height, 24);
    assert_eq!(term_rect.height, 16);
}

#[test]
fn test_toggle_pane_expand_shortcuts_and_layout() {
    use crossterm::event::{KeyCode, KeyModifiers};
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Initial state: neither pane nor sidebar expanded/collapsed
    assert_eq!(app.maximized_pane, None);
    assert!(!app.sidebar_collapsed);

    // 2. Expand focused Editor pane (Alt+z)
    app.focused = PRIMARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(PRIMARY_PANE_ID));
    assert!(app.status_message.as_ref().unwrap().contains("Expanded"));

    // Check tab bar contains [EXPANDED] badge
    let tab_line = app.build_tab_bar_line(PRIMARY_PANE_ID, true);
    let tab_text: String = tab_line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(tab_text.contains("[EXPANDED]"));

    // Pressing Alt+z again restores layout
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, None);
    assert!(app.status_message.as_ref().unwrap().contains("Restored"));

    // 3. Expand Terminal pane (Alt+z)
    app.focused = SECONDARY_PANE_ID.to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(SECONDARY_PANE_ID));

    // Resetting layout clears maximized state
    app.reset_layout();
    assert_eq!(app.maximized_pane, None);
    assert!(!app.sidebar_collapsed);

    // 4. Collapse and expand Sidebar
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.sidebar_collapsed);
    assert_eq!(app.status_message.as_deref(), Some("Sidebar Collapsed"));

    let body = Rect::new(0, 0, 100, 40);
    let (icons_area, nav_area, panes_area) = app.compute_current_body_layout(body);
    assert_eq!(icons_area.width, 0);
    assert_eq!(nav_area.width, 0);
    assert_eq!(panes_area.width, 100);

    // Toggle again restores sidebar
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.sidebar_collapsed);
    assert_eq!(app.status_message.as_deref(), Some("Sidebar Expanded"));
    let (icons_area2, _, panes_area2) = app.compute_current_body_layout(body);
    assert_eq!(icons_area2.width, 20);
    assert_eq!(panes_area2.width, 80);
}

#[test]
fn test_status_bar_and_shortcuts_include_pane_expand() {
    let cfg = Config::default();
    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(content.contains("Expand/Collapse alt+z"), "Status bar should contain Expand/Collapse alt+z: {}", content);

    let help_lines = VimaiApp::build_shortcut_help_lines(&cfg);
    assert!(help_lines.iter().any(|line| line.contains("toggle expand/collapse pane")));
}

#[test]
fn test_status_bar_always_shows_shortcuts_even_when_status_message_set() {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.status_message = Some("Collapsed Editor/Terminal Pane 3 (Restored Layout)".to_string());

    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut status_bar_line = String::new();
    let status_row = 39; // last row
    for x in 0..140 {
        status_bar_line.push_str(buffer[(x, status_row)].symbol());
    }

    assert!(status_bar_line.contains("File Search alt+e"), "Status bar must show shortcuts: {}", status_bar_line);
    assert!(status_bar_line.contains("Split alt+v,h"), "Status bar must show shortcuts: {}", status_bar_line);
    assert!(status_bar_line.contains("Expand/Collapse alt+z"), "Status bar must show shortcuts: {}", status_bar_line);
    assert!(!status_bar_line.contains("Base "), "Status bar must not show Base: {}", status_bar_line);
    assert!(!status_bar_line.contains("base+"), "Status bar must not show base+: {}", status_bar_line);
    assert!(!status_bar_line.contains("Collapsed Editor/Terminal Pane 3"), "Status bar must not be overridden by status_message");
}
