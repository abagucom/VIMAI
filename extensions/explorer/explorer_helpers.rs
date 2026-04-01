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
            kind: ExplorerEntryKind::Section { label: "OPEN EDITORS".to_string() },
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
