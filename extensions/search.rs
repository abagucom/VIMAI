use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub const SEARCH_MAX_RESULTS: usize = 300;
pub const SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const SEARCH_HEADER_LINES: usize = 2;
pub const SEARCH_EXCLUDED_DIR_NAMES: [&str; 2] = [".git", "target"];
pub const SEARCH_PROMPT_PREFIX: &str = "search: ";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SidebarView {
    #[default]
    Explorer,
    Search,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub relative_path: String,
    pub line_number: usize,
    pub column: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub query: String,
    pub results: Vec<SearchMatch>,
    pub selected: usize,
    pub scroll: usize,
    pub searched: bool,
}

impl SearchState {
    pub fn clear_results(&mut self) {
        self.results.clear();
        self.selected = 0;
        self.scroll = 0;
        self.searched = false;
    }
}

pub fn refresh_search(root: &Path, state: &mut SearchState) {
    let query = state.query.trim().to_string();
    if query.is_empty() {
        state.clear_results();
        return;
    }

    state.results = search_workspace(root, &query, SEARCH_MAX_RESULTS);
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
}

pub fn search_workspace(root: &Path, query: &str, max_results: usize) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() || max_results == 0 {
        return Vec::new();
    }

    let needle = trimmed.to_lowercase();
    let mut results = Vec::new();
    visit_directory(root, root, &needle, max_results, &mut results);
    results
}

pub fn build_search_lines(state: &SearchState) -> Vec<String> {
    let mut lines = vec![format!("{SEARCH_PROMPT_PREFIX}{}_", state.query)];
    if state.query.trim().is_empty() {
        lines.push("Type to search workspace".to_string());
        return lines;
    }

    if state.results.is_empty() {
        lines.push(format!("0 results for '{}'", state.query.trim()));
        return lines;
    }

    lines.push(format!("{} results", state.results.len()));
    for (index, result) in state.results.iter().enumerate() {
        let marker = if index == state.selected { ">" } else { " " };
        lines.push(format!(
            "{marker} {}:{}:{} | {}",
            result.relative_path, result.line_number, result.column, result.preview
        ));
    }
    lines
}

pub fn search_selection_from_line(line_index: usize, result_count: usize) -> Option<usize> {
    if line_index < SEARCH_HEADER_LINES {
        return None;
    }

    let result_index = line_index.saturating_sub(SEARCH_HEADER_LINES);
    (result_index < result_count).then_some(result_index)
}

fn visit_directory(
    root: &Path,
    current: &Path,
    needle: &str,
    max_results: usize,
    results: &mut Vec<SearchMatch>,
) {
    if results.len() >= max_results {
        return;
    }

    let Ok(entries) = fs::read_dir(current) else {
        return;
    };

    let mut paths = entries
        .filter_map(|entry| entry.ok().map(|value| value.path()))
        .collect::<Vec<PathBuf>>();
    paths.sort();

    for path in paths {
        if results.len() >= max_results {
            return;
        }

        if path.is_dir() {
            let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if should_skip_directory(name) {
                continue;
            }
            visit_directory(root, &path, needle, max_results, results);
            continue;
        }

        visit_file(root, &path, needle, max_results, results);
    }
}

fn should_skip_directory(name: &str) -> bool {
    SEARCH_EXCLUDED_DIR_NAMES.contains(&name)
}

fn visit_file(
    root: &Path,
    path: &Path,
    needle: &str,
    max_results: usize,
    results: &mut Vec<SearchMatch>,
) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.len() > SEARCH_MAX_FILE_BYTES {
        return;
    }

    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let relative_path = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string();

    for (line_index, line) in content.lines().enumerate() {
        if results.len() >= max_results {
            return;
        }

        let lowered = line.to_lowercase();
        let Some(column) = lowered.find(needle) else {
            continue;
        };

        let preview = line.trim();
        results.push(SearchMatch {
            path: path.to_path_buf(),
            relative_path: relative_path.clone(),
            line_number: line_index + 1,
            column: column + 1,
            preview: preview.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn create_test_dir(prefix: &str) -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let dir = std::env::current_dir()
            .expect("current dir should be available")
            .join("target")
            .join(format!("{prefix}-{now}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    #[test]
    fn search_workspace_finds_case_insensitive_line_matches() {
        let root = create_test_dir("search-workspace");
        fs::write(root.join("main.rs"), "fn HelloWorld() {}\nlet value = 1;\n")
            .expect("fixture should be written");

        let results = search_workspace(&root, "hello", SEARCH_MAX_RESULTS);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].relative_path, "main.rs");
        assert_eq!(results[0].line_number, 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn search_workspace_skips_target_directory() {
        let root = create_test_dir("search-target-skip");
        let target_dir = root.join("target");
        fs::create_dir_all(&target_dir).expect("target dir should be created");
        fs::write(target_dir.join("ignored.txt"), "match me")
            .expect("ignored fixture should be written");

        let results = search_workspace(&root, "match", SEARCH_MAX_RESULTS);

        assert!(results.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_search_lines_shows_prompt_and_results() {
        let mut state = SearchState {
            query: "app".to_string(),
            results: vec![SearchMatch {
                path: PathBuf::from("src/app.rs"),
                relative_path: "src/app.rs".to_string(),
                line_number: 10,
                column: 4,
                preview: "pub struct App {".to_string(),
            }],
            selected: 0,
            scroll: 0,
            searched: true,
        };

        let lines = build_search_lines(&state);
        assert_eq!(lines[0], "search: app_");
        assert!(lines[1].contains("1 results"));
        assert!(lines[2].contains("src/app.rs:10:4"));

        state.query.clear();
        let empty_lines = build_search_lines(&state);
        assert_eq!(empty_lines[1], "Type to search workspace");
    }

    #[test]
    fn search_selection_from_line_skips_header_lines() {
        assert_eq!(search_selection_from_line(0, 10), None);
        assert_eq!(search_selection_from_line(1, 10), None);
        assert_eq!(search_selection_from_line(2, 10), Some(0));
        assert_eq!(search_selection_from_line(4, 2), None);
    }
}
