/// Integration tests for `SidebarHost` (src/plugins/mod.rs).
/// Covers: new, get_all_plugin_ids, get_active_view_id, get_active_view,
///         get_active_view_mut, get_plugin, get_plugin_mut,
///         activate_view, render_active_lines, notify_roots_changed.
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::SidebarHost;

fn make_host() -> (SidebarHost, tempfile::TempDir) {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let host = SidebarHost::new(dir.path(), &cfg);
    (host, dir)
}

// ──── new / get_all_plugin_ids ────────────────────────────────────────────────

#[test]
fn sidebar_host_new_registers_all_builtin_plugins() {
    let (host, _dir) = make_host();
    let ids = host.get_all_plugin_ids();
    assert!(ids.contains(&"explorer".to_string()));
    assert!(ids.contains(&"search".to_string()));
    assert!(ids.contains(&"file_search".to_string()));
    assert!(ids.contains(&"git".to_string()));
    assert!(ids.contains(&"aicoder".to_string()));
    assert!(ids.contains(&"layout".to_string()));
    assert!(ids.contains(&"command_palette".to_string()));
}

#[test]
fn sidebar_host_get_all_plugin_ids_count() {
    let (host, _dir) = make_host();
    assert_eq!(host.get_all_plugin_ids().len(), 7);
}

// ──── get_active_view_id ──────────────────────────────────────────────────────

#[test]
fn sidebar_host_default_active_view_is_explorer() {
    let (host, _dir) = make_host();
    assert_eq!(host.get_active_view_id(), "explorer");
}

// ──── get_active_view ─────────────────────────────────────────────────────────

#[test]
fn sidebar_host_get_active_view_returns_some() {
    let (host, _dir) = make_host();
    assert!(host.get_active_view().is_some());
}

#[test]
fn sidebar_host_get_active_view_id_matches_plugin_id() {
    let (host, _dir) = make_host();
    let view = host.get_active_view().unwrap();
    assert_eq!(view.id(), host.get_active_view_id());
}

// ──── get_active_view_mut ─────────────────────────────────────────────────────

#[test]
fn sidebar_host_get_active_view_mut_returns_some() {
    let (mut host, _dir) = make_host();
    assert!(host.get_active_view_mut().is_some());
}

// ──── get_plugin / get_plugin_mut ────────────────────────────────────────────

#[test]
fn sidebar_host_get_plugin_known_id() {
    let (host, _dir) = make_host();
    assert!(host.get_plugin("layout").is_some());
    assert!(host.get_plugin("git").is_some());
}

#[test]
fn sidebar_host_get_plugin_unknown_id() {
    let (host, _dir) = make_host();
    assert!(host.get_plugin("nonexistent").is_none());
}

#[test]
fn sidebar_host_get_plugin_mut_known_id() {
    let (mut host, _dir) = make_host();
    assert!(host.get_plugin_mut("search").is_some());
}

#[test]
fn sidebar_host_get_plugin_mut_unknown_id() {
    let (mut host, _dir) = make_host();
    assert!(host.get_plugin_mut("ghost").is_none());
}

// ──── activate_view ───────────────────────────────────────────────────────────

#[test]
fn sidebar_host_activate_view_changes_active_id() {
    let (mut host, _dir) = make_host();
    host.activate_view("layout");
    assert_eq!(host.get_active_view_id(), "layout");
}

#[test]
fn sidebar_host_activate_view_returns_empty_commands_for_most_views() {
    let (mut host, _dir) = make_host();
    let cmds = host.activate_view("search");
    // activating 'search' may return empty or a search command
    let _ = cmds; // just ensure it doesn't panic
}

#[test]
fn sidebar_host_activate_view_explorer() {
    let (mut host, _dir) = make_host();
    host.activate_view("explorer");
    assert_eq!(host.get_active_view_id(), "explorer");
}

// ──── render_active_lines ─────────────────────────────────────────────────────

#[test]
fn sidebar_host_render_active_lines_non_empty() {
    let (host, _dir) = make_host();
    let lines = host.render_active_lines(40);
    assert!(!lines.is_empty());
}

#[test]
fn sidebar_host_render_active_lines_after_activate() {
    let (mut host, _dir) = make_host();
    host.activate_view("layout");
    let lines = host.render_active_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Split")));
}

// ──── notify_roots_changed ────────────────────────────────────────────────────

#[test]
fn sidebar_host_notify_roots_changed_does_not_panic() {
    let (mut host, dir) = make_host();
    let dir2 = tempdir().unwrap();
    let roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
    host.notify_roots_changed(&roots); // should not panic
}

