#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result() -> SearchMatch {
        SearchMatch {
            path: PathBuf::from("/tmp/src/main.rs"),
            relative_path: "src/main.rs".to_string(),
            line_number: 12,
            column: 3,
            preview: "fn search_main() {}".to_string(),
        }
    }

    fn sample_config() -> SearchConfig {
        SearchConfig {
            commands: SearchCommandsConfig::default(),
            flags: SearchFlagsConfig {
                case_insensitive: "-i".to_string(),
                whole_word: "-w".to_string(),
            },
        }
    }

    #[test]
    fn parse_grep_line_resolves_relative_and_absolute_paths() {
        let root = Path::new("/workspace");

        let relative = parse_grep_line("src/lib.rs:5:hello", root).expect("relative line");
        assert_eq!(relative.path, root.join("src/lib.rs"));
        assert_eq!(relative.line_number, 5);

        let absolute = parse_grep_line("/tmp/app.rs:9:world", root).expect("absolute line");
        assert_eq!(absolute.path, PathBuf::from("/tmp/app.rs"));
        assert_eq!(absolute.preview, "world");
    }

    #[test]
    fn search_state_clear_results_resets_navigation_state() {
        let mut state = SearchState {
            query: "abc".to_string(),
            results: vec![sample_result()],
            selected: 4,
            scroll: 2,
            searched: true,
            replacement: String::new(),
            whole_word: false,
            case_sensitive: false,
            preserve_case: false,
        };

        state.clear_results();

        assert!(state.results.is_empty());
        assert_eq!(state.selected, 0);
        assert_eq!(state.scroll, 0);
        assert!(!state.searched);
    }

    #[test]
    fn build_search_flags_joins_enabled_flags_only() {
        let flags = SearchFlagsConfig {
            case_insensitive: "-i".to_string(),
            whole_word: "-w".to_string(),
        };

        assert_eq!(build_search_flags(false, true, &flags), "-i -w");
        assert_eq!(build_search_flags(true, false, &flags), "");
    }

    #[test]
    fn build_search_envs_sets_query_replacement_and_flags() {
        let envs = build_search_envs("todo", "done", false, true, &sample_config().flags);
        assert_eq!(envs.get("QUERY").map(String::as_str), Some("todo"));
        assert_eq!(envs.get("REPLACEMENT").map(String::as_str), Some("done"));
        assert_eq!(envs.get("FLAGS").map(String::as_str), Some("-i -w"));
    }

    #[test]
    fn search_selection_from_line_skips_header_rows() {
        assert_eq!(search_selection_from_line(0, 10), None);
        assert_eq!(search_selection_from_line(SEARCH_HEADER_LINES, 10), Some(0));
        assert_eq!(search_selection_from_line(SEARCH_HEADER_LINES + 2, 2), None);
    }

    #[test]
    fn highlight_query_matches_preserves_non_matching_text() {
        let spans = highlight_query_matches("hello search world", "search");
        let combined = spans.iter().map(|span| span.content.as_ref()).collect::<String>();
        assert_eq!(combined, "hello search world");
        assert!(spans.iter().any(|span| span.style.fg == Some(Color::Green)));
    }

    #[test]
    fn lowercase_char_mapping_tracks_source_offsets() {
        let (chars, starts, ends) = lowercase_char_mapping("Aß");
        assert_eq!(chars, vec!['a', 'ß']);
        assert_eq!(starts, vec![0, 1]);
        assert_eq!(ends, vec![1, 3]);
    }

    #[test]
    fn search_selection_at_position_uses_scroll_offset() {
        let inner = Rect::new(0, 0, 80, 20);
        let selected = search_selection_at_position(
            inner,
            SEARCH_HEADER_LINES,
            10,
            0,
            0,
        );
        assert_eq!(selected, Some(0));
        assert_eq!(search_selection_at_position(inner, 0, 1, 0, 0), None);
    }

    #[test]
    fn build_search_lines_with_focus_marks_selected_toggle() {
        let mut state = SearchState {
            query: "search".to_string(),
            results: vec![sample_result()],
            selected: 0,
            scroll: 0,
            searched: true,
            replacement: "replace".to_string(),
            whole_word: true,
            case_sensitive: false,
            preserve_case: false,
        };

        let lines = build_search_lines_with_focus(&state, Some(0));
        assert!(lines[0].spans.iter().any(|span| span.style.add_modifier.contains(Modifier::REVERSED)));
        assert!(lines.iter().any(|line| line.to_string().contains("src/main.rs:12:3")));

        state.results.clear();
        let no_results = build_search_lines_with_focus(&state, Some(3));
        assert!(no_results.iter().any(|line| line.to_string().contains("No results")));
    }

    #[test]
    fn search_sidebar_command_label_and_open_selected_result_use_query_and_selection() {
        let mut sidebar = SearchSidebar {
            cwd: PathBuf::from("/tmp"),
            state: SearchState {
                query: "todo".to_string(),
                results: vec![sample_result()],
                selected: 0,
                scroll: 0,
                searched: true,
                replacement: String::new(),
                whole_word: false,
                case_sensitive: false,
                preserve_case: false,
            },
            focus: 3,
            config: sample_config(),
        };

        assert_eq!(sidebar.command_label(), "search todo");
        let commands = sidebar.open_selected_result();
        assert!(matches!(
            commands.first(),
            Some(SidebarCommand::OpenFile {
                path,
                line_number: Some(12),
                focus: true,
                add_to_open_editors: true,
            }) if path.ends_with("main.rs")
        ));
    }

    #[test]
    fn search_sidebar_escape_clears_query_or_activates_explorer() {
        let config = crate::config::Config::default();
        let mut sidebar = SearchSidebar::new(Path::new("/tmp"), None, sample_config());

        sidebar.state.query = "todo".to_string();
        sidebar.state.results.push(sample_result());
        let commands = sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(matches!(commands.as_slice(), [SidebarCommand::ClearStatus]));
        assert!(sidebar.state.query.is_empty());
        assert!(sidebar.state.results.is_empty());

        let commands = sidebar.handle_key(KeyCode::Esc, KeyModifiers::NONE, &config);
        assert!(matches!(
            commands.as_slice(),
            [SidebarCommand::ActivateView(id)] if id == EXPLORER_SIDEBAR_EXTENSION_ID
        ));
    }

    #[test]
    fn search_sidebar_persist_state_round_trips() {
        let mut config = sample_config();
        config.commands.search.clear();

        let mut sidebar = SearchSidebar::new(Path::new("/tmp"), None, config.clone());
        sidebar.state.query = "query".to_string();
        sidebar.state.replacement = "replacement".to_string();
        sidebar.state.whole_word = true;
        sidebar.state.case_sensitive = true;
        sidebar.state.preserve_case = true;

        let state = sidebar.persist_state().expect("state should serialize");

        let mut restored = SearchSidebar::new(Path::new("/tmp"), None, config);
        restored.restore_state(Path::new("/tmp"), Some(&state));
        assert_eq!(restored.state.query, "query");
        assert_eq!(restored.state.replacement, "replacement");
        assert!(restored.state.whole_word);
        assert!(restored.state.case_sensitive);
        assert!(restored.state.preserve_case);
    }

    #[test]
    fn refresh_search_clears_results_for_blank_query() {
        let mut state = SearchState {
            query: "   ".to_string(),
            results: vec![sample_result()],
            selected: 1,
            scroll: 2,
            searched: true,
            replacement: String::new(),
            whole_word: false,
            case_sensitive: false,
            preserve_case: false,
        };

        refresh_search(Path::new("/tmp"), &mut state, &sample_config());

        assert!(state.results.is_empty());
        assert_eq!(state.selected, 0);
        assert_eq!(state.scroll, 0);
        assert!(!state.searched);
    }
}

