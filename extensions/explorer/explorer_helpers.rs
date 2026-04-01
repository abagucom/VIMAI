fn build_explorer_items(root: &Path, max_items: usize, config: &ExplorerConfig) -> Vec<ExplorerItem> {
    if let Ok(output) = execute_pipeline(&config.commands.walk, Some(root.to_string_lossy().to_string())) {
        output
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() { return None; }
                // Indicators from ls -F
                let is_dir_hint = line.ends_with("/");
                let cleaned_name = if is_dir_hint {
                    &line[..line.len() - 1]
                } else if line.ends_with("*") || line.ends_with("@") || line.ends_with("|") || line.ends_with("=") || line.ends_with("%") {
                    &line[..line.len() - 1]
                } else {
                    line
                };
                let path = root.join(cleaned_name);
                // If we don't have a hint, or to be extra sure (as requested via item_type pipeline)
                let is_dir = if is_dir_hint {
                    true
                } else {
                    let mut envs = std::collections::HashMap::new();
                    envs.insert("ITEM".to_string(), path.to_string_lossy().to_string());
                    if let Ok(type_out) = execute_pipeline_with_env(&config.commands.item_type, None, &envs) {
                        type_out.trim() == "dir"
                    } else {
                        false
                    }
                };
                Some(ExplorerItem {
                    is_dir,
                    name: cleaned_name.to_string(),
                    path,
                })
            })
            .take(max_items)
            .collect()
    } else {
        Vec::new()
    }
}
fn build_explorer_entries(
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
            kind: ExplorerEntryKind::Section {
                label: EXPLORER_TREE_SECTION_LABEL.to_string(),
            },
        });
    }

    for (i, root) in roots.iter().enumerate() {
        let name = root.file_name()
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
            append_explorer_entries(root, 1, max_items.saturating_add(1), expanded, &mut entries, config, i);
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
fn append_explorer_entries(
    root: &Path,
    depth: usize,
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    entries: &mut Vec<ExplorerEntry>,
    config: &ExplorerConfig,
    root_index: usize,
) {
    let items = build_explorer_items(root, max_items, config);
    for item in items {
        let is_dir = item.is_dir;
        let path = item.path.clone();
        entries.push(ExplorerEntry {
            kind: if is_dir {
                ExplorerEntryKind::Directory { item, depth, root_index }
            } else {
                ExplorerEntryKind::File { item, depth, root_index }
            },
        });
        if is_dir && expanded.contains(&path) {
            append_explorer_entries(&path, depth + 1, max_items, expanded, entries, config, root_index);
        }
    }
}
fn build_explorer_render_lines(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    config: &ExplorerConfig,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let entries = build_explorer_entries(roots, open_files, max_items, expanded, config);
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        let marker = if !entries.is_empty() && index == selected { "> " } else { "  " };
        let mut spans = vec![Span::raw(marker.to_string())];
        match &entry.kind {
            ExplorerEntryKind::Section { label } => {
                spans.push(Span::raw(label.clone()));
            }
            ExplorerEntryKind::OpenEditor { path, name } => {
                append_explorer_git_status_spans(&mut spans, git_statuses.get(path), "  ");
                spans.push(Span::raw(name.clone()));
            }
            ExplorerEntryKind::Directory { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                let expand_marker = if expanded.contains(&item.path) { "▼ " } else { "▶ " };
                spans.push(Span::raw(indent));
                spans.push(Span::raw(expand_marker.to_string()));
                append_explorer_git_status_spans(&mut spans, git_statuses.get(&item.path), "");
                spans.push(Span::raw(format!("{}/", item.name)));
            }
            ExplorerEntryKind::File { item, depth, .. } => {
                let indent = "  ".repeat(*depth);
                spans.push(Span::raw(indent));
                append_explorer_git_status_spans(&mut spans, git_statuses.get(&item.path), "  ");
                spans.push(Span::raw(item.name.clone()));
            }
            ExplorerEntryKind::AddRoot { .. } => {
                spans.push(Span::raw("  + (Add Tree)".to_string()));
            }
            ExplorerEntryKind::RemoveRoot { .. } => {
                spans.push(Span::raw("  - (Remove Tree)".to_string()));
            }
        }
        lines.push(Line::from(spans));
    }
    if entries.len() > max_items {
        lines.push(Line::from(format!("... {} more", entries.len() - max_items)));
    }
    lines
}
fn build_explorer_lines(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
) -> Vec<String> {
    let mut lines = Vec::new();
    let entries = build_explorer_entries(
        roots,
        open_files,
        max_items,
        expanded,
        config,
    );
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        let marker = if !entries.is_empty() && index == selected { "> " } else { "  " };
        match &entry.kind {
            ExplorerEntryKind::Section { label } => {
                lines.push(format!("{marker}{label}"));
            }
            ExplorerEntryKind::OpenEditor { name, .. } => {
                lines.push(format!("{marker}  {}", name));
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
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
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
    let mut repo_roots = BTreeSet::new();
    for candidate in roots.iter().chain(open_files.iter()) {
        if let Some(repo_root) = resolve_explorer_git_repo_root(candidate) {
            repo_roots.insert(repo_root);
        }
    }
    let mut statuses = HashMap::new();
    for repo_root in repo_roots {
        merge_explorer_git_statuses(&repo_root, roots, &open_file_set, &mut statuses);
    }
    statuses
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
    if !contains_point(inner, column, row) {
        return None;
    }
    let visual_line_index = row.saturating_sub(inner.y) as usize;
    let line_index = visual_line_index + scroll;
    let entries = build_explorer_entries(
        roots,
        open_files,
        max_items,
        expanded,
        config,
    );
    if entries.is_empty() {
        return None;
    }
    (line_index < entries.len().min(max_items)).then_some(line_index)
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
fn explorer_create_mode_label(mode: ExplorerCreateMode) -> &'static str {
    match mode {
        ExplorerCreateMode::Directory => "directory",
        ExplorerCreateMode::File => "file",
    }
}
fn create_explorer_entry(cwd: &Path, mode: ExplorerCreateMode, name: &str, config: &ExplorerConfig) -> io::Result<()> {
    if !is_valid_new_entry_name(name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid name"));
    }
    let path = cwd.join(name);
    let pipeline = match mode {
        ExplorerCreateMode::Directory => &config.commands.create_dir,
        ExplorerCreateMode::File => &config.commands.create_file,
    };
    match execute_pipeline(pipeline, Some(path.to_string_lossy().to_string())) {
        Ok(_) => Ok(()),
        Err(e) => Err(io::Error::new(io::ErrorKind::Other, e.to_string())),
    }
}
fn execute_pipeline(pipeline: &[String], initial_arg: Option<String>) -> Result<String, String> {
    execute_pipeline_with_env(pipeline, initial_arg, &std::collections::HashMap::new())
}
fn execute_pipeline_with_env(pipeline: &[String], initial_arg: Option<String>, envs: &std::collections::HashMap<String, String>) -> Result<String, String> {
    run_pipeline_with_env(pipeline, initial_arg, envs, None)
}
use crate::extensions::{is_plain_text_input, matches_key_combo, matches_shortcut_bindings};
fn is_valid_new_entry_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty() && !trimmed.contains('/') && trimmed.chars().all(is_valid_new_entry_char)
}
fn is_valid_new_entry_char(character: char) -> bool {
    !character.is_control() && character != '/'
}
