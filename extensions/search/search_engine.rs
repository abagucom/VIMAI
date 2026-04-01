fn parse_grep_line(line: &str, root: &Path) -> Option<SearchMatch> {
    let first_colon = line.find(':')?;
    let second_colon = line[first_colon + 1..].find(':')? + first_colon + 1;
    
    let path_str = &line[..first_colon];
    let line_str = &line[first_colon + 1..second_colon];
    let preview = line[second_colon + 1..].trim();
    
    let line_num = line_str.parse::<usize>().ok()?;
    
    let path = if path_str.starts_with("./") {
        root.join(&path_str[2..])
    } else if path_str.starts_with("/") {
        PathBuf::from(path_str)
    } else {
        root.join(path_str)
    };
    
    Some(SearchMatch {
        path,
        relative_path: path_str.to_string(),
        line_number: line_num,
        column: 1,
        preview: preview.to_string(),
    })
}


impl SearchState {
    pub fn clear_results(&mut self) {
        self.results.clear();
        self.selected = 0;
        self.scroll = 0;
        self.searched = false;
    }
}

pub fn refresh_search(root: &Path, state: &mut SearchState, config: &SearchConfig) {
    let query = state.query.trim();
    if query.is_empty() {
        state.clear_results();
        return;
    }

    let envs = build_search_envs(
        query,
        &state.replacement,
        state.case_sensitive,
        state.whole_word,
        &config.flags,
    );

    let output = execute_pipeline_with_env(&config.commands.search, None, &envs, Some(root));
    state.results.clear();
    if let Ok(output_str) = output {
        for line in output_str.lines() {
             if let Some(m) = parse_grep_line(line, root) {
                 state.results.push(m);
             }
        }
    }
    state.selected = state.selected.min(state.results.len().saturating_sub(1));
    state.scroll = 0;
    state.searched = true;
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

fn build_search_flags(
    case_sensitive: bool,
    whole_word: bool,
    flags: &SearchFlagsConfig,
) -> String {
    let mut values = Vec::new();

    if !case_sensitive && !flags.case_insensitive.is_empty() {
        values.push(flags.case_insensitive.clone());
    }
    if whole_word && !flags.whole_word.is_empty() {
        values.push(flags.whole_word.clone());
    }

    values.join(" ")
}

fn build_search_envs(
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
    flags: &SearchFlagsConfig,
) -> HashMap<String, String> {
    let mut envs = HashMap::new();
    envs.insert("QUERY".to_string(), query.to_string());
    envs.insert("REPLACEMENT".to_string(), replacement.to_string());
    envs.insert(
        "FLAGS".to_string(),
        build_search_flags(case_sensitive, whole_word, flags),
    );
    envs
}
