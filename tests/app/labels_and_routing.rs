use std::collections::HashMap;
use tempfile::tempdir;
use vimai::app::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::config::Config;

#[test]
fn new_creates_app_with_default_state() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.panes.is_empty());
    assert_eq!(app.focused, "sidebar");
}

#[test]
fn builtin_plugin_ids_returns_all_expected_ids() {
    assert_eq!(
        VimaiApp::builtin_plugin_ids(),
        vec!["explorer", "search", "file_search", "git", "aicoder", "layout", "command_palette"]
    );
}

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

#[test]
fn resolve_initial_sidebar_view_returns_saved_view() {
    let saved = Some("git".to_string());
    assert_eq!(
        VimaiApp::resolve_initial_sidebar_view("nvim", "explorer", saved.as_deref()),
        "git"
    );
}

#[test]
fn resolve_initial_sidebar_view_defaults_to_explorer() {
    assert_eq!(VimaiApp::resolve_initial_sidebar_view("nvim", "explorer", None), "explorer");
}

#[test]
fn resolve_open_target_pane_id_returns_first_non_active() {
    let panes = vec![PRIMARY_PANE_ID, SECONDARY_PANE_ID];
    assert_eq!(VimaiApp::resolve_open_target_pane_id(&panes, SECONDARY_PANE_ID), PRIMARY_PANE_ID);
}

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

#[test]
fn resolve_relative_focus_target_next() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    assert_eq!(
        VimaiApp::resolve_relative_focus_target(&targets, "sidebar", 1),
        PRIMARY_PANE_ID.to_string()
    );
}

#[test]
fn resolve_relative_focus_target_previous() {
    let targets = VimaiApp::build_focus_targets(&[PRIMARY_PANE_ID, SECONDARY_PANE_ID]);
    assert_eq!(
        VimaiApp::resolve_relative_focus_target(&targets, "sidebar", -1),
        "sidebarNav".to_string()
    );
}

#[test]
fn build_sidebar_panel_label_active() {
    assert_eq!(VimaiApp::build_sidebar_panel_label("nav", true), " * NAV ");
}

#[test]
fn build_sidebar_panel_label_inactive() {
    assert_eq!(VimaiApp::build_sidebar_panel_label("explorer", false), "   EXPLORER ");
}

#[test]
fn build_nav_sidebar_label_active_explorer() {
    assert_eq!(VimaiApp::build_nav_sidebar_label("explorer", true), " * NAV-EXPLORER ");
}

#[test]
fn build_nav_sidebar_label_inactive_search() {
    assert_eq!(VimaiApp::build_nav_sidebar_label("search", false), "   NAV-SEARCH ");
}

#[test]
fn build_nav_sidebar_label_aicoder_active_and_inactive() {
    assert_eq!(VimaiApp::build_nav_sidebar_label("aicoder", true), " * NAV-AICoder: ");
    assert_eq!(VimaiApp::build_nav_sidebar_label("aicoder", false), "   NAV-AICoder: ");
}

#[test]
fn build_nav_sidebar_label_empty_view() {
    assert_eq!(VimaiApp::build_nav_sidebar_label("", true), " * NAV ");
}

#[test]
fn build_pane_label_primary_unfocused() {
    assert_eq!(VimaiApp::build_pane_label(PRIMARY_PANE_ID, false), "   EDITOR ");
}

#[test]
fn build_pane_label_primary_focused() {
    assert_eq!(VimaiApp::build_pane_label(PRIMARY_PANE_ID, true), " * EDITOR ");
}

#[test]
fn build_pane_label_secondary_unfocused() {
    assert_eq!(VimaiApp::build_pane_label(SECONDARY_PANE_ID, false), "   TERMINAL ");
}

#[test]
fn build_pane_label_generic_pane() {
    assert_eq!(VimaiApp::build_pane_label(5, false), "   PANE 5 ");
    assert_eq!(VimaiApp::build_pane_label(5, true), " * PANE 5 ");
}

#[test]
fn resolve_sidebar_nav_icon_known_ids() {
    assert!(!VimaiApp::resolve_sidebar_nav_icon("explorer").is_empty());
    assert!(!VimaiApp::resolve_sidebar_nav_icon("git").is_empty());
    assert_eq!(VimaiApp::resolve_sidebar_nav_icon("aicoder"), "✦");
}

#[test]
fn build_sidebar_navigation_lines_non_empty() {
    let ids: Vec<String> = VimaiApp::builtin_plugin_ids().into_iter().map(|s| s.to_string()).collect();
    assert!(!VimaiApp::build_sidebar_navigation_lines(&ids, "explorer", 40).is_empty());
}

#[test]
fn build_shortcut_help_lines_non_empty() {
    let cfg = Config::default();
    assert!(!VimaiApp::build_shortcut_help_lines(&cfg).is_empty());
}

#[test]
fn build_status_bar_content_non_empty() {
    let cfg = Config::default();
    let content = VimaiApp::build_status_bar_content(&cfg);
    assert!(!content.is_empty());
    assert!(content.contains("Close alt+w"));
    assert!(!content.contains("Base "));
    assert!(!content.contains("base+"));
}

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
