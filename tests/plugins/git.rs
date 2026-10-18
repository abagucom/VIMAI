use tempfile::tempdir;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn git_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    assert_eq!(plugin.id(), "git");
}

#[test]
fn git_plugin_renders_with_branch_info() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Branch:")));
}

#[test]
fn git_plugin_renders_action_buttons() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("[Stage All]")));
    assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
    assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
}

#[test]
fn git_plugin_renders_non_empty_for_any_dir() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(20);
    // Even without a git repo, it should show something
    assert!(!lines.is_empty());
}

