use std::fs;
use tempfile::tempdir;
use vimai::plugins::file_search::FileSearchPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn file_search_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = FileSearchPlugin::new(dir.path());
    assert_eq!(plugin.id(), "file_search");
}

#[test]
fn file_search_finds_all_files_initially() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("app.rs"), "fn main() {}").unwrap();
    fs::write(path.join("lib.rs"), "pub mod app;").unwrap();

    let plugin = FileSearchPlugin::new(path);
    assert_eq!(plugin.matched_files.len(), 2);
}

#[test]
fn file_search_filters_by_query() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("app.rs"), "fn main() {}").unwrap();
    fs::write(path.join("lib.rs"), "pub mod app;").unwrap();

    let mut plugin = FileSearchPlugin::new(path);
    plugin.query = "app".to_string();
    plugin.refresh_files();
    assert_eq!(plugin.matched_files.len(), 1);
    assert!(plugin.matched_files[0].ends_with("app.rs"));
}

#[test]
fn file_search_empty_query_shows_all() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("alpha.rs"), "").unwrap();
    fs::write(path.join("beta.rs"), "").unwrap();
    fs::write(path.join("gamma.rs"), "").unwrap();

    let mut plugin = FileSearchPlugin::new(path);
    plugin.query = String::new();
    plugin.refresh_files();
    assert_eq!(plugin.matched_files.len(), 3);
}

#[test]
fn file_search_no_match_returns_empty() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("main.rs"), "").unwrap();

    let mut plugin = FileSearchPlugin::new(path);
    plugin.query = "zzz".to_string();
    plugin.refresh_files();
    assert!(plugin.matched_files.is_empty());
}

#[test]
fn file_search_render_lines_non_empty() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("foo.rs"), "").unwrap();

    let plugin = FileSearchPlugin::new(path);
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
}

#[test]
fn file_search_finds_files() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("app.rs"), "fn main() {}").unwrap();
    fs::write(path.join("lib.rs"), "pub mod app;").unwrap();

    let mut plugin = FileSearchPlugin::new(path);
    assert_eq!(plugin.matched_files.len(), 2);

    plugin.query = "app".to_string();
    plugin.refresh_files();
    assert_eq!(plugin.matched_files.len(), 1);
    assert!(plugin.matched_files[0].ends_with("app.rs"));
}

