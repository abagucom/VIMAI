impl Default for ExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, prelude::Position, text::Line};
use serde_json::Value;

use crate::{config::ShortcutsConfig, rpc::RpcMessage};

pub(crate) use crate::input::{is_plain_text_input, matches_key_combo, matches_shortcut_bindings};
pub(crate) use crate::ui::{contains_point, cursor_position_in_area};

include!(concat!(env!("OUT_DIR"), "/generated_extensions.rs"));

pub enum ExtensionEventMessage {
    Rpc(crate::rpc::RpcMessage),
    Stdout(String),
    Stderr(String),
}

pub struct ExtensionEvent {
    pub name: String,
    pub message: ExtensionEventMessage,
}

pub struct ExtensionManager {
    extensions: HashMap<String, ExtensionProcess>,
    pub rx: Receiver<ExtensionEvent>,
    tx: Sender<ExtensionEvent>,
}

struct ExtensionProcess {
    child: std::process::Child,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarEffect {
    OpenFile {
        path: PathBuf,
        line_number: Option<usize>,
        focus: bool,
        add_to_open_editors: bool,
    },
    SetStatus(Option<String>),
    SetError(Option<String>),
    FocusTarget,
    SetWorkspacePath(PathBuf),
    SetWorkspaceRoots(Vec<PathBuf>),
    RunCommand {
        pane_id: u32,
        command: String,
    },
}

#[derive(Debug)]
pub enum SidebarCommand {
    ActivateView(String),
    OpenFile {
        path: PathBuf,
        line_number: Option<usize>,
        focus: bool,
        add_to_open_editors: bool,
    },
    RunCommand {
        pane_id: u32,
        command: String,
    },
    SetStatus(String),
    ClearStatus,
    SetError(String),
    ClearError,
    FocusTarget,
    SetWorkspacePath(PathBuf),
    SetWorkspaceRoots(Vec<PathBuf>),
}

pub trait SidebarExtension: Send {
    fn id(&self) -> &'static str;

    fn label(&self) -> &'static str;

    fn command_label(&self) -> String;

    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>>;

    fn scroll(&self) -> usize {
        0
    }

    fn update_viewport(&mut self, _inner: Rect) {}

    fn cursor_position(&self, _inner: Rect) -> Option<Position> {
        None
    }

    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        Vec::new()
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand>;

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand>;

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus, SidebarCommand::ClearError]
    }

    fn persist_state(&self) -> Option<Value> {
        None
    }

    fn restore_state(&mut self, cwd: &Path, state: Option<&Value>);

    fn on_roots_changed(&mut self, _roots: Vec<PathBuf>) {}

    fn on_open_files_changed(&mut self, _files: Vec<PathBuf>) {}

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

pub struct SidebarHost {
    active_view: String,
    nav_selected_view: String,
    view_order: Vec<String>,
    views: BTreeMap<String, SidebarViewHandle>,
    open_files: BTreeSet<PathBuf>,
    workspace_roots: Vec<PathBuf>,
}

enum SidebarWorkerMessage {
    CommandLabel {
        reply: Sender<String>,
    },
    RenderLines {
        inner_width: u16,
        reply: Sender<Vec<Line<'static>>>,
    },
    Scroll {
        reply: Sender<usize>,
    },
    UpdateViewport {
        inner: Rect,
        reply: Sender<()>,
    },
    CursorPosition {
        inner: Rect,
        reply: Sender<Option<Position>>,
    },
    HelpLines {
        config: crate::config::Config,
        reply: Sender<Vec<String>>,
    },
    HandleKey {
        code: KeyCode,
        modifiers: KeyModifiers,
        config: crate::config::Config,
        reply: Sender<Vec<SidebarCommand>>,
    },
    HandleClick {
        inner: Rect,
        column: u16,
        row: u16,
        reply: Sender<Vec<SidebarCommand>>,
    },
    OnActivated {
        reply: Sender<Vec<SidebarCommand>>,
    },
    PersistState {
        reply: Sender<Option<Value>>,
    },
    RestoreState {
        cwd: PathBuf,
        state: Option<Value>,
        reply: Sender<()>,
    },
    OnRootsChanged {
        roots: Vec<PathBuf>,
        reply: Sender<()>,
    },
    OnOpenFilesChanged {
        files: Vec<PathBuf>,
        reply: Sender<()>,
    },
    Shutdown,
}

struct SidebarViewHandle {
    label: String,
    tx: Sender<SidebarWorkerMessage>,
    worker: Option<thread::JoinHandle<()>>,
}

impl SidebarViewHandle {
    fn new(extension: Box<dyn SidebarExtension>) -> Self {
        let id = extension.id().to_string();
        let label = extension.label().to_string();
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || run_sidebar_worker(id, extension, rx));
        Self {
            label,
            tx,
            worker: Some(worker),
        }
    }

    fn request<T: Send + 'static>(
        &self,
        build_message: impl FnOnce(Sender<T>) -> SidebarWorkerMessage,
    ) -> Option<T> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx.send(build_message(reply_tx)).ok()?;
        reply_rx.recv().ok()
    }

    fn command_label(&self) -> String {
        self.request(|reply| SidebarWorkerMessage::CommandLabel { reply })
            .unwrap_or_default()
    }

    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>> {
        self.request(|reply| SidebarWorkerMessage::RenderLines { inner_width, reply })
            .unwrap_or_default()
    }

    fn scroll(&self) -> usize {
        self.request(|reply| SidebarWorkerMessage::Scroll { reply })
            .unwrap_or(0)
    }

    fn update_viewport(&self, inner: Rect) {
        let _ = self.request(|reply| SidebarWorkerMessage::UpdateViewport { inner, reply });
    }

    fn cursor_position(&self, inner: Rect) -> Option<Position> {
        self.request(|reply| SidebarWorkerMessage::CursorPosition { inner, reply })
            .flatten()
    }

    fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        self.request(|reply| SidebarWorkerMessage::HelpLines {
            config: config.clone(),
            reply,
        })
        .unwrap_or_default()
    }

    fn handle_key(
        &self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::HandleKey {
            code,
            modifiers,
            config: config.clone(),
            reply,
        })
        .unwrap_or_default()
    }

    fn handle_click(&self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::HandleClick {
            inner,
            column,
            row,
            reply,
        })
        .unwrap_or_default()
    }

    fn on_activated(&self) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::OnActivated { reply })
            .unwrap_or_default()
    }

    fn persist_state(&self) -> Option<Value> {
        self.request(|reply| SidebarWorkerMessage::PersistState { reply })
            .flatten()
    }

    fn restore_state(&self, cwd: &Path, state: Option<&Value>) {
        let _ = self.request(|reply| SidebarWorkerMessage::RestoreState {
            cwd: cwd.to_path_buf(),
            state: state.cloned(),
            reply,
        });
    }

    fn on_roots_changed(&self, roots: Vec<PathBuf>) {
        let _ = self.request(|reply| SidebarWorkerMessage::OnRootsChanged { roots, reply });
    }

    fn on_open_files_changed(&self, files: Vec<PathBuf>) {
        let _ = self.request(|reply| SidebarWorkerMessage::OnOpenFilesChanged { files, reply });
    }
}

impl Drop for SidebarViewHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(SidebarWorkerMessage::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_sidebar_worker(
    id: String,
    mut extension: Box<dyn SidebarExtension>,
    rx: Receiver<SidebarWorkerMessage>,
) {
    extension_log(&id, "worker thread started");
    while let Ok(message) = rx.recv() {
        match message {
            SidebarWorkerMessage::CommandLabel { reply } => {
                let _ = reply.send(extension.command_label());
            }
            SidebarWorkerMessage::RenderLines { inner_width, reply } => {
                let _ = reply.send(extension.render_lines(inner_width));
            }
            SidebarWorkerMessage::Scroll { reply } => {
                let _ = reply.send(extension.scroll());
            }
            SidebarWorkerMessage::UpdateViewport { inner, reply } => {
                extension.update_viewport(inner);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::CursorPosition { inner, reply } => {
                let _ = reply.send(extension.cursor_position(inner));
            }
            SidebarWorkerMessage::HelpLines { config, reply } => {
                let _ = reply.send(extension.help_lines(&config));
            }
            SidebarWorkerMessage::HandleKey {
                code,
                modifiers,
                config,
                reply,
            } => {
                let _ = reply.send(extension.handle_key(code, modifiers, &config));
            }
            SidebarWorkerMessage::HandleClick {
                inner,
                column,
                row,
                reply,
            } => {
                let _ = reply.send(extension.handle_click(inner, column, row));
            }
            SidebarWorkerMessage::OnActivated { reply } => {
                let _ = reply.send(extension.on_activated());
            }
            SidebarWorkerMessage::PersistState { reply } => {
                let _ = reply.send(extension.persist_state());
            }
            SidebarWorkerMessage::RestoreState { cwd, state, reply } => {
                extension.restore_state(&cwd, state.as_ref());
                let _ = reply.send(());
            }
            SidebarWorkerMessage::OnRootsChanged { roots, reply } => {
                extension.on_roots_changed(roots);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::OnOpenFilesChanged { files, reply } => {
                extension.on_open_files_changed(files);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::Shutdown => break,
        }
    }
    extension_log(&id, "worker thread stopped");
}

pub fn extension_log(id: &str, message: &str) {
    let _ = (|| {
        let dir = std::path::Path::new("temp");
        if !dir.exists() {
            std::fs::create_dir_all(dir)?;
        }
        let path = dir.join(format!("{}.log", id));
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        let ts = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        writeln!(f, "{} {}", ts, message)?;
        Ok::<(), std::io::Error>(())
    })();
}

#[cfg(test)]
mod tests {
    use super::OutputSidebar;
    use super::*;
    use crossterm::event::KeyModifiers;
    use std::fs;
    use std::path::Path;

    #[test]
    fn extension_log_writes_file() {
        let id = "test-ext-log";
        let path = Path::new("temp").join(format!("{}.log", id));
        let _ = fs::remove_file(&path);
        extension_log(id, "hello world");
        let content = fs::read_to_string(&path).expect("log file should exist");
        assert!(content.contains("hello world"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn normalize_sidebar_view_id_trims_and_lowercases() {
        assert_eq!(normalize_sidebar_view_id("  AbC "), "abc");
        assert_eq!(normalize_sidebar_view_id(""), "");
    }

    #[test]
    fn parse_and_match_key_combo_behaviour() {
        let (code, mods) = crate::input::parse_key_combo("ctrl+\\");
        assert_eq!(code, KeyCode::Char('\\'));
        assert!(mods.contains(KeyModifiers::CONTROL));

        assert!(matches_key_combo(
            KeyCode::Char('x'),
            KeyModifiers::ALT,
            "alt+x"
        ));

        assert!(matches_key_combo(
            KeyCode::Char('X'),
            KeyModifiers::NONE,
            "shift+x"
        ));
    }

    #[test]
    fn contains_and_cursor_position_helpers() {
        let area = Rect::new(0, 0, 10, 4);
        assert!(contains_point(area, 0, 0));
        assert!(!contains_point(area, 10, 0));
        let pos = cursor_position_in_area(area, 3, 1, 0).expect("should return pos");
        assert_eq!(pos, Position::new(3, 1));
    }

    #[test]
    fn inject_event_places_event_on_queue() {
        let mgr = ExtensionManager::new();
        mgr.inject_event("x", ExtensionEventMessage::Stdout("o".to_string()));
        let ev = mgr.rx.try_recv().expect("event should be received");
        assert_eq!(ev.name, "x");
        match ev.message {
            ExtensionEventMessage::Stdout(s) => assert_eq!(s, "o"),
            _ => panic!("unexpected message variant"),
        }
    }

    #[test]
    fn output_sidebar_basic_methods() {
        let mut out = OutputSidebar::new_with_view_order(&["a".to_string(), "b".to_string()], None);
        assert_eq!(out.view_count(), 2);
        assert_eq!(out.selected_index(), 0);
        assert_eq!(out.get_selected_id(), Some("a".to_string()));
        out.set_selected_by_id("b");
        assert_eq!(out.selected_index(), 1);
        out.set_scroll(3);
        assert_eq!(out.scroll(), 3);
        let lines = out.list_lines();
        assert!(lines[0].contains("Output"));
    }

    #[test]
    fn sidebar_host_nav_and_activate() {
        let persisted = crate::state::PersistedState::default();
        let cwd = std::path::Path::new("./");
        let mut config = crate::config::Config::default();
        let mut host = SidebarHost::new(cwd, &persisted, &config);

        assert_eq!(host.nav_selected_view_id(), host.active_view_id());

        config.shortcuts.nav_down = crate::config::ShortcutBindings::new(&["j"]);

        let _ = host.handle_nav_key(KeyCode::Char('j'), KeyModifiers::NONE, &config.shortcuts);
        let _ = host.nav_lines();
        let _ = host.nav_command_label();
        let _ = host.active_label();
        let _ = host.help_lines(&config);
    }

    #[test]
    fn sidebar_host_tracks_workspace_context() {
        let persisted = crate::state::PersistedState::default();
        let cwd = std::path::Path::new("./");
        let mut host = SidebarHost::new(cwd, &persisted, &crate::config::Config::default());
        let file = PathBuf::from("main.rs");
        let roots = vec![PathBuf::from("workspace")];

        host.track_open_file(&file, false);
        assert!(!host.has_open_file(&file));

        host.track_open_file(&file, true);
        assert!(host.has_open_file(&file));

        host.set_workspace_roots(roots.clone());
        assert_eq!(host.workspace_roots(), roots.as_slice());

        host.reset(cwd);

        let expected_roots = vec![cwd.to_path_buf()];
        assert!(!host.has_open_file(&file));
        assert_eq!(host.workspace_roots(), expected_roots.as_slice());
    }

    #[test]
    fn output_sidebar_navigation() {
        let mut out =
            OutputSidebar::new_with_view_order(&["a".to_string(), "b".to_string()], Some("a"));
        assert_eq!(out.get_selected_id(), Some("a".to_string()));

        let mut config = crate::config::Config::default();
        config.shortcuts.nav_down = crate::config::ShortcutBindings::new(&["j"]);

        out.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &config);
        assert_eq!(out.selected_index(), 1);
        assert_eq!(out.get_selected_id(), Some("b".to_string()));
    }

    #[test]
    fn is_plain_text_input_behaviour() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }
}

include!("extensions_sidebar_host.rs");
include!("extensions_manager.rs");
include!("extensions_output.rs");

pub fn execute_pipeline_with_env(
    pipeline: &[String],
    initial_arg: Option<String>,
    envs: &HashMap<String, String>,
    cwd: Option<&Path>,
) -> Result<String, String> {
    let mut last_stdout: Option<Vec<u8>> = None;

    for (i, cmd_str) in pipeline.iter().enumerate() {
        let mut cmd_to_run = cmd_str.clone();
        for (k, v) in envs {
            cmd_to_run = cmd_to_run.replace(&format!("${}", k), v);
        }

        let parts =
            shell_words::split(&cmd_to_run).map_err(|e: shell_words::ParseError| e.to_string())?;
        let mut cmd = Command::new(&parts[0]);
        cmd.args(&parts[1..]);
        if let Some(path) = cwd {
            cmd.current_dir(path);
        }

        if i == 0 {
            if let Some(arg) = &initial_arg {
                cmd.arg(arg);
            }
        }

        if let Some(input) = last_stdout {
            cmd.stdin(std::process::Stdio::piped());
            cmd.stdout(std::process::Stdio::piped());
            let mut child = cmd.spawn().map_err(|e: std::io::Error| e.to_string())?;

            use std::io::Write;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(&input)
                    .map_err(|e: std::io::Error| e.to_string())?;
            }

            let output = child
                .wait_with_output()
                .map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        } else {
            cmd.stdout(std::process::Stdio::piped());
            let output = cmd.output().map_err(|e: std::io::Error| e.to_string())?;
            last_stdout = Some(output.stdout);
        }
    }

    Ok(String::from_utf8_lossy(&last_stdout.unwrap_or_default()).to_string())
}
