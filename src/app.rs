struct ParsedDirectCommandLine {
    envs: Vec<(String, String)>,
    program: String,
    args: Vec<String>,
}

fn parse_direct_command_line_parts(command_line: &str) -> Result<ParsedDirectCommandLine> {
    let parts = shell_words::split(command_line)?;
    if parts.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, EMPTY_COMMAND_LINE_ERROR).into());
    }

    let mut envs = Vec::new();
    let mut program_index = 0;
    while let Some(token) = parts.get(program_index) {
        if !shell_token_is_env_assignment(token) {
            break;
        }

        let (name, value) = token
            .split_once('=')
            .expect("env assignment tokens should contain equals");
        envs.push((name.to_string(), value.to_string()));
        program_index += 1;
    }

    let Some(program) = parts.get(program_index).cloned() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, EMPTY_COMMAND_LINE_ERROR).into());
    };

    let args = parts.into_iter().skip(program_index + 1).collect();

    Ok(ParsedDirectCommandLine {
        envs,
        program,
        args,
    })
}

#[cfg(test)]
fn parse_direct_command_line(command_line: &str) -> Result<(String, Vec<String>)> {
    let parsed = parse_direct_command_line_parts(command_line)?;
    Ok((parsed.program, parsed.args))
}

fn spawn_pane_session(
    pane_id: PaneId,
    command: CommandBuilder,
    launch_command: String,
    last_command: String,
    output_tx: Sender<PaneOutput>,
) -> Result<PaneSession> {
    let pty_system = NativePtySystem::default();
    let pair = pty_system.openpty(PtySize {
        rows: DEFAULT_ROWS,
        cols: DEFAULT_COLS,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let child = pair.slave.spawn_command(command)?;
    let master = pair.master;
    let mut reader = master.try_clone_reader()?;
    let writer = master.take_writer()?;
    thread::spawn(move || {
        let mut bytes = [0u8; 4096];
        while let Ok(read_size) = reader.read(&mut bytes) {
            if read_size == 0 {
                break;
            }
            if output_tx
                .send(PaneOutput {
                    pane_id,
                    bytes: bytes[..read_size].to_vec(),
                })
                .is_err()
            {
                break;
            }
        }
    });
    Ok(PaneSession {
        master,
        writer,
        child,
        terminal: vt100::Parser::new(DEFAULT_ROWS, DEFAULT_COLS, 0),
        lines: VecDeque::new(),
        partial_line: String::new(),
        launch_command,
        last_command,
        input_buffer: String::new(),
        scroll: 0,
        horizontal_scroll: 0,
        cursor_x: 0,
        cursor_y: 0,
        log_cache: None,
    })
}

fn create_pane_session_direct(
    pane_id: PaneId,
    command_line: &str,
    cwd: &Path,
    output_tx: Sender<PaneOutput>,
) -> Result<PaneSession> {
    let parsed = parse_direct_command_line_parts(command_line)?;
    let mut command = CommandBuilder::new(&parsed.program);
    command.cwd(cwd);
    for (key, value) in parsed.envs {
        command.env(key, value);
    }
    for arg in parsed.args {
        command.arg(arg);
    }
    spawn_pane_session(
        pane_id,
        command,
        command_line.to_string(),
        command_line.to_string(),
        output_tx,
    )
}
use std::{
    collections::{BTreeMap, VecDeque},
    fs, io,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton,
        MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use ratatui::{
    prelude::*,
    widgets::Wrap,
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use crate::extensions::SidebarExtension;
use crate::{
    input,
    layout::{
        clamp_ratio, collect_leaf_ids, collect_split_boundaries, compute_layout_rects,
        set_split_ratio_by_index, split_leaf, LayoutNode, SplitDirection,
    },
    state::{AppState, PaneId, PersistedState, STATE_FILE_NAME, STATUS_HEIGHT},
    ui,
};

pub const POLL_TIMEOUT_MS: u64 = 100;
pub const NAV_PANE_ID: PaneId = 1;
pub const SIDEBAR_PANE_ID: PaneId = 2;
pub const FILE_OPEN_TARGET_PANE_ID: PaneId = 3;
pub const OUTPUT_PANE_ID: PaneId = 5;
pub const DEFAULT_SHELL: &str = "/bin/bash";
pub const EMPTY_COMMAND_LINE_ERROR: &str = "command line cannot be empty";
pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;
pub const MAX_BUFFER_LINES: usize = 2000;
pub const COMMAND_NAME_LEN: usize = 4;
pub const HELP_POPUP_WIDTH: u16 = 72;
pub const HELP_POPUP_HEIGHT: u16 = 22;
pub const PANE_WIDTH_RESIZE_STEP: f32 = 0.05;
pub const PANE_HEIGHT_RESIZE_STEP: f32 = 0.05;
pub const ERROR_POPUP_WIDTH: u16 = 64;
pub const ERROR_POPUP_HEIGHT: u16 = 6;
pub const DEFAULT_NAV_RATIO: f32 = 0.1;
pub const DEFAULT_LEFT_SIDEBAR_RATIO: f32 = 1.0 / 3.0;
pub const DEFAULT_NAV_WITHIN_LEFT_RATIO: f32 = 0.3;
pub const LEGACY_SIDEBAR_RATIO: f32 = 7.0 / 27.0;
pub const LAYOUT_RATIO_TOLERANCE: f32 = 0.001;

#[derive(Clone, Copy)]
struct KeyComboEvent {
    code: KeyCode,
    modifiers: KeyModifiers,
}

pub struct App {
    pub config: crate::config::Config,
    pub state: AppState,
    state_path: PathBuf,
    cwd: PathBuf,
    shell: String,
    layout: LayoutNode,
    panes: BTreeMap<PaneId, PaneSession>,
    output_tx: Sender<PaneOutput>,
    output_rx: Receiver<PaneOutput>,
    last_area: Rect,
    status_message: String,
    show_shortcuts_help: bool,
    shortcuts_help_selected: usize,
    sidebar: crate::extensions::SidebarHost,
    output_sidebar: crate::extensions::OutputSidebar,
    pane_error: Option<PaneError>,
    drag_split_index: Option<usize>,
    pending_shortcut: Vec<KeyComboEvent>,
    extension_manager: crate::extensions::ExtensionManager,
    last_output_selected: Option<String>,
    file_search_popup: crate::extensions::file_search::FileSearchPopup,
    pub last_log_poll: Instant,
}

#[derive(Clone)]
struct PaneError {
    pane_id: PaneId,
    message: String,
}

pub struct PaneOutput {
    pane_id: PaneId,
    bytes: Vec<u8>,
}

struct PaneSession {
    master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    terminal: vt100::Parser,
    lines: VecDeque<String>,
    partial_line: String,
    launch_command: String,
    last_command: String,
    input_buffer: String,
    scroll: usize,
    horizontal_scroll: usize,
    cursor_x: usize,
    cursor_y: usize,
    log_cache: Option<(u16, Vec<Line<'static>>)>,
}

include!("app/bootstrap_and_events.rs");
include!("app/input_dispatch.rs");
include!("app/layout_management.rs");
include!("app/sidebar_effects.rs");
include!("app/pane_runtime.rs");
include!("app/rendering.rs");
include!("app/shortcut_dispatch.rs");

impl App {
    app_bootstrap_and_events!();
    app_input_dispatch!();
    app_layout_management!();
    app_sidebar_effects!();
    app_pane_runtime!();
    app_rendering!();
    app_shortcut_dispatch!();
}

include!("app/layout_defaults_and_shortcuts.rs");
include!("app/pane_runtime_helpers.rs");

#[cfg(test)]
mod tests {
    include!("app/layout_and_shortcuts_tests.rs");
    include!("app/sidebar_workflow_tests.rs");
    include!("app/command_and_persistence_tests.rs");
}

include!("app/process_and_log_helpers.rs");
