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

fn build_explorer_entries(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
    config: &ExplorerConfig,
) -> Vec<ExplorerEntry> {
    build_explorer_entries_from_cache(
        &build_explorer_base_entries(roots, open_files, max_items, expanded, config),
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
    ai_commit_in_progress: bool,
    ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
) -> Vec<ExplorerEntry> {
    let mut entries = cached_entries.to_vec();
    if ai_commit_in_progress || !ai_commit_logs.is_empty() {
        if !entries.is_empty() {
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::Spacer,
            });
        }
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Section {
                label: EXPLORER_AI_COMMIT_LOG_SECTION_LABEL.to_string(),
            },
        });
        if ai_commit_in_progress {
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::AiCommitStatus,
            });
        }
        for log in ai_commit_logs {
            entries.push(ExplorerEntry {
                kind: ExplorerEntryKind::AiCommitLog { log: log.clone() },
            });
        }
    }
    if !entries.is_empty() {
        entries.push(ExplorerEntry {
            kind: ExplorerEntryKind::Spacer,
        });
    }
    entries.push(ExplorerEntry {
        kind: ExplorerEntryKind::StageAllAndCommit,
    });
    entries
}

fn build_explorer_entries_with_commit_ui(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    expanded: &BTreeSet<PathBuf>,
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
        ai_commit_in_progress,
        ai_commit_logs,
    )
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
fn build_explorer_render_lines(
    roots: &[PathBuf],
    open_files: &[PathBuf],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    ai_commit_in_progress: bool,
    spinner_frame: usize,
    ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
    config: &ExplorerConfig,
) -> Vec<Line<'static>> {
    let entries = build_explorer_entries_with_commit_ui(
        roots,
        open_files,
        max_items,
        expanded,
        ai_commit_in_progress,
        ai_commit_logs,
        config,
    );
    build_explorer_render_lines_from_entries(
        &entries,
        max_items,
        selected,
        expanded,
        git_statuses,
        ai_commit_in_progress,
        spinner_frame,
        ai_commit_logs,
    )
}

fn build_explorer_render_lines_from_entries(
    entries: &[ExplorerEntry],
    max_items: usize,
    selected: usize,
    expanded: &BTreeSet<PathBuf>,
    git_statuses: &HashMap<PathBuf, ExplorerGitStatus>,
    _ai_commit_in_progress: bool,
    spinner_frame: usize,
    _ai_commit_logs: &VecDeque<ExplorerAiCommitLogEntry>,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (index, entry) in entries.iter().take(max_items).enumerate() {
        if matches!(entry.kind, ExplorerEntryKind::Spacer) {
            lines.push(Line::from(""));
            continue;
        }
        let marker = if !entries.is_empty() && index == selected { "> " } else { "  " };
        let mut spans = vec![Span::raw(marker.to_string())];
        match &entry.kind {
            ExplorerEntryKind::Section { label } => {
                spans.push(Span::raw(label.clone()));
            }
            ExplorerEntryKind::AiCommitStatus => {
                let frame = EXPLORER_SPINNER_FRAMES[spinner_frame % EXPLORER_SPINNER_FRAMES.len()];
                spans.push(Span::styled(
                    format!("{frame} {EXPLORER_AI_PROCESSING_LABEL}"),
                    Style::default().fg(Color::Yellow),
                ));
            }
            ExplorerEntryKind::AiCommitLog { log } => {
                spans.push(Span::raw("  ".to_string()));
                spans.push(render_explorer_ai_commit_log_span(log));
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
            ExplorerEntryKind::StageAllAndCommit => {
                spans.push(Span::raw(format!("  {EXPLORER_STAGE_ALL_AND_COMMIT_LABEL}")));
            }
            ExplorerEntryKind::Spacer => {}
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
            ExplorerEntryKind::AiCommitStatus => {
                lines.push(format!("{marker}{} {EXPLORER_AI_PROCESSING_LABEL}", EXPLORER_SPINNER_FRAMES[0]));
            }
            ExplorerEntryKind::AiCommitLog { log } => {
                lines.push(format!("{marker}  {}{}", explorer_ai_commit_log_prefix(log.kind), log.message));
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
            ExplorerEntryKind::StageAllAndCommit => {
                lines.push(format!("{marker}  {EXPLORER_STAGE_ALL_AND_COMMIT_LABEL}"));
            }
            ExplorerEntryKind::Spacer => {}
        }
    }
    if entries.len() > max_items {
        lines.push(format!("... {} more", entries.len() - max_items));
    }
    lines
}
fn render_explorer_ai_commit_log_span(log: &ExplorerAiCommitLogEntry) -> Span<'static> {
    let (prefix, color) = match log.kind {
        ExplorerAiCommitLogKind::Request => (EXPLORER_AI_REQUEST_PREFIX, Color::Cyan),
        ExplorerAiCommitLogKind::Response => (EXPLORER_AI_RESPONSE_PREFIX, Color::Green),
        ExplorerAiCommitLogKind::Info => (EXPLORER_AI_INFO_PREFIX, Color::Gray),
        ExplorerAiCommitLogKind::Error => (EXPLORER_AI_ERROR_PREFIX, Color::Red),
    };
    Span::styled(
        format!("{prefix}{}", log.message),
        Style::default().fg(color),
    )
}
fn explorer_ai_commit_log_prefix(kind: ExplorerAiCommitLogKind) -> &'static str {
    match kind {
        ExplorerAiCommitLogKind::Request => EXPLORER_AI_REQUEST_PREFIX,
        ExplorerAiCommitLogKind::Response => EXPLORER_AI_RESPONSE_PREFIX,
        ExplorerAiCommitLogKind::Info => EXPLORER_AI_INFO_PREFIX,
        ExplorerAiCommitLogKind::Error => EXPLORER_AI_ERROR_PREFIX,
    }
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
fn run_explorer_git_command_result(cwd: &Path, args: &[&str]) -> io::Result<String> {
    let output = Command::new(EXPLORER_GIT_BINARY)
        .current_dir(cwd)
        .args(args)
        .output()
        .map_err(|error| io::Error::other(error.to_string()))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(io::Error::other(message))
}
fn commit_all_explorer_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    ai_commit: &ExplorerAiCommitConfig,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<Vec<String>> {
    let mut messages = Vec::new();
    for repo_root in repo_roots {
        run_explorer_git_command_result(repo_root, &["add", "--all"])?;
        let diff = run_explorer_git_command_result(repo_root, &["diff", "--cached", "--no-ext-diff"])?;
        if diff.trim().is_empty() {
            log_explorer_ai_commit(
                tx,
                ExplorerAiCommitLogKind::Info,
                format!("skipped {} (no staged diff)", repo_root.display()),
            );
            continue;
        }
        let message = generate_explorer_commit_message(ai_commit, repo_root, &diff, tx)?;
        commit_explorer_repository(repo_root, &message)?;
        log_explorer_ai_commit(
            tx,
            ExplorerAiCommitLogKind::Info,
            format!("committed {}", repo_root.display()),
        );
        messages.push(message);
    }
    Ok(messages)
}
fn generate_explorer_commit_message(
    ai_commit: &ExplorerAiCommitConfig,
    repo_root: &Path,
    diff: &str,
    tx: Option<&std::sync::mpsc::Sender<ExplorerAiCommitEvent>>,
) -> io::Result<String> {
    let endpoint = normalize_explorer_generate_url(&ai_commit.endpoint);
    if endpoint.is_empty() || ai_commit.model.trim().is_empty() {
        return Err(io::Error::other(EXPLORER_AI_COMMIT_CONFIG_ERROR));
    }
    let prompt = format!(
        "{EXPLORER_AI_COMMIT_PROMPT}\n\nRepository: {}\n\n{}",
        repo_root.display(),
        diff
    );
    log_explorer_ai_commit(
        tx,
        ExplorerAiCommitLogKind::Request,
        format!(
            "POST {} model={} repo={} diff={} chars",
            endpoint,
            ai_commit.model,
            repo_root.display(),
            diff.len()
        ),
    );
    let payload = serde_json::json!({
        EXPLORER_OLLAMA_MODEL_KEY: ai_commit.model,
        EXPLORER_OLLAMA_PROMPT_KEY: prompt,
        EXPLORER_OLLAMA_STREAM_KEY: false,
    })
    .to_string();
    let response = ureq::post(&endpoint)
        .set("Content-Type", EXPLORER_OLLAMA_CONTENT_TYPE)
        .timeout(Duration::from_secs(ai_commit.timeout_secs))
        .send_string(&payload)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let response_text = response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))?;
    let json: Value = serde_json::from_str(&response_text)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let message = normalize_explorer_commit_message(&extract_explorer_ai_response(&json)?)?;
    log_explorer_ai_commit(
        tx,
        ExplorerAiCommitLogKind::Response,
        message.clone(),
    );
    Ok(message)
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
fn normalize_explorer_generate_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match trimmed.rsplit_once('/') {
        Some((prefix, EXPLORER_OLLAMA_CHAT_SEGMENT)) => {
            format!("{prefix}/{EXPLORER_OLLAMA_GENERATE_SEGMENT}")
        }
        _ => trimmed.to_string(),
    }
}
fn extract_explorer_ai_response(json: &Value) -> io::Result<String> {
    json.get(EXPLORER_OLLAMA_RESPONSE_KEY)
        .and_then(Value::as_str)
        .or_else(|| {
            json.get(EXPLORER_OLLAMA_MESSAGE_KEY)
                .and_then(|message| message.get(EXPLORER_OLLAMA_CONTENT_KEY))
                .and_then(Value::as_str)
        })
        .or_else(|| json.get(EXPLORER_OLLAMA_CONTENT_KEY).and_then(Value::as_str))
        .or_else(|| json.get(EXPLORER_OLLAMA_THINKING_KEY).and_then(Value::as_str))
        .or_else(|| json.get(EXPLORER_OLLAMA_REASONING_KEY).and_then(Value::as_str))
        .map(ToString::to_string)
        .ok_or_else(|| io::Error::other(EXPLORER_AI_COMMIT_EMPTY_MESSAGE_ERROR))
}
fn normalize_explorer_commit_message(content: &str) -> io::Result<String> {
    let mut message = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .trim_matches(|character| matches!(character, '"' | '\'' | '`'))
        .to_string();
    let lower = message.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_prefix(EXPLORER_AI_COMMIT_PREFIX) {
        let prefix_length = message.len() - stripped.len();
        message = message[prefix_length..].trim().to_string();
    }
    if let Some(stripped) = message.strip_prefix("- ").or_else(|| message.strip_prefix("* ")) {
        message = stripped.trim().to_string();
    }
    if message.is_empty() {
        return Err(io::Error::other(EXPLORER_AI_COMMIT_EMPTY_MESSAGE_ERROR));
    }
    Ok(message)
}
fn commit_explorer_repository(repo_root: &Path, message: &str) -> io::Result<()> {
    let output = Command::new(EXPLORER_GIT_BINARY)
        .current_dir(repo_root)
        .args(["commit", "-m", message])
        .output()
        .map_err(|error| io::Error::other(error.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(io::Error::other(message))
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
    explorer_selection_at_position_with_commit_ui(
        inner,
        roots,
        open_files,
        max_items,
        expanded,
        false,
        &VecDeque::new(),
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
        ai_commit_in_progress,
        ai_commit_logs,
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
