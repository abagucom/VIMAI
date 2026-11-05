use std::fs;
use tempfile::tempdir;
use vimai::plugins::search::SearchPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn search_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = SearchPlugin::new(dir.path());
    assert_eq!(plugin.id(), "search");
}

#[test]
fn search_plugin_executes_search_and_finds_results() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("example.txt");
    fs::write(&file, "first line\nneedle in haystack\nthird line\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "needle".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 1);
    assert_eq!(plugin.results[0].line_number, 2);
    assert!(plugin.results[0].line_text.contains("needle in haystack"));
}

#[test]
fn search_plugin_no_results_for_missing_term() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("data.txt");
    fs::write(&file, "hello world\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "zzzzz".to_string();
    plugin.execute_search();

    assert!(plugin.results.is_empty());
}

#[test]
fn search_plugin_multiple_matches() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("code.rs");
    fs::write(&file, "fn foo() {}\nfn foo_bar() {}\nfn baz() {}\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "foo".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 2);
}

#[test]
fn search_plugin_render_lines_non_empty_after_search() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("test.txt");
    fs::write(&file, "found\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "found".to_string();
    plugin.execute_search();

    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
}

#[test]
fn search_plugin_renders_full_meaning_flags_and_toggles() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use vimai::config::Config;

    let dir = tempdir().unwrap();
    let mut plugin = SearchPlugin::new(dir.path());
    let cfg = Config::default();

    let lines = plugin.render_lines(50);
    assert!(lines.iter().any(|l| l.contains("[Case-Insensitive: ON]")));
    assert!(lines.iter().any(|l| l.contains("[Whole Word: OFF]")));

    // Toggle case-insensitive with Alt+C
    plugin.handle_key(KeyCode::Char('c'), KeyModifiers::ALT, &cfg);
    assert!(!plugin.case_insensitive);
    let lines2 = plugin.render_lines(50);
    assert!(lines2.iter().any(|l| l.contains("[Case-Insensitive: OFF]")));

    // Toggle whole word with Alt+W
    plugin.handle_key(KeyCode::Char('w'), KeyModifiers::ALT, &cfg);
    assert!(plugin.whole_word);
    let lines3 = plugin.render_lines(50);
    assert!(lines3.iter().any(|l| l.contains("[Whole Word: ON]")));

    // Toggle by click on row 2
    plugin.handle_click_at(2, 5, &cfg); // click case-insensitive flag
    assert!(plugin.case_insensitive);
    plugin.handle_click_at(2, 30, &cfg); // click whole-word flag
    assert!(!plugin.whole_word);
}

