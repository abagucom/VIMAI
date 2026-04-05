fn layout_contains_pane(node: &LayoutNode, pane_id: PaneId) -> bool {
    match node {
        LayoutNode::TabGroup {
            panes: current_panes,
            active: _,
        } => current_panes.contains(&pane_id),
        LayoutNode::Split { first, second, .. } => {
            layout_contains_pane(first, pane_id) || layout_contains_pane(second, pane_id)
        }
    }
}

fn resize_focused_width_in_layout(node: &mut LayoutNode, pane_id: PaneId, step: f32) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let first_contains = layout_contains_pane(first, pane_id);
            let second_contains = layout_contains_pane(second, pane_id);

            if first_contains {
                if resize_focused_width_in_layout(first, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Vertical {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio + step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let growth_factor = next_ratio / old_ratio;
                        compensate_left_side_fixed(first, pane_id, growth_factor);
                        return true;
                    }
                }
            } else if second_contains {
                if resize_focused_width_in_layout(second, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Vertical {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio - step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let old_second_ratio = 1.0 - old_ratio;
                        let next_second_ratio = 1.0 - next_ratio;
                        let growth_factor = next_second_ratio / old_second_ratio;
                        compensate_left_side_fixed(second, pane_id, growth_factor);
                        return true;
                    }
                }
            }
            false
        }
    }
}

fn resize_focused_height_in_layout(node: &mut LayoutNode, pane_id: PaneId, step: f32) -> bool {
    match node {
        LayoutNode::TabGroup { .. } => false,
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let first_contains = layout_contains_pane(first, pane_id);
            let second_contains = layout_contains_pane(second, pane_id);

            if first_contains {
                if resize_focused_height_in_layout(first, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Horizontal {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio + step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let growth_factor = next_ratio / old_ratio;
                        compensate_top_side_fixed(first, pane_id, growth_factor);
                        return true;
                    }
                }
            } else if second_contains {
                if resize_focused_height_in_layout(second, pane_id, step) {
                    return true;
                }
                if *direction == SplitDirection::Horizontal {
                    let old_ratio = *ratio;
                    let next_ratio = clamp_ratio(old_ratio - step);
                    if next_ratio != old_ratio {
                        *ratio = next_ratio;

                        let old_second_ratio = 1.0 - old_ratio;
                        let next_second_ratio = 1.0 - next_ratio;
                        let growth_factor = next_second_ratio / old_second_ratio;
                        compensate_top_side_fixed(second, pane_id, growth_factor);
                        return true;
                    }
                }
            }
            false
        }
    }
}

fn compensate_left_side_fixed(node: &mut LayoutNode, pane_id: PaneId, growth_factor: f32) {
    if (growth_factor - 1.0).abs() < 1e-6 {
        return;
    }
    if let LayoutNode::Split {
        direction,
        ratio,
        first,
        second,
    } = node
    {
        if *direction == SplitDirection::Vertical {
            if layout_contains_pane(second, pane_id) {
                let old_ratio = *ratio;
                let next_ratio = clamp_ratio(old_ratio / growth_factor);
                *ratio = next_ratio;

                let second_growth = growth_factor * (1.0 - next_ratio) / (1.0 - old_ratio);
                compensate_left_side_fixed(second, pane_id, second_growth);
            } else if layout_contains_pane(first, pane_id) {
                compensate_left_side_fixed(first, pane_id, growth_factor);
            }
        } else {
            compensate_left_side_fixed(first, pane_id, growth_factor);
            compensate_left_side_fixed(second, pane_id, growth_factor);
        }
    }
}

fn compensate_top_side_fixed(node: &mut LayoutNode, pane_id: PaneId, growth_factor: f32) {
    if (growth_factor - 1.0).abs() < 1e-6 {
        return;
    }
    if let LayoutNode::Split {
        direction,
        ratio,
        first,
        second,
    } = node
    {
        if *direction == SplitDirection::Horizontal {
            if layout_contains_pane(second, pane_id) {
                let old_ratio = *ratio;
                let next_ratio = clamp_ratio(old_ratio / growth_factor);
                *ratio = next_ratio;
                let second_growth = growth_factor * (1.0 - next_ratio) / (1.0 - old_ratio);
                compensate_top_side_fixed(second, pane_id, second_growth);
            } else if layout_contains_pane(first, pane_id) {
                compensate_top_side_fixed(first, pane_id, growth_factor);
            }
        } else {
            compensate_top_side_fixed(first, pane_id, growth_factor);
            compensate_top_side_fixed(second, pane_id, growth_factor);
        }
    }
}

fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    input::is_plain_text_input(modifiers)
}

fn shell_token_is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn split_command_tokens(command: &str) -> Vec<String> {
    shell_words::split(command)
        .ok()
        .filter(|values| !values.is_empty())
        .unwrap_or_else(|| {
            command
                .split_whitespace()
                .map(str::to_string)
                .collect::<Vec<String>>()
        })
}

fn command_token_name(token: &str) -> String {
    let raw_name = Path::new(token)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(token)
        .to_string();

    raw_name.trim_start_matches('-').to_string()
}

fn is_shell_interpreter_name(name: &str) -> bool {
    matches!(name, "sh" | "bash" | "zsh" | "fish" | "dash" | "ksh")
}

fn command_program_name(command: &str) -> Option<String> {
    let tokens = split_command_tokens(command);

    tokens
        .into_iter()
        .find(|token| !token.is_empty() && !shell_token_is_env_assignment(token))
        .map(|token| command_token_name(&token))
}

fn command_looks_like_nvim(command: &str) -> bool {
    command_program_name(command).as_deref() == Some("nvim")
}

fn command_matches_shell(command: &str, shell: &str) -> bool {
    let tokens = split_command_tokens(command)
        .into_iter()
        .filter(|token| !token.is_empty() && !shell_token_is_env_assignment(token))
        .collect::<Vec<String>>();
    let Some(first_token) = tokens.first() else {
        return false;
    };
    let Some(shell_name) = Path::new(shell).file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    let first_name = command_token_name(first_token);
    if first_name == shell_name {
        return true;
    }

    if is_shell_interpreter_name(&first_name) {
        return tokens
            .get(1)
            .map(|token| command_token_name(token) == shell_name)
            .unwrap_or(false);
    }

    false
}

fn resolve_active_pane_command(session: &PaneSession) -> Option<String> {
    session
        .child
        .process_id()
        .and_then(|process_id| {
            get_foreground_command(process_id).or_else(|| get_process_command(process_id))
        })
        .or_else(|| {
            (!session.launch_command.is_empty()).then(|| session.launch_command.clone())
        })
        .or_else(|| (!session.last_command.is_empty()).then(|| session.last_command.clone()))
}

fn build_nvim_open_command(path: &Path) -> String {
    let launch_command = crate::neovim::NeovimConfig::default().build_launch_command();
    crate::neovim::build_open_command(&launch_command, path)
}

fn build_configured_nvim_open_command(path: &Path, config: &crate::config::Config) -> String {
    crate::neovim::build_open_command(&config.commands.pane2_right_top, path)
}

fn escape_for_vimscript_string(value: &str) -> String {
    value.replace('\'', "''")
}

fn build_nvim_pane_open_command(path: &Path, add_to_open_editors: bool) -> String {
    let command_prefix = if add_to_open_editors {
        "tab drop "
    } else {
        "hide edit "
    };
    format!(
        "\u{1b}:execute '{}' . fnameescape('{}')",
        command_prefix,
        escape_for_vimscript_string(path.to_string_lossy().as_ref())
    )
}

fn cursor_position_in_area(
    area: Rect,
    column: usize,
    row: usize,
    scroll: usize,
) -> Option<Position> {
    ui::cursor_position_in_area(area, column, row, scroll)
}

fn resolve_shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| DEFAULT_SHELL.to_string())
}

fn create_pane_session(
    pane_id: PaneId,
    shell: &str,
    startup_command: &str,
    cwd: &Path,
    output_tx: Sender<PaneOutput>,
) -> Result<PaneSession> {
    let mut command = CommandBuilder::new(shell);
    command.cwd(cwd);
    let mut session = spawn_pane_session(
        pane_id,
        command,
        shell.to_string(),
        startup_command.to_string(),
        output_tx,
    )?;

    if !startup_command.is_empty() {
        session.writer.write_all(startup_command.as_bytes())?;
        session.writer.write_all(b"\n")?;
        session.writer.flush()?;
    }

    Ok(session)
}

fn resize_session_to_rect(session: &mut PaneSession, pane_rect: Rect) -> Result<()> {
    let cols = pane_rect.width.saturating_sub(2).max(1);
    let rows = pane_rect.height.saturating_sub(2).max(1);
    session.terminal.set_size(rows, cols);
    session.master.resize(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    Ok(())
}

fn append_output(lines: &mut VecDeque<String>, partial_line: &mut String, chunk: &str) {
    for character in chunk.chars() {
        if character == '\r' {
            continue;
        }
        if character == '\n' {
            lines.push_back(partial_line.clone());
            partial_line.clear();
            while lines.len() > MAX_BUFFER_LINES {
                lines.pop_front();
            }
            continue;
        }
        partial_line.push(character);
    }
}

fn write_line_to_pane(session: &mut PaneSession, line: &str) -> Result<()> {
    if line.is_empty() {
        return Ok(());
    }
    session.writer.write_all(line.as_bytes())?;
    session.writer.write_all(b"\n")?;
    session.writer.flush()?;
    session.last_command = line.to_string();
    Ok(())
}

fn write_nvim_open_to_pane(
    session: &mut PaneSession,
    path: &Path,
    add_to_open_editors: bool,
) -> Result<()> {
    let mut command = build_nvim_pane_open_command(path, add_to_open_editors).into_bytes();
    command.push(b'\n');
    session.writer.write_all(&command)?;
    session.writer.flush()?;
    session.last_command = build_nvim_open_command(path);
    Ok(())
}

fn key_to_pty_bytes(code: KeyCode, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    match code {
        KeyCode::Enter => output.push(b'\n'),
        KeyCode::Tab => output.push(b'\t'),
        KeyCode::Backspace => output.push(0x7f),
        KeyCode::Esc => output.push(0x1b),
        KeyCode::Left => output.extend_from_slice(b"\x1b[D"),
        KeyCode::Right => output.extend_from_slice(b"\x1b[C"),
        KeyCode::Up => output.extend_from_slice(b"\x1b[A"),
        KeyCode::Down => output.extend_from_slice(b"\x1b[B"),
        KeyCode::Home => output.extend_from_slice(b"\x1b[H"),
        KeyCode::End => output.extend_from_slice(b"\x1b[F"),
        KeyCode::Delete => output.extend_from_slice(b"\x1b[3~"),
        KeyCode::PageUp => output.extend_from_slice(b"\x1b[5~"),
        KeyCode::PageDown => output.extend_from_slice(b"\x1b[6~"),
        KeyCode::Char(character) => {
            if modifiers.contains(KeyModifiers::CONTROL) {
                let lowered = character.to_ascii_lowercase();
                if lowered.is_ascii_lowercase() {
                    output.push((lowered as u8) - b'a' + 1);
                } else if lowered == ' ' {
                    output.push(0);
                } else {
                    return None;
                }
            } else {
                if modifiers.contains(KeyModifiers::ALT) {
                    output.push(0x1b);
                }
                output.extend_from_slice(character.to_string().as_bytes());
            }
        }
        _ => return None,
    }
    Some(output)
}

fn read_persisted_state(path: &Path) -> Option<PersistedState> {
    let file_content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedState>(&file_content).ok()
}

fn load_persisted_state_for_config(path: &Path, load_state_file: bool) -> PersistedState {
    if !load_state_file {
        return PersistedState::default();
    }
    read_persisted_state(path).unwrap_or_default()
}

fn write_persisted_state(path: &Path, state: &PersistedState) -> Result<()> {
    let json = serde_json::to_string_pretty(state)?;
    fs::write(path, json)?;
    Ok(())
}

fn write_persisted_state_for_config(
    path: &Path,
    state: &PersistedState,
    load_state_file: bool,
) -> Result<()> {
    if !load_state_file {
        return Ok(());
    }
    write_persisted_state(path, state)
}

