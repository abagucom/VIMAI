use rayon::prelude::*;

const SEARCH_SKIPPED_DIRECTORIES: [&str; 3] = [".git", "target", "node_modules"];

impl SearchState {
    pub fn clear_results(&mut self) {
        self.results.clear();
        self.selected = 0;
        self.scroll = 0;
        self.searched = false;
    }
}

fn collect_search_matches(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let regex = match build_search_regex(trimmed, case_sensitive, whole_word) {
        Ok(regex) => regex,
        Err(_) => return Vec::new(),
    };

    let mut matches = collect_search_files(root)
        .par_iter()
        .map(|path| search_file_for_matches(root, path, &regex))
        .reduce(Vec::new, |mut combined, mut next| {
            combined.append(&mut next);
            combined
        });

    matches.sort_by(|left, right| {
        left.relative_path
            .cmp(&right.relative_path)
            .then(left.line_number.cmp(&right.line_number))
            .then(left.column.cmp(&right.column))
    });
    matches.truncate(SEARCH_MAX_RESULTS);
    matches
}

pub fn refresh_search(root: &Path, state: &mut SearchState, _config: &SearchConfig) {
    let trimmed = state.query.trim();
    if trimmed.is_empty() {
        state.clear_results();
        return;
    }

    state.results = collect_search_matches(root, trimmed, state.case_sensitive, state.whole_word);
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
}

#[cfg(test)]
fn parse_grep_line(line: &str, root: &Path) -> Option<SearchMatch> {
    let mut parts = line.splitn(4, ':');
    let raw_path = parts.next()?;
    let line_number = parts.next()?.parse().ok()?;
    let third = parts.next()?;
    let (column, preview) = match parts.next() {
        Some(preview) => (third.parse().ok()?, preview),
        None => (1, third),
    };

    let path = if Path::new(raw_path).is_absolute() {
        PathBuf::from(raw_path)
    } else {
        root.join(raw_path)
    };
    let relative_path = path
        .strip_prefix(root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));

    Some(SearchMatch {
        path,
        relative_path,
        line_number,
        column,
        preview: preview.to_string(),
    })
}

#[cfg(test)]
fn build_search_flags(
    case_sensitive: bool,
    whole_word: bool,
    flags: &SearchFlagsConfig,
) -> String {
    let mut enabled_flags = Vec::new();
    if !case_sensitive && !flags.case_insensitive.is_empty() {
        enabled_flags.push(flags.case_insensitive.as_str());
    }
    if whole_word && !flags.whole_word.is_empty() {
        enabled_flags.push(flags.whole_word.as_str());
    }
    enabled_flags.join(" ")
}

#[cfg(test)]
fn build_search_envs(
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
    flags: &SearchFlagsConfig,
) -> std::collections::HashMap<String, String> {
    std::collections::HashMap::from([
        ("QUERY".to_string(), query.to_string()),
        ("REPLACEMENT".to_string(), replacement.to_string()),
        (
            "FLAGS".to_string(),
            build_search_flags(case_sensitive, whole_word, flags),
        ),
    ])
}

pub fn build_search_lines_with_focus(
    state: &SearchState,
    focus: Option<usize>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    
    let whole = format!("Whole word: {}", if state.whole_word { "ON" } else { "off" });
    if focus == Some(0) {
        lines.push(Line::from(vec![Span::styled(
            whole,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(whole));
    }

    let case = format!("Case sensitive: {}", if state.case_sensitive { "ON" } else { "off" });
    if focus == Some(1) {
        lines.push(Line::from(vec![Span::styled(
            case,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(case));
    }

    let preserve = format!("Preserve case: {}", if state.preserve_case { "ON" } else { "off" });
    if focus == Some(2) {
        lines.push(Line::from(vec![Span::styled(
            preserve,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::REVERSED),
        )]));
    } else {
        lines.push(Line::from(preserve));
    }

    lines.push(Line::from(format!("{SEARCH_PROMPT_PREFIX}{}_", state.query)));
    lines.push(Line::from("[Replace] [Replace all]"));
    lines.push(Line::from(format!("replace: {}", state.replacement)));

    if state.query.trim().is_empty() {
        return lines;
    }

    if state.results.is_empty() {
        lines.push(Line::from(format!("No results for '{}'.", state.query.trim())));
        return lines;
    }

    lines.push(Line::from(format!("{} results", state.results.len())));
    for (index, result) in state.results.iter().enumerate() {
        let marker = if index == state.selected { ">" } else { " " };
        lines.push(build_search_result_line(marker, result, state.query.trim()));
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

fn build_search_result_line(marker: &str, result: &SearchMatch, query: &str) -> Line<'static> {
    let mut spans = vec![
        Span::raw(format!("{marker} ")),
        Span::raw(format!(
            "{}:{}:{} | ",
            result.relative_path, result.line_number, result.column
        )),
    ];
    spans.extend(highlight_query_matches(&result.preview, query));
    Line::from(spans)
}

fn highlight_query_matches(preview: &str, query: &str) -> Vec<Span<'static>> {
    if query.is_empty() {
        return vec![Span::raw(preview.to_string())];
    }

    let (preview_chars, original_starts, original_ends) = lowercase_char_mapping(preview);
    let query_chars: Vec<char> = query.to_lowercase().chars().collect();
    let mut spans = Vec::new();
    let mut current_lower_index = 0usize;
    let mut current_original_index = 0usize;

    while current_lower_index + query_chars.len() <= preview_chars.len() {
        let mut found = None;
        for i in current_lower_index..=preview_chars.len().saturating_sub(query_chars.len()) {
            if preview_chars[i..i + query_chars.len()] == query_chars[..] {
                found = Some(i);
                break;
            }
        }
        let match_start = match found {
            Some(i) => i,
            None => break,
        };
        let match_end = match_start + query_chars.len();
        let original_match_start = original_starts[match_start];
        let original_match_end = original_ends[match_end.saturating_sub(1)];

        if original_match_start > current_original_index {
            spans.push(Span::raw(
                preview[current_original_index..original_match_start].to_string(),
            ));
        }

        spans.push(Span::styled(
            preview[original_match_start..original_match_end].to_string(),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ));
        current_lower_index = match_end;
        current_original_index = original_match_end;
    }

    if current_original_index < preview.len() {
        spans.push(Span::raw(preview[current_original_index..].to_string()));
    }

    if spans.is_empty() {
        spans.push(Span::raw(preview.to_string()));
    }

    spans
}

fn lowercase_char_mapping(value: &str) -> (Vec<char>, Vec<usize>, Vec<usize>) {
    let mut lowered_chars = Vec::new();
    let mut original_starts = Vec::new();
    let mut original_ends = Vec::new();

    for (start, character) in value.char_indices() {
        let end = start + character.len_utf8();
        let lowered_character = character.to_lowercase().to_string();
        for ch in lowered_character.chars() {
            lowered_chars.push(ch);
            original_starts.push(start);
            original_ends.push(end);
        }
    }

    (lowered_chars, original_starts, original_ends)
}

fn search_selection_at_position(
    inner: Rect,
    scroll: usize,
    result_count: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    if !contains_point(inner, column, row) {
        return None;
    }

    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    search_selection_from_line(line_index, result_count)
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    crate::input::is_plain_text_input(modifiers)
}

fn build_search_regex(
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> Result<regex::Regex, regex::Error> {
    let pattern = if whole_word {
        format!(r"\b(?:{})\b", query)
    } else {
        query.to_string()
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
}

fn collect_search_files(root: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|entry| !should_skip_search_entry(entry))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .collect()
}

fn should_skip_search_entry(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && SEARCH_SKIPPED_DIRECTORIES
            .iter()
            .any(|name| entry.file_name() == std::ffi::OsStr::new(name))
}

fn search_file_for_matches(root: &Path, path: &Path, regex: &regex::Regex) -> Vec<SearchMatch> {
    let Ok(metadata) = std::fs::metadata(path) else {
        return Vec::new();
    };
    if metadata.len() > SEARCH_MAX_FILE_BYTES {
        return Vec::new();
    }

    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    if bytes.contains(&0) {
        return Vec::new();
    }

    let content = String::from_utf8_lossy(&bytes);
    let relative_path = path
        .strip_prefix(root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));

    content
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let capture = regex.find(line)?;
            Some(SearchMatch {
                path: path.to_path_buf(),
                relative_path: relative_path.clone(),
                line_number: index + 1,
                column: line[..capture.start()].chars().count() + 1,
                preview: line.trim().to_string(),
            })
        })
        .take(SEARCH_MAX_RESULTS)
        .collect()
}

pub fn replace_search_matches(
    paths: &[PathBuf],
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> Result<usize, String> {
    let regex = build_search_regex(query, case_sensitive, whole_word).map_err(|error| error.to_string())?;
    let results = paths
        .par_iter()
        .map(|path| replace_search_matches_in_file(path, &regex, replacement))
        .collect::<Vec<Result<usize, String>>>();

    let mut replaced_files = 0usize;
    for result in results {
        replaced_files += result?;
    }
    Ok(replaced_files)
}

fn replace_search_matches_in_file(
    path: &Path,
    regex: &regex::Regex,
    replacement: &str,
) -> Result<usize, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.contains(&0) {
        return Ok(0);
    }
    let original = String::from_utf8_lossy(&bytes).to_string();
    let updated = regex.replace_all(&original, replacement).to_string();
    if updated == original {
        return Ok(0);
    }
    std::fs::write(path, updated).map_err(|error| error.to_string())?;
    Ok(1)
}
