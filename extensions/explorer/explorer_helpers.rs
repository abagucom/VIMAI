use rayon::prelude::*;

fn canonicalize_explorer_path(path: &Path) -> PathBuf {
    if path.exists() {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

fn build_explorer_items(root: &Path, max_items: usize, _config: &ExplorerConfig) -> Vec<ExplorerItem> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut items = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let Ok(file_type) = entry.file_type() else {
                return None;
            };
            Some(ExplorerItem {
                is_dir: file_type.is_dir(),
                name: entry.file_name().to_string_lossy().to_string(),
                path: entry.path(),
            })
        })
        .collect::<Vec<ExplorerItem>>();
    items.sort_by(|left, right| {
        right
            .is_dir
            .cmp(&left.is_dir)
            .then_with(|| left.name.cmp(&right.name))
    });
    items.truncate(max_items);
    items
}

#[cfg(test)]
fn build_explorer_entries(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
) -> Vec<ExplorerEntry> {
    build_explorer_entries_from_cache(
        &build_explorer_base_entries(roots, open_files, max_items, expanded, config),
        roots,
        &BTreeSet::new(),
        false,
        &VecDeque::new(),
    )
}

fn build_explorer_base_entries(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
) -> Vec<ExplorerEntry> {
    let mut entries = Vec::new();

    if !open_files.is_empty() {
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Section {
                label: EXPLORER_OPEN_EDITORS_SECTION_LABEL.to_string(),
            },
        });
        for file in open_files {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| file.display().to_string());
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::OpenEditor {
                    path: file.clone(),
                    name,
                },
            });
        }
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Spacer,
        });
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Section {
                label: EXPLORER_TREE_SECTION_LABEL.to_string(),
            },
        });
    }

    for (i, root) in roots.iter().enumerate() {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root.display().to_string());
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Directory {
                item: ExplorerItem {
                    is_dir: true,
                    name,
                    path: root.clone(),
                },
                depth: 0,
                root_index: i,
            },
        });
        if expanded.contains(root) {
            entries.extend(build_explorer_subtree_entries(
                root,
                1,
                max_items.saturating_add(1),
                expanded,
                config,
                i,
            ));
        }
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::AddRoot { root_index: i },
        });
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::RemoveRoot { root_index: i },
        });
    }
    if roots.is_empty() {
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::AddRoot { root_index: 0 },
        });
    }
    entries
}

fn build_explorer_entries_from_cache(
    cached_entries: &[ExplorerEntry],
    roots: &[PathBuf],
    expanded_git_actions: &BTreeSet<usize>,
    _ai_commit_in_progress: bool,
    _ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
) -> Vec<ExplorerEntry> {
    let mut entries = Vec::new();
    for entry in cached_entries {
        if let ExplorerEntryKind::AddRoot { root_index } = entry.kind {
            if roots.get(root_index).is_some() {
                entries.push(ExplorerEntry {
                    kind: ExplorerEntryKind::GitActionsToggle { root_index },
                });
                if expanded_git_actions.contains(&root_index) {
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::StageAllAndCommit { root_index },
                    });
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::UndoLastCommit { root_index },
                    });
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::UndoLastCommitAndUnstageAll { root_index },
                    });
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::UndoLastCommitHard { root_index },
                    });
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::RevertToLastCommit { root_index },
                    });
                    entries.push(ExplorerEntry {
                        kind: ExplorerEntryKind::FetchAndMergeMainOrMaster { root_index },
                    });
                }
            }
        }
        entries.push(entry.clone());
    }
    entries
}

fn build_explorer_entries_with_commit_ui(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    expanded_git_actions: &BTreeSet<usize>,
    ai_commit_in_progress: bool,
    ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
    config: &ExplorerConfig,
) -> Vec<ExplorerEntry> {
    build_explorer_entries_from_cache(
        &build_explorer_base_entries(
        roots,
        open_files,
        max_items,
        expanded,
        config,
        ),
        roots,
        expanded_git_actions,
        ai_commit_in_progress,
        ai_commit_logs,
    )
}

#[derive(Clone)]
struct ExplorerVisualLine {
    line: Line<'static>,
    entry_index: usize,
}

fn build_explorer_subtree_entries(
    root: &Path,
    depth: usize,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
    root_index: usize,
) -> Vec<ExplorerEntry> {
    let items = build_explorer_items(root, max_items, config);
    items
        .into_par_iter()
        .map(|item| {
            let is_dir = item.is_dir;
            let path = item.path.clone();
            let mut entries = vec![ExplorerEntry {
                kind: if is_dir {
                    ExplorerEntryKind::Directory {
                        item,
                        depth,
                        root_index,
                    }
                } else {
                    ExplorerEntryKind::File {
                        item,
                        depth,
                        root_index,
                    }
                },
            }];
            if is_dir && expanded.contains(&path) {
                entries.extend(build_explorer_subtree_entries(
                    &path,
                    depth + 1,
                    max_items,
                    expanded,
                    config,
                    root_index,
                ));
            }
            entries
        })
        .collect::<Vec<Vec<ExplorerEntry>>>()
        .into_iter()
        .flatten()
        .collect()
}

fn build_explorer_render_lines_from_entries(
    entries: &[ExplorerEntry],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    _ai_commit_in_progress: bool,
    background_action_label: &str,
    spinner_frame: usize,
    _ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
    action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    inner_width: u16,
) -> Vec<Line<'static>> {
    let mut lines = build_explorer_visual_lines_from_entries(
        entries,
        max_items,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        action_scope_root,
        roots,
        inner_width,
    )
    .into_iter()
    .map(|visual_line| visual_line.line)
    .collect::<Vec<Line<'static>>>();
    if entries.len() > max_items {
        lines.push(Line::from(format!("... {} more", entries.len() - max_items)));
    }
    lines
}

fn build_explorer_visual_lines_from_entries(
    entries: &[ExplorerEntry],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    _background_action_label: &str,
    _spinner_frame: usize,
    _action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    _inner_width: u16,
) -> Vec<ExplorerVisualLine> {
    let mut visual_lines = Vec::new();
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        if matches!(entry.kind, ExplorerEntryKind::Spacer) {
            visual_lines.push(ExplorerVisualLine {
                line: Line::from(""),
                entry_index: index,
            });
            continue;
        }

        let selected_marker = if !entries.is_empty() && index == selected {
            "> "
        } else {
            "  "
        };
        match &entry.kind {
            ExplorerEntryKind::Section { label } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(label.clone()),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::OpenEditor { path, name } => {
                let mut spans = vec![Span::raw(selected_marker.to_string())];
                append_explorer_git_status_spans(&mut spans, git_statuses.get(path), "  ");
                spans.push(Span::raw(name.clone()));
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(spans),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::GitActionsToggle { .. } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!("  {EXPLORER_GIT_ACTIONS_TOGGLE_LABEL}")),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::Directory { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                let expand_marker = if expanded.contains(&item.path) {
                    "▼ "
                } else {
                    "▶ "
                };
                let mut spans = vec![
                    Span::raw(selected_marker.to_string()),
                    Span::raw(indent),
                    Span::raw(expand_marker.to_string()),
                ];
                append_explorer_git_status_spans(&mut spans, git_statuses.get(&item.path), "");
                spans.push(Span::raw(format!("{}/", item.name)));
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(spans),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::File { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                let mut spans = vec![Span::raw(selected_marker.to_string()), Span::raw(indent)];
                append_explorer_git_status_spans(&mut spans, git_statuses.get(&item.path), "  ");
                spans.push(Span::raw(item.name.clone()));
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(spans),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::AddRoot { .. } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw("  + (Add Tree)".to_string()),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::RemoveRoot { .. } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw("  - (Remove Tree)".to_string()),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::StageAllAndCommit { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_STAGE_ALL_AND_COMMIT_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::UndoLastCommit { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_UNDO_LAST_COMMIT_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::UndoLastCommitAndUnstageAll { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::UndoLastCommitHard { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_UNDO_LAST_COMMIT_HARD_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::RevertToLastCommit { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_REVERT_TO_LAST_COMMIT_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::FetchAndMergeMainOrMaster { root_index } => {
                visual_lines.push(ExplorerVisualLine {
                    line: Line::from(vec![
                        Span::raw(selected_marker.to_string()),
                        Span::raw(format!(
                            "  {}",
                            build_explorer_scoped_git_action_label(
                                EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL,
                                roots.get(*root_index).map(|path| path.as_path()),
                                roots,
                            )
                        )),
                    ]),
                    entry_index: index,
                });
            }
            ExplorerEntryKind::Spacer => {}
        }
    }
    visual_lines
}

fn explorer_selected_visual_line_range(
    entries: &[ExplorerEntry],
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    background_action_label: &str,
    spinner_frame: usize,
    action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    inner_width: u16,
) -> Option<(usize, usize)> {
    let visual_lines = build_explorer_visual_lines_from_entries(
        entries,
        MAX_EXPLORER_ITEMS,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        action_scope_root,
        roots,
        inner_width,
    );
    let start = visual_lines.iter().position(|line| line.entry_index == selected)?;
    let end = visual_lines
        .iter()
        .rposition(|line| line.entry_index == selected)
        .unwrap_or(start);
    Some((start, end))
}

fn insert_explorer_prompt_lines_below_selected(
    mut lines: Vec<Line<'static>>,
    prompt_lines: Vec<Line<'static>>,
    insertion_index: usize,
) -> Vec<Line<'static>> {
    if prompt_lines.is_empty() {
        return lines;
    }
    let clamped_index = insertion_index.min(lines.len());
    let mut suffix = lines.split_off(clamped_index);
    lines.extend(prompt_lines);
    lines.append(&mut suffix);
    lines
}

fn adjust_explorer_visual_line_index_for_prompt(
    line_index: usize,
    prompt_line_count: usize,
    prompt_insertion_index: usize,
) -> Option<usize> {
    if prompt_line_count == 0 {
        return Some(line_index);
    }
    if line_index < prompt_insertion_index {
        return Some(line_index);
    }
    if line_index < prompt_insertion_index + prompt_line_count {
        return None;
    }
    Some(line_index - prompt_line_count)
}

fn wrap_explorer_text_to_lines(
    text: &str,
    first_width: usize,
    continuation_width: usize,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut remaining = text.to_string();
    let mut width = first_width.max(1);

    while !remaining.is_empty() {
        let wrapped = wrap_explorer_line_once(&remaining, width);
        lines.push(wrapped.0.clone());
        remaining = wrapped.1;
        width = continuation_width.max(1);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

fn wrap_explorer_line_once(text: &str, width: usize) -> (String, String) {
    if width == 0 || text.chars().count() <= width {
        return (text.to_string(), String::new());
    }

    let mut split_byte = 0;
    let mut char_count = 0;
    let mut last_whitespace_byte = None;
    for (byte_index, character) in text.char_indices() {
        if character.is_whitespace() {
            last_whitespace_byte = Some(byte_index + character.len_utf8());
        }
        char_count += 1;
        if char_count == width {
            split_byte = last_whitespace_byte.unwrap_or(byte_index + character.len_utf8());
            break;
        }
    }

    if split_byte == 0 {
        split_byte = text
            .char_indices()
            .nth(width)
            .map(|(index, _)| index)
            .unwrap_or(text.len());
    }

    let head = text[..split_byte].to_string();
    let tail = text[split_byte..].trim_start().to_string();
    (head, tail)
}

fn explorer_visual_start_line_for_selection(
    entries: &[ExplorerEntry],
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    background_action_label: &str,
    spinner_frame: usize,
    action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    inner_width: u16,
) -> usize {
    explorer_selected_visual_line_range(
        entries,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        action_scope_root,
        roots,
        inner_width,
    )
    .map(|(start, _)| start)
    .unwrap_or(selected)
}

fn explorer_visual_end_line_for_selection(
    entries: &[ExplorerEntry],
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    background_action_label: &str,
    spinner_frame: usize,
    action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    inner_width: u16,
) -> usize {
    explorer_selected_visual_line_range(
        entries,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        action_scope_root,
        roots,
        inner_width,
    )
    .map(|(_, end)| end)
    .unwrap_or(selected)
}

fn explorer_selection_at_visual_position(
    entries: &[ExplorerEntry],
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    background_action_label: &str,
    spinner_frame: usize,
    action_scope_root: Option<&Path>,
    roots: &[PathBuf],
    inner_width: u16,
    visual_line_index: usize,
) -> Option<usize> {
    build_explorer_visual_lines_from_entries(
        entries,
        MAX_EXPLORER_ITEMS,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        action_scope_root,
        roots,
        inner_width,
    )
    .get(visual_line_index)
    .map(|line| line.entry_index)
}

#[cfg(test)]
fn build_explorer_lines(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
) -> Vec<String> {
    let mut lines = Vec::new();
    let entries = build_explorer_entries(roots, open_files, max_items, expanded, config);
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        if matches!(entry.kind, ExplorerEntryKind::Spacer) {
            lines.push(String::new());
            continue;
        }
        let marker = if !entries.is_empty() && index == selected { "> " } else { "  " };
        match &entry.kind {
            ExplorerEntryKind::Section { label } => {
                lines.push(format!("{marker}{label}"));
            }
            ExplorerEntryKind::OpenEditor { name, .. } => {
                lines.push(format!("{marker}  {}", name));
            }
            ExplorerEntryKind::GitActionsToggle { .. } => {
                lines.push(format!("{marker}  {EXPLORER_GIT_ACTIONS_TOGGLE_LABEL}"));
            }
            ExplorerEntryKind::Directory { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                let expand_marker = if expanded.contains(&item.path) {
                    "▼ "
                } else {
                    "▶ "
                };
                lines.push(format!("{marker}{indent}{expand_marker}{}/", item.name));
            }
            ExplorerEntryKind::File { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                lines.push(format!("{marker}{indent}  {}", item.name));
            }
            ExplorerEntryKind::AddRoot { .. } => {
                lines.push(format!("{marker}  + (Add Tree)"));
            }
            ExplorerEntryKind::RemoveRoot { .. } => {
                lines.push(format!("{marker}  - (Remove Tree)"));
            }
            ExplorerEntryKind::StageAllAndCommit { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_STAGE_ALL_AND_COMMIT_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::UndoLastCommit { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_UNDO_LAST_COMMIT_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::UndoLastCommitAndUnstageAll { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::UndoLastCommitHard { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_UNDO_LAST_COMMIT_HARD_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::RevertToLastCommit { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_REVERT_TO_LAST_COMMIT_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::FetchAndMergeMainOrMaster { root_index } => {
                lines.push(format!(
                    "{marker}  {}",
                    build_explorer_scoped_git_action_label(
                        EXPLORER_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL,
                        roots.get(*root_index).map(|path| path.as_path()),
                        roots,
                    )
                ));
            }
            ExplorerEntryKind::Spacer => {}
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
}
fn explorer_ai_commit_log_prefix(kind: ExplorerAiCommitLogKind) -> &'static str {
    crate::extensions::git::git_ai_commit_log_prefix(kind)
}
fn append_explorer_git_status_spans(
    spans: &mut Vec<Span<'static>>,
    status: Option<&ExplorerGitStatus>,
    clean_prefix: &'static str,
) {
    let status = status.copied().unwrap_or_default();
    let has_markers = status.staged || status.modified || status.untracked;
    if !has_markers {
        if !clean_prefix.is_empty() {
            spans.push(Span::raw(clean_prefix));
        }
        return;
    }
    if status.staged {
        spans.push(Span::styled(
            EXPLORER_GIT_STAGED_MARKER,
            Style::default().fg(Color::Green),
        ));
    }
    if status.modified {
        spans.push(Span::styled(
            EXPLORER_GIT_MODIFIED_MARKER,
            Style::default().fg(Color::Red),
        ));
    }
    if status.untracked {
        spans.push(Span::styled(
            EXPLORER_GIT_UNTRACKED_MARKER,
            Style::default().fg(Color::Red),
        ));
    }
    spans.push(Span::raw(EXPLORER_GIT_EMPTY_MARKER));
}
fn build_explorer_git_statuses(
    roots: &[PathBuf],
    open_files: &[PathBuf],
) -> HashMap<PathBuf, ExplorerGitStatus> {
    let open_file_set = open_files.iter().cloned().collect::<BTreeSet<PathBuf>>();
    let repo_roots = collect_explorer_git_repo_roots(roots, open_files);
    let mut statuses = HashMap::new();
    for repo_root in repo_roots {
        merge_explorer_git_statuses(&repo_root, roots, &open_file_set, &mut statuses);
    }
    statuses
}
fn collect_explorer_git_repo_roots(
    roots: &[PathBuf],
    open_files: &[PathBuf],
) -> BTreeSet<PathBuf> {
    let mut repo_roots = BTreeSet::new();
    for candidate in roots.iter().chain(open_files.iter()) {
        if let Some(repo_root) = resolve_explorer_git_repo_root(candidate) {
            repo_roots.insert(repo_root);
        }
    }
    repo_roots
}
fn explorer_has_pending_git_changes(statuses: &HashMap<PathBuf, ExplorerGitStatus>) -> bool {
    statuses.values().any(|status| status.staged || status.modified || status.untracked)
}
fn deepest_explorer_root<'a>(roots: &'a [PathBuf], path: &Path) -> Option<&'a PathBuf> {
    roots
        .iter()
        .filter(|root| path.starts_with(root.as_path()))
        .max_by_key(|root| root.components().count())
}
fn resolve_explorer_git_repo_root(path: &Path) -> Option<PathBuf> {
    let cwd = if path.is_dir() { path } else { path.parent()? };
    let output = run_explorer_git_command(cwd, &EXPLORER_GIT_REPO_ROOT_ARGS)?;
    let repo_root = PathBuf::from(output.trim());
    repo_root.is_dir().then_some(repo_root)
}
fn merge_explorer_git_statuses(
    repo_root: &Path,
    roots: &[PathBuf],
    open_files: &BTreeSet<PathBuf>,
    statuses: &mut HashMap<PathBuf, ExplorerGitStatus>,
) {
    let Some(output) = run_explorer_git_command(repo_root, &EXPLORER_GIT_STATUS_ARGS) else {
        return;
    };
    for line in output.lines() {
        if line.starts_with(EXPLORER_GIT_BRANCH_PREFIX) || line.len() < 4 {
            continue;
        }
        let status_code = &line[0..2];
        if status_code == "!!" {
            continue;
        }
        let Some(relative_path) = line.get(3..) else {
            continue;
        };
        let absolute_path = repo_root.join(parse_explorer_git_status_path(relative_path));
        let staged_status = status_code.chars().next().unwrap_or(' ');
        let modified_status = status_code.chars().nth(1).unwrap_or(' ');
        let untracked = status_code == "??";
        let path_status = ExplorerGitStatus {
            staged: staged_status != ' ' && staged_status != '?',
            modified: !untracked && modified_status != ' ',
            untracked,
        };
        if let Some(boundary) = deepest_explorer_root(roots, &absolute_path) {
            merge_explorer_git_status_path(statuses, &absolute_path, boundary, path_status);
        }
        if open_files.contains(&absolute_path) {
            merge_explorer_git_status_path(statuses, &absolute_path, &absolute_path, path_status);
        }
    }
}
fn merge_explorer_git_status_path(
    statuses: &mut HashMap<PathBuf, ExplorerGitStatus>,
    path: &Path,
    boundary: &Path,
    path_status: ExplorerGitStatus,
) {
    let mut current = path.to_path_buf();
    loop {
        let status = statuses.entry(current.clone()).or_default();
        status.staged |= path_status.staged;
        status.modified |= path_status.modified;
        status.untracked |= path_status.untracked;
        if current == boundary {
            break;
        }
        let Some(parent) = current.parent().map(Path::to_path_buf) else {
            break;
        };
        if !path.starts_with(boundary) || !parent.starts_with(boundary) {
            break;
        }
        current = parent;
    }
}
fn parse_explorer_git_status_path(path: &str) -> String {
    path.rsplit_once(EXPLORER_GIT_RENAME_SEPARATOR)
        .map(|(_, updated)| updated)
        .unwrap_or(path)
        .trim()
        .trim_matches('"')
        .to_string()
}
fn run_explorer_git_command(cwd: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(EXPLORER_GIT_BINARY)
        .current_dir(cwd)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).to_string())
}
fn undo_last_commit_for_explorer_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    mode: ExplorerUndoLastCommitMode,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<String> {
    let log = |kind: ExplorerAiCommitLogKind, message: &str| {
        log_explorer_ai_commit(tx, kind, message.to_string());
    };
    let result = crate::extensions::git::undo_last_commit_for_repositories(
        repo_roots,
        mode,
        Some(&log),
        EXPLORER_GIT_AUTOMATION_MESSAGES,
    )?;
    Ok(format_explorer_undo_last_commit_status(&result, mode))
}
fn revert_explorer_repositories_to_last_commit(
    repo_roots: &BTreeSet<PathBuf>,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<String> {
    let log = |kind: ExplorerAiCommitLogKind, message: &str| {
        log_explorer_ai_commit(tx, kind, message.to_string());
    };
    let result = crate::extensions::git::revert_repositories_to_last_commit(
        repo_roots,
        Some(&log),
        EXPLORER_GIT_AUTOMATION_MESSAGES,
    )?;
    Ok(format_explorer_revert_to_last_commit_status(&result))
}
fn fetch_and_merge_main_or_master_for_explorer_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<String> {
    let log = |kind: ExplorerAiCommitLogKind, message: &str| {
        log_explorer_ai_commit(tx, kind, message.to_string());
    };
    let result = crate::extensions::git::fetch_and_merge_main_or_master_for_repositories(
        repo_roots,
        Some(&log),
        EXPLORER_GIT_AUTOMATION_MESSAGES,
    )?;
    Ok(format_explorer_fetch_and_merge_status(&result))
}
fn commit_all_explorer_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    ai_commit: &ExplorerAiCommitConfig,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<String> {
    let log = |kind: ExplorerAiCommitLogKind, message: &str| {
        log_explorer_ai_commit(tx, kind, message.to_string());
    };
    let result = crate::extensions::git::commit_all_repositories(
        repo_roots,
        ai_commit,
        Some(&log),
        EXPLORER_GIT_AUTOMATION_MESSAGES,
    )?;
    Ok(format_explorer_commit_all_status(&result))
}
fn log_explorer_ai_commit(
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
    kind: ExplorerAiCommitLogKind,
    message: String,
) {
    explorer_log(&format!("{}{}", explorer_ai_commit_log_prefix(kind), message));
    if let Some(sender) = tx {
        let _ = sender.send(ExplorerAiCommitEvent::Log(ExplorerAiCommitLogEntry {
            kind,
            message,
        }));
    }
}
fn format_explorer_commit_all_status(result: &crate::extensions::git::GitCommitAllResult) -> String {
    if result.commit_messages.is_empty() {
        EXPLORER_NO_CHANGES_STATUS.to_string()
    } else if result.commit_messages.len() == 1 {
        format!("{EXPLORER_COMMIT_SUCCESS_PREFIX}{}", result.commit_messages[0])
    } else {
        format!("{EXPLORER_COMMIT_SUCCESS_PREFIX}{} repositories", result.commit_messages.len())
    }
}

fn format_explorer_undo_last_commit_status(
    result: &crate::extensions::git::GitRepositoryListResult,
    mode: ExplorerUndoLastCommitMode,
) -> String {
    if result.repositories.len() == 1 {
        let repo = result.repositories[0].display().to_string();
        return match mode {
            ExplorerUndoLastCommitMode::Soft => {
                format!("explorer: undid last commit on {repo}")
            }
            ExplorerUndoLastCommitMode::Mixed => {
                format!("explorer: undid last commit and unstaged changes on {repo}")
            }
            ExplorerUndoLastCommitMode::Hard => {
                format!("explorer: undid last commit and discarded changes on {repo}")
            }
        };
    }
    match mode {
        ExplorerUndoLastCommitMode::Soft => {
            format!("explorer: undid last commit on {} repositories", result.repositories.len())
        }
        ExplorerUndoLastCommitMode::Mixed => format!(
            "explorer: undid last commit and unstaged changes on {} repositories",
            result.repositories.len(),
        ),
        ExplorerUndoLastCommitMode::Hard => format!(
            "explorer: undid last commit and discarded changes on {} repositories",
            result.repositories.len(),
        ),
    }
}

fn format_explorer_revert_to_last_commit_status(
    result: &crate::extensions::git::GitRepositoryListResult,
) -> String {
    if result.repositories.len() == 1 {
        return format!(
            "explorer: reverted {} to last commit",
            result.repositories[0].display(),
        );
    }
    format!(
        "explorer: reverted {} repositories to last commit",
        result.repositories.len(),
    )
}

fn format_explorer_fetch_and_merge_status(
    result: &crate::extensions::git::GitFetchMergeResult,
) -> String {
    if result.merged_targets.len() == 1 {
        return format!("explorer: merged {} into current branch", result.merged_targets[0]);
    }
    format!(
        "explorer: merged main/master into {} repositories",
        result.merged_targets.len(),
    )
}

#[cfg(test)]
fn explorer_selection_at_position(
    inner: Rect,
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    scroll: usize,
    column: u16,
    row: u16,
    config: &ExplorerConfig,
) -> Option<usize> {
    explorer_selection_at_position_with_commit_ui(
        inner,
        roots,
        open_files,
        max_items,
        expanded,
        false,
        &VecDeque::new(),
        0,
        &HashMap::new(),
        "",
        0,
        0,
        scroll,
        column,
        row,
        config,
    )
}
fn explorer_selection_at_position_with_commit_ui(
    inner: Rect,
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    ai_commit_in_progress: bool,
    ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
    selected: usize,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    background_action_label: &str,
    prompt_line_count: usize,
    spinner_frame: usize,
    scroll: usize,
    column: u16,
    row: u16,
    config: &ExplorerConfig,
) -> Option<usize> {
    if !contains_point(inner, column, row) {
        return None;
    }
    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    let entries = build_explorer_entries_with_commit_ui(
        roots,
        open_files,
        max_items,
        expanded,
        &BTreeSet::new(),
        ai_commit_in_progress,
        ai_commit_logs,
        config,
    );
    if entries.is_empty() {
        return None;
    }
    let prompt_insertion_index = explorer_visual_end_line_for_selection(
        &entries,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        roots.first().map(|path| path.as_path()),
        roots,
        inner.width,
    )
    .saturating_add(1);
    let Some(adjusted_line_index) = adjust_explorer_visual_line_index_for_prompt(
        line_index,
        prompt_line_count,
        prompt_insertion_index,
    ) else {
        return None;
    };
    explorer_selection_at_visual_position(
        &entries,
        selected,
        expanded,
        git_statuses,
        background_action_label,
        spinner_frame,
        roots.first().map(|path| path.as_path()),
        roots,
        inner.width,
        adjusted_line_index,
    )
}
fn build_explorer_create_prompt(
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
) -> Option<String> {
    if let Some(mode) = create_mode {
        return Some(format!(
            "{EXPLORER_CREATE_PROMPT_PREFIX}{}{EXPLORER_CREATE_PROMPT_SEPARATOR}{}{EXPLORER_CREATE_PROMPT_SUFFIX}",
            explorer_create_mode_label(mode),
            create_name
        ));
    }
    if prefix_pending {
        return Some("new> d:directory | f:file | Esc:cancel".to_string());
    }
    None
}
fn build_explorer_confirmation_prompt(
    confirmation: Option<ExplorerConfirmationState>,
    scope_root: Option<&Path>,
    roots: &[PathBuf],
) -> Option<String> {
    let confirmation = confirmation?;
    let action_label = match confirmation.action {
        ExplorerConfirmationAction::UndoLastCommit => "undo last commit",
        ExplorerConfirmationAction::UndoLastCommitAndUnstageAll => {
            "undo last commit and unstage changes"
        }
        ExplorerConfirmationAction::UndoLastCommitHard => {
            "undo last commit and discard changes"
        }
        ExplorerConfirmationAction::RevertToLastCommit => "discard uncommitted changes",
    };
    let target = scope_root
        .map(|path| build_explorer_relative_root_label(path, roots))
        .unwrap_or_else(|| "selected tree".to_string());
    Some(format!(
        "{EXPLORER_CONFIRM_PROMPT_PREFIX}{action_label} on {target}{EXPLORER_CONFIRM_PROMPT_SUFFIX}",
    ))
}
fn build_explorer_scoped_git_action_label(
    action_label: &str,
    scope_root: Option<&Path>,
    roots: &[PathBuf],
) -> String {
    let scope_label = scope_root
        .map(|path| build_explorer_relative_root_label(path, roots))
        .unwrap_or_else(|| "selected tree".to_string());
    format!("{scope_label}: {action_label}")
}
fn build_explorer_top_prompt(
    confirmation: Option<ExplorerConfirmationState>,
    scope_root: Option<&Path>,
    roots: &[PathBuf],
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
) -> Option<String> {
    build_explorer_confirmation_prompt(confirmation, scope_root, roots)
        .or_else(|| build_explorer_create_prompt(prefix_pending, create_mode, create_name))
}
fn build_explorer_top_prompt_lines(
    confirmation: Option<ExplorerConfirmationState>,
    scope_root: Option<&Path>,
    roots: &[PathBuf],
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
    inner_width: u16,
) -> Vec<Line<'static>> {
    let Some(prompt) = build_explorer_top_prompt(
        confirmation,
        scope_root,
        roots,
        prefix_pending,
        create_mode,
        create_name,
    ) else {
        return Vec::new();
    };
    let mut prompt_lines = wrap_explorer_text_to_lines(
        &prompt,
        inner_width.max(1) as usize,
        inner_width.max(1) as usize,
    )
    .into_iter()
    .map(Line::from)
    .collect::<Vec<Line<'static>>>();
    if confirmation.is_some() {
        prompt_lines.push(Line::from(""));
    }
    prompt_lines
}
fn count_explorer_top_prompt_lines(
    confirmation: Option<ExplorerConfirmationState>,
    scope_root: Option<&Path>,
    roots: &[PathBuf],
    prefix_pending: bool,
    create_mode: Option<ExplorerCreateMode>,
    create_name: &str,
    inner_width: u16,
) -> usize {
    build_explorer_top_prompt_lines(
        confirmation,
        scope_root,
        roots,
        prefix_pending,
        create_mode,
        create_name,
        inner_width,
    )
    .len()
}
fn build_explorer_relative_root_label(scope_root: &Path, roots: &[PathBuf]) -> String {
    let fallback = scope_root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| scope_root.display().to_string());
    let Some(first_root) = roots.first() else {
        return fallback;
    };
    let mut common = first_root.clone();
    for root in roots.iter().skip(1) {
        common = build_explorer_common_ancestor(&common, root);
    }
    scope_root
        .strip_prefix(&common)
        .ok()
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(|relative| relative.display().to_string())
        .unwrap_or(fallback)
}
fn build_explorer_common_ancestor(left: &Path, right: &Path) -> PathBuf {
    let mut common = PathBuf::new();
    for (left_component, right_component) in left.components().zip(right.components()) {
        if left_component != right_component {
            break;
        }
        common.push(left_component.as_os_str());
    }
    common
}
fn explorer_prompt_cursor_visual_position(prompt: &str, cursor_char_index: usize, inner_width: u16) -> (usize, usize) {
    const CURSOR_MARKER: char = '\u{0}';

    let mut prompt_with_cursor = String::new();
    let mut inserted = false;
    for (index, character) in prompt.chars().enumerate() {
        if index == cursor_char_index {
            prompt_with_cursor.push(CURSOR_MARKER);
            inserted = true;
        }
        prompt_with_cursor.push(character);
    }
    if !inserted {
        prompt_with_cursor.push(CURSOR_MARKER);
    }

    let wrapped_lines = wrap_explorer_text_to_lines(
        &prompt_with_cursor,
        inner_width.max(1) as usize,
        inner_width.max(1) as usize,
    );
    for (row_index, line) in wrapped_lines.iter().enumerate() {
        if let Some(column_index) = line.chars().position(|character| character == CURSOR_MARKER) {
            return (column_index, row_index);
        }
    }
    (0, 0)
}
fn explorer_create_mode_label(mode: ExplorerCreateMode) -> &'static str {
    match mode {
        ExplorerCreateMode::Directory => "directory",
        ExplorerCreateMode::File => "file",
    }
}
fn create_explorer_entry(cwd: &Path, mode: ExplorerCreateMode, name: &str, _config: &ExplorerConfig) -> io::Result<()> {
    if !is_valid_new_entry_name(name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid name"));
    }
    let path = cwd.join(name);
    match mode {
        ExplorerCreateMode::Directory => std::fs::create_dir_all(path),
        ExplorerCreateMode::File => std::fs::File::create(path).map(|_| ()),
    }
}
use crate::extensions::{is_plain_text_input, matches_key_combo, matches_shortcut_bindings};
fn is_valid_new_entry_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty() && !trimmed.contains('/') && trimmed.chars().all(is_valid_new_entry_char)
}
fn is_valid_new_entry_char(character: char) -> bool {
    !character.is_control() && character != '/'
}
