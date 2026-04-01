impl Default for ExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}
use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, prelude::Position, text::Line};
use serde_json::Value;

use crate::{config::ShortcutsConfig, rpc::RpcMessage};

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

pub trait SidebarExtension {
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
    views: BTreeMap<String, Box<dyn SidebarExtension>>,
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
    use ratatui::widgets::Block;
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
        let (code, mods) = parse_key_combo("ctrl+\\");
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
        let config = crate::config::Config::default();
        let mut host = SidebarHost::new(cwd, &persisted, &config);

        assert_eq!(host.nav_selected_view_id(), host.active_view_id());

        let mut shortcuts = crate::config::ShortcutsConfig::default();
        shortcuts.nav_down = crate::config::ShortcutBindings::new(&["j"]);

        let _ = host.handle_nav_key(KeyCode::Char('j'), KeyModifiers::NONE, &shortcuts);
        let _ = host.nav_lines();
        let _ = host.nav_command_label();
        let _ = host.active_label();
        let _ = host.help_lines(&shortcuts);
    }

    #[test]
    fn output_sidebar_navigation() {
        let mut out =
            OutputSidebar::new_with_view_order(&["a".to_string(), "b".to_string()], Some("a"));
        assert_eq!(out.get_selected_id(), Some("a".to_string()));

        let mut shortcuts = crate::config::ShortcutsConfig::default();
        shortcuts.nav_down = crate::config::ShortcutBindings::new(&["j"]);

        out.handle_key(KeyCode::Char('j'), KeyModifiers::NONE, &shortcuts);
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

impl SidebarHost {
    pub fn new(
        cwd: &Path,
        persisted: &crate::state::PersistedState,
        config: &crate::config::Config,
    ) -> Self {
        let mut host = Self {
            active_view: normalize_sidebar_view_id(&persisted.sidebar_active_view),
            nav_selected_view: normalize_sidebar_view_id(&persisted.sidebar_active_view),
            view_order: Vec::new(),
            views: BTreeMap::new(),
        };

        register_generated_extensions(&mut host, cwd, persisted, config);

        if host.active_view.is_empty() {
            host.active_view = normalize_sidebar_view_id(&config.commands.sidebar_default);
        }

        if !host.views.contains_key(&host.active_view) {
            host.active_view = host.view_order.first().cloned().unwrap_or_default();
        }
        if !host.views.contains_key(&host.nav_selected_view) || host.nav_selected_view.is_empty() {
            host.nav_selected_view = host.active_view.clone();
        }
        host
    }

    fn register(&mut self, extension: Box<dyn SidebarExtension>) {
        let id = extension.id().to_string();
        if !self.view_order.iter().any(|value| value == &id) {
            self.view_order.push(id.clone());
        }
        self.views.insert(id, extension);
    }

    pub fn notify_open_files_changed(&mut self, files: Vec<PathBuf>) {
        for extension in self.views.values_mut() {
            extension.on_open_files_changed(files.clone());
        }
    }

    pub fn notify_roots_changed(&mut self, roots: Vec<PathBuf>) {
        for extension in self.views.values_mut() {
            extension.on_roots_changed(roots.clone());
        }
    }

    pub fn reset(&mut self, cwd: &Path) {
        for extension in self.views.values_mut() {
            extension.restore_state(cwd, None);
        }
        self.active_view = self.view_order.first().cloned().unwrap_or_default();
        self.nav_selected_view = self.active_view.clone();
    }

    pub fn active_view_id(&self) -> &str {
        &self.active_view
    }

    pub fn nav_selected_view_id(&self) -> &str {
        &self.nav_selected_view
    }

    pub fn active_label(&self) -> &str {
        self.current_extension()
            .map(|extension| extension.label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.label())
            })
            .unwrap_or("")
    }

    pub fn nav_command_label(&self) -> String {
        let label = self
            .views
            .get(&self.nav_selected_view)
            .map(|extension| extension.label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.label())
            })
            .unwrap_or("");
        format!("nav {label}")
    }

    pub fn active_command_label(&self) -> String {
        self.current_extension()
            .map(|extension| extension.command_label())
            .or_else(|| {
                self.view_order
                    .first()
                    .and_then(|view_id| self.views.get(view_id))
                    .map(|extension| extension.command_label())
            })
            .unwrap_or_default()
    }

    pub fn nav_lines(&self) -> Vec<String> {
        self.view_order
            .iter()
            .filter_map(|view_id| {
                self.views.get(view_id).map(|extension| {
                    let selected_marker = if view_id == &self.nav_selected_view {
                        ">"
                    } else {
                        " "
                    };
                    let active_marker = if view_id == &self.active_view {
                        "*"
                    } else {
                        " "
                    };
                    format!("{selected_marker}{active_marker} {}", extension.label())
                })
            })
            .collect()
    }

    pub fn active_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.current_extension()
            .map(|extension| extension.render_lines(width))
            .unwrap_or_default()
    }

    pub fn active_scroll(&self) -> usize {
        self.current_extension()
            .map(|extension| extension.scroll())
            .unwrap_or(0)
    }

    pub fn update_active_viewport(&mut self, inner: Rect) {
        if let Some(extension) = self.current_extension_mut() {
            extension.update_viewport(inner);
        }
    }

    pub fn active_cursor_position(&self, inner: Rect) -> Option<Position> {
        self.current_extension()
            .and_then(|extension| extension.cursor_position(inner))
    }

    pub fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &config.shortcuts;
        let mut lines = vec![format!(
            "Nav pane: {} up | {} down | {} opens selected sidebar",
            &shortcuts.nav_up, &shortcuts.nav_down, &shortcuts.nav_open
        )];
        for view_id in &self.view_order {
            if let Some(extension) = self.views.get(view_id) {
                lines.extend(extension.help_lines(config));
            }
        }
        lines
    }

    pub fn handle_nav_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarEffect> {
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            self.move_nav_selection(-1);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            self.move_nav_selection(1);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_page_up) {
            self.move_nav_selection(-5);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_page_down) {
            self.move_nav_selection(5);
            return self.activate_selected_view();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_open) {
            return self.activate_selected_view();
        }
        Vec::new()
    }

    pub fn handle_active_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarEffect> {
        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.handle_key(code, modifiers, config);
        self.resolve_commands(commands)
    }

    pub fn handle_nav_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarEffect> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }

        let selected = row.saturating_sub(inner.y) as usize;
        if let Some(view_id) = self.view_order.get(selected) {
            self.nav_selected_view = view_id.clone();
            return self.activate_selected_view();
        }
        Vec::new()
    }

    pub fn handle_active_click(
        &mut self,
        inner: Rect,
        column: u16,
        row: u16,
    ) -> Vec<SidebarEffect> {
        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.handle_click(inner, column, row);
        self.resolve_commands(commands)
    }

    pub fn persisted_active_view(&self) -> String {
        self.active_view.clone()
    }

    pub fn persisted_extension_state(&self) -> BTreeMap<String, Value> {
        self.view_order
            .iter()
            .filter_map(|view_id| {
                self.views.get(view_id).and_then(|extension| {
                    extension
                        .persist_state()
                        .map(|state| (view_id.clone(), state))
                })
            })
            .collect()
    }

    pub fn view_ids(&self) -> Vec<String> {
        self.view_order.clone()
    }

    pub fn extension<T: 'static>(&self, id: &str) -> Option<&T> {
        self.views
            .get(id)
            .and_then(|extension| extension.as_any().downcast_ref::<T>())
    }

    pub fn extension_mut<T: 'static>(&mut self, id: &str) -> Option<&mut T> {
        self.views
            .get_mut(id)
            .and_then(|extension| extension.as_any_mut().downcast_mut::<T>())
    }

    fn move_nav_selection(&mut self, delta: isize) {
        if self.view_order.is_empty() {
            return;
        }

        let current_index = self
            .view_order
            .iter()
            .position(|view_id| view_id == &self.nav_selected_view)
            .unwrap_or(0) as isize;
        let next_index = (current_index + delta)
            .clamp(0, self.view_order.len().saturating_sub(1) as isize)
            as usize;
        self.nav_selected_view = self.view_order[next_index].clone();
    }

    fn activate_selected_view(&mut self) -> Vec<SidebarEffect> {
        let view_id = self.nav_selected_view.clone();
        self.activate_view(&view_id)
    }

    fn activate_view(&mut self, view_id: &str) -> Vec<SidebarEffect> {
        if !self.views.contains_key(view_id) {
            return Vec::new();
        }

        self.active_view = view_id.to_string();
        self.nav_selected_view = self.active_view.clone();

        let Some(extension) = self.current_extension_mut() else {
            return Vec::new();
        };
        let commands = extension.on_activated();
        self.resolve_commands(commands)
    }

    fn resolve_commands(&mut self, commands: Vec<SidebarCommand>) -> Vec<SidebarEffect> {
        let mut effects = Vec::new();
        let mut pending = commands;

        while let Some(command) = pending.pop() {
            match command {
                SidebarCommand::ActivateView(view_id) => {
                    let mut activation_effects = self.activate_view(&view_id);
                    pending.extend(activation_effects.drain(..).map(sidebar_effect_to_command));
                }
                SidebarCommand::OpenFile {
                    path,
                    line_number,
                    focus,
                } => {
                    effects.push(SidebarEffect::OpenFile {
                        path,
                        line_number,
                        focus,
                    });
                }
                SidebarCommand::SetStatus(message) => {
                    effects.push(SidebarEffect::SetStatus(Some(message)));
                }
                SidebarCommand::ClearStatus => effects.push(SidebarEffect::SetStatus(None)),
                SidebarCommand::SetError(message) => {
                    effects.push(SidebarEffect::SetError(Some(message)));
                }
                SidebarCommand::ClearError => effects.push(SidebarEffect::SetError(None)),
                SidebarCommand::FocusTarget => effects.push(SidebarEffect::FocusTarget),
                SidebarCommand::SetWorkspacePath(path) => {
                    effects.push(SidebarEffect::SetWorkspacePath(path));
                }
                SidebarCommand::SetWorkspaceRoots(roots) => {
                    effects.push(SidebarEffect::SetWorkspaceRoots(roots));
                }
                SidebarCommand::RunCommand { pane_id, command } => {
                    effects.push(SidebarEffect::RunCommand { pane_id, command });
                }
            }
        }

        effects
    }

    fn current_extension(&self) -> Option<&dyn SidebarExtension> {
        self.views.get(&self.active_view).map(Box::as_ref)
    }

    fn current_extension_mut(&mut self) -> Option<&mut (dyn SidebarExtension + '_)> {
        match self.views.get_mut(&self.active_view) {
            Some(extension) => Some(extension.as_mut()),
            None => None,
        }
    }
}

fn sidebar_effect_to_command(effect: SidebarEffect) -> SidebarCommand {
    match effect {
        SidebarEffect::OpenFile {
            path,
            line_number,
            focus,
        } => SidebarCommand::OpenFile {
            path,
            line_number,
            focus,
        },
        SidebarEffect::SetStatus(message) => match message {
            Some(message) => SidebarCommand::SetStatus(message),
            None => SidebarCommand::ClearStatus,
        },
        SidebarEffect::SetError(message) => match message {
            Some(message) => SidebarCommand::SetError(message),
            None => SidebarCommand::ClearError,
        },
        SidebarEffect::FocusTarget => SidebarCommand::FocusTarget,
        SidebarEffect::SetWorkspacePath(path) => SidebarCommand::SetWorkspacePath(path),
        SidebarEffect::SetWorkspaceRoots(roots) => SidebarCommand::SetWorkspaceRoots(roots),
        SidebarEffect::RunCommand { pane_id, command } => {
            SidebarCommand::RunCommand { pane_id, command }
        }
    }
}

fn normalize_sidebar_view_id(value: &str) -> String {
    let normalized = value.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" => String::new(),
        _ => normalized,
    }
}

fn parse_key_combo(combo: &str) -> (KeyCode, KeyModifiers) {
    let mut modifiers = KeyModifiers::empty();
    let mut code = KeyCode::Null;

    for part in combo.split('+') {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" => modifiers.insert(KeyModifiers::CONTROL),
            "alt" => modifiers.insert(KeyModifiers::ALT),
            "shift" => modifiers.insert(KeyModifiers::SHIFT),
            "enter" => code = KeyCode::Enter,
            "esc" | "escape" => code = KeyCode::Esc,
            "tab" => code = KeyCode::Tab,
            "space" => code = KeyCode::Char(' '),
            "up" => code = KeyCode::Up,
            "down" => code = KeyCode::Down,
            "left" => code = KeyCode::Left,
            "right" => code = KeyCode::Right,
            "pagedown" => code = KeyCode::PageDown,
            "pageup" => code = KeyCode::PageUp,
            _ if part.chars().count() == 1 => code = KeyCode::Char(part.chars().next().unwrap()),
            _ => {}
        }
    }
    (code, modifiers)
}

fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, combo: &str) -> bool {
    let mut actual_modifiers = modifiers;
    if let KeyCode::Char(character) = code {
        if character.is_ascii_uppercase()
            || character == '?'
            || character == '{'
            || character == '}'
            || character == '+'
            || character == '|'
        {
            actual_modifiers.insert(KeyModifiers::SHIFT);
        }
    }

    let (target_code, target_modifiers) = parse_key_combo(combo);
    let normalize = |value: KeyCode| match value {
        KeyCode::Char(character) => KeyCode::Char(character.to_ascii_lowercase()),
        _ => value,
    };

    normalize(code) == normalize(target_code) && actual_modifiers == target_modifiers
}

pub(crate) fn matches_shortcut_bindings(
    code: KeyCode,
    modifiers: KeyModifiers,
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| matches_key_combo(code, modifiers, binding))
}

pub(crate) fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

pub(crate) fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    let max_x = area.x.saturating_add(area.width);
    let max_y = area.y.saturating_add(area.height);
    column >= area.x && column < max_x && row >= area.y && row < max_y
}

pub(crate) fn cursor_position_in_area(
    area: Rect,
    column: usize,
    row: usize,
    scroll: usize,
) -> Option<Position> {
    if area.width == 0 || area.height == 0 || row < scroll {
        return None;
    }

    let visible_row = row - scroll;
    if visible_row >= area.height as usize {
        return None;
    }

    let max_column = area.width.saturating_sub(1) as usize;
    Some(Position::new(
        area.x.saturating_add(column.min(max_column) as u16),
        area.y.saturating_add(visible_row as u16),
    ))
}

impl ExtensionManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            extensions: HashMap::new(),
            rx,
            tx,
        }
    }

    pub fn inject_event(&self, name: &str, message: ExtensionEventMessage) {
        let _ = self.tx.send(ExtensionEvent {
            name: name.to_string(),
            message,
        });
    }

    pub fn start_extension(&mut self, name: &str, command_str: &str) -> anyhow::Result<()> {
        let parts: Vec<&str> = command_str.split_whitespace().collect();
        if parts.is_empty() {
            return Err(anyhow::anyhow!("Empty command string"));
        }

        let mut child = Command::new(parts[0])
            .args(&parts[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        if let Some(stdout) = child.stdout.take() {
            let tx = self.tx.clone();
            let name_clone = name.to_string();
            let log_name = name.to_string();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                let mut log_file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(std::path::Path::new("temp").join(format!("{}.log", log_name)))
                    .ok();
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(msg) = serde_json::from_str::<RpcMessage>(&line) {
                        let _ = tx.send(ExtensionEvent {
                            name: name_clone.clone(),
                            message: ExtensionEventMessage::Rpc(msg),
                        });
                    } else {
                        let _ = tx.send(ExtensionEvent {
                            name: name_clone.clone(),
                            message: ExtensionEventMessage::Stdout(line.clone()),
                        });
                    }
                    if let Some(file) = log_file.as_mut() {
                        let _ = writeln!(file, "{}", line);
                    }
                }
            });
        }

        if let Some(stderr) = child.stderr.take() {
            let tx = self.tx.clone();
            let name_clone = name.to_string();
            let log_name = name.to_string();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                let mut log_file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(std::path::Path::new("temp").join(format!("{}.log", log_name)))
                    .ok();
                for line in reader.lines().map_while(Result::ok) {
                    let _ = tx.send(ExtensionEvent {
                        name: name_clone.clone(),
                        message: ExtensionEventMessage::Stderr(line.clone()),
                    });
                    if let Some(file) = log_file.as_mut() {
                        let _ = writeln!(file, "[stderr] {}", line);
                    }
                }
            });
        }

        self.extensions
            .insert(name.to_string(), ExtensionProcess { child });

        Ok(())
    }

    pub fn broadcast_notification(&mut self, notification: &crate::rpc::RpcNotification) {
        if let Ok(json) = serde_json::to_string(notification) {
            let msg = format!("{}\n", json);
            for ext in self.extensions.values_mut() {
                if let Some(stdin) = ext.child.stdin.as_mut() {
                    let _ = stdin.write_all(msg.as_bytes());
                    let _ = stdin.flush();
                }
            }
        }
    }
}

pub struct OutputSidebar {
    view_ids: Vec<String>,
    selected: usize,
    scroll: usize,
}

impl OutputSidebar {
    pub fn new_with_view_order(view_order: &[String], default_id: Option<&str>) -> Self {
        let mut selected = 0;
        if let Some(id) = default_id {
            if let Some(pos) = view_order.iter().position(|v| v == id) {
                selected = pos;
            }
        }
        Self {
            view_ids: view_order.to_vec(),
            selected,
            scroll: 0,
        }
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn set_scroll(&mut self, v: usize) {
        self.scroll = v;
    }

    pub fn view_count(&self) -> usize {
        self.view_ids.len()
    }

    fn selected_id(&self) -> Option<&str> {
        self.view_ids.get(self.selected).map(|s| s.as_str())
    }

    pub fn get_selected_id(&self) -> Option<String> {
        self.view_ids.get(self.selected).cloned()
    }

    pub fn set_view_order(&mut self, view_order: &[String]) {
        self.view_ids = view_order.to_vec();
        if self.selected >= self.view_ids.len() {
            self.selected = 0;
        }
    }

    pub fn list_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push("Output".to_string());
        lines.push("Select extension:".to_string());
        for (i, id) in self.view_ids.iter().enumerate() {
            let marker = if i == self.selected { ">" } else { " " };
            lines.push(format!("{} {}", marker, id));
        }
        lines
    }

    pub fn set_selected_by_id(&mut self, id: &str) {
        if let Some(pos) = self.view_ids.iter().position(|v| v == id) {
            self.selected = pos;
        }
    }

    fn read_logs_for(&self, id: &str) -> Vec<String> {
        let path = std::path::Path::new("temp").join(format!("{}.log", id));
        if let Ok(content) = std::fs::read_to_string(&path) {
            return content.lines().map(|l| l.to_string()).collect();
        }
        Vec::new()
    }

    fn probe_process_stats_for(&self, id: &str) -> Option<(String, String)> {
        if let Ok(psout) = std::process::Command::new("ps")
            .args(["-eo", "pid,cmd"])
            .output()
        {
            if let Ok(txt) = String::from_utf8(psout.stdout) {
                for line in txt.lines() {
                    if line.contains(&format!("--extension-worker {}", id)) {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if let Ok(pid) = parts[0].parse::<u32>() {
                            if let Ok(info) = std::process::Command::new("ps")
                                .args(["-p", &pid.to_string(), "-o", "%cpu,%mem", "--no-headers"])
                                .output()
                            {
                                if let Ok(pss) = String::from_utf8(info.stdout) {
                                    let parts: Vec<&str> = pss.split_whitespace().collect();
                                    if parts.len() >= 2 {
                                        return Some((parts[0].to_string(), parts[1].to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

impl SidebarExtension for OutputSidebar {
    fn id(&self) -> &'static str {
        "output"
    }
    fn label(&self) -> &'static str {
        "Output"
    }
    fn command_label(&self) -> String {
        "output logs".to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        lines.push(Line::from("Output"));
        lines.push(Line::from("Select extension:"));
        for (i, id) in self.view_ids.iter().enumerate() {
            let marker = if i == self.selected { ">" } else { " " };
            lines.push(Line::from(format!("{} {}", marker, id)));
        }
        lines.push(Line::from(""));
        if let Some(sel) = self.selected_id() {
            lines.push(Line::from(format!("Logs for: {}", sel)));
            let logs = self.read_logs_for(sel);
            let start = logs.len().saturating_sub(20);
            for line in logs.into_iter().skip(start) {
                lines.push(Line::from(line));
            }
            if let Some((cpu, mem)) = self.probe_process_stats_for(sel) {
                lines.push(Line::from(format!("CPU: {}%  RAM: {}%", cpu, mem)));
            } else {
                lines.push(Line::from("CPU: N/A  RAM: N/A"));
            }
        }
        lines
    }

    fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &config.shortcuts;
        vec![
            format!("{} up | {} down", &shortcuts.nav_up, &shortcuts.nav_down),
            format!("{} opens selected view", &shortcuts.output_open),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &config.shortcuts;
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            if self.selected > 0 {
                self.selected -= 1;
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            if self.selected + 1 < self.view_ids.len() {
                self.selected += 1;
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.output_open) {
            if let Some(id) = self.selected_id() {
                return vec![SidebarCommand::ActivateView(id.to_string())];
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }
        let rel_row = row.saturating_sub(inner.y) as usize;
        if rel_row >= 2 {
            let idx = rel_row - 2;
            if idx < self.view_ids.len() {
                self.selected = idx;
                if let Some(id) = self.selected_id() {
                    return vec![
                        SidebarCommand::ClearError,
                        SidebarCommand::SetStatus(format!("selected: {}", id)),
                        SidebarCommand::ActivateView(id.to_string()),
                    ];
                }
            }
        }
        Vec::new()
    }

    fn restore_state(&mut self, _cwd: &Path, state: Option<&Value>) {
        if let Some(Value::Array(arr)) = state {
            self.view_ids = arr
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            self.selected = 0;
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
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
