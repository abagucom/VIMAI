pub mod aicoder;
pub mod command_palette;
pub mod explorer;
pub mod file_search;
pub mod git;
pub mod layout;
pub mod search;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarCommand {
    Noop,
    FocusEditor,
    FocusSidebarNav,
    ActivateView(String),
    OpenFile {
        path: PathBuf,
        line: Option<usize>,
        focus: bool,
        add_to_open_editors: bool,
    },
    CompareFiles(Vec<PathBuf>),
    OpenWorkspacePicker,
    OpenExternalFilePicker,
    OpenExternalFolderPicker,
    OpenFolderInNewWindow(Option<PathBuf>),
    RemoveExternal,
    RemoveFolderFromWorkspace(Option<PathBuf>),
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    NewTab,
    NewFileTab,
    SaveFile,
    SaveFileAs(PathBuf),
    ResizeWidthIncrease,
    ResizeWidthDecrease,
    ResizeHeightIncrease,
    ResizeHeightDecrease,
    ResetLayout,
    SetStatus(String),
    ClearStatus,
    FocusTarget,
    SetWorkspaceRoots(Vec<PathBuf>),
    RenameFile(Option<PathBuf>),
    RenameFolder(Option<PathBuf>),
    CreateFile,
    CreateFolder,
    DeleteSelected,
    RestoreDeleted,
    SaveWorkspace(String),
    ToggleAccessibility,
    ToggleHighContrast,
    ToggleScreenReader,
    ShowAccessibilityHelp,
    TogglePaneExpand,
    OpenFlowCanvas,
    OpenCustomFlowCanvas,
    CloseFlowCanvas,
    RunFlowPipeline,
    ScrollSidebar(i32),
}

pub trait SidebarPlugin: Send {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn command_label(&self) -> String;
    fn render_lines(&self, width: u16) -> Vec<String>;
    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_lines(width)
            .into_iter()
            .map(ratatui::text::Line::from)
            .collect()
    }
    fn selected_index(&self) -> Option<usize>;
    fn set_selected_index(&mut self, _index: usize) {}
    fn scroll_by(&mut self, _delta: i32) {}
    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand>;
    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand>;
    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand>;
    fn handle_click_at(
        &mut self,
        row: usize,
        _col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_click(row, config)
    }
    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus]
    }
    fn on_deactivated(&mut self) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn on_roots_changed(&mut self, _roots: &[PathBuf]) {}
    fn get_selected_path(&self) -> Option<PathBuf> {
        None
    }
    fn selected_files(&self) -> &[PathBuf] {
        &[]
    }
    fn toggle_selection_at(&mut self, _row: usize) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn execute_file_action(&mut self, _action_id: &str) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn set_workspace_name(&mut self, _name: Option<String>) {}
    fn set_active_file(&mut self, _path: Option<&Path>) {}
    fn current_branch(&self) -> Option<String> {
        None
    }
    fn poll_events(&mut self) -> bool {
        false
    }
    fn custom_flow_canvas(&self) -> Option<&crate::flow_canvas::AgentFlowCanvas> {
        None
    }
    fn custom_flow_canvas_mut(&mut self) -> Option<&mut crate::flow_canvas::AgentFlowCanvas> {
        None
    }
    fn autosave_custom_flow(&mut self) {}
}

pub struct SidebarHost {
    pub plugins: Vec<Box<dyn SidebarPlugin>>,
    pub active_view_id: String,
}

impl SidebarHost {
    pub fn new(cwd: &Path, config: &Config) -> Self {
        let plugins: Vec<Box<dyn SidebarPlugin>> = vec![
            Box::new(explorer::ExplorerPlugin::new(cwd, config)),
            Box::new(search::SearchPlugin::new(cwd)),
            Box::new(file_search::FileSearchPlugin::new(cwd)),
            Box::new(git::GitPlugin::new(cwd)),
            Box::new(aicoder::AiCoderPlugin::new(cwd, config)),
            Box::new(layout::LayoutPlugin::new()),
            Box::new(command_palette::CommandPalettePlugin::new(cwd, config)),
        ];

        let active_view_id = if plugins.iter().any(|p| p.id() == config.commands.pane1_left) {
            config.commands.pane1_left.clone()
        } else if plugins
            .iter()
            .any(|p| p.id() == config.commands.sidebar_default)
        {
            config.commands.sidebar_default.clone()
        } else {
            "aicoder".to_string()
        };

        Self {
            plugins,
            active_view_id,
        }
    }

    pub fn get_all_plugin_ids(&self) -> Vec<String> {
        self.plugins.iter().map(|p| p.id().to_string()).collect()
    }

    pub fn get_active_view_id(&self) -> &str {
        &self.active_view_id
    }

    pub fn get_active_view(&self) -> Option<&dyn SidebarPlugin> {
        self.plugins
            .iter()
            .find(|p| p.id() == self.active_view_id)
            .map(|b| b.as_ref())
    }

    pub fn get_active_view_mut(&mut self) -> Option<&mut Box<dyn SidebarPlugin>> {
        self.plugins
            .iter_mut()
            .find(|p| p.id() == self.active_view_id)
    }

    pub fn get_plugin(&self, id: &str) -> Option<&dyn SidebarPlugin> {
        self.plugins
            .iter()
            .find(|p| p.id() == id)
            .map(|b| b.as_ref())
    }

    pub fn get_plugin_mut(&mut self, id: &str) -> Option<&mut Box<dyn SidebarPlugin>> {
        self.plugins.iter_mut().find(|p| p.id() == id)
    }

    pub fn current_branch(&self) -> Option<String> {
        self.plugins.iter().find_map(|p| p.current_branch())
    }

    pub fn activate_view(&mut self, id: &str) -> Vec<SidebarCommand> {
        if self.plugins.iter().any(|p| p.id() == id) {
            let mut cmds = Vec::new();
            if self.active_view_id != id {
                if let Some(plugin) = self.get_active_view_mut() {
                    cmds.extend(plugin.on_deactivated());
                }
                self.active_view_id = id.to_string();
            }
            if let Some(plugin) = self.get_active_view_mut() {
                cmds.extend(plugin.on_activated());
            }
            return cmds;
        }
        Vec::new()
    }

    pub fn render_active_lines(&self, width: u16) -> Vec<String> {
        if let Some(plugin) = self.get_active_view() {
            plugin.render_lines(width)
        } else {
            Vec::new()
        }
    }

    pub fn render_active_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        if let Some(plugin) = self.get_active_view() {
            plugin.render_styled_lines(width)
        } else {
            Vec::new()
        }
    }

    pub fn render_accessible_styled_lines(
        &self,
        width: u16,
        a11y: &crate::config::AccessibilityConfig,
    ) -> Vec<ratatui::text::Line<'static>> {
        let lines = self.render_active_styled_lines(width);
        adapt_lines_for_accessibility(lines, a11y)
    }

    pub fn set_selected_index(&mut self, index: usize) {
        if let Some(p) = self.get_active_view_mut() {
            p.set_selected_index(index);
        }
    }

    pub fn scroll_by(&mut self, delta: i32) {
        if let Some(p) = self.get_active_view_mut() {
            p.scroll_by(delta);
        }
    }

    pub fn notify_roots_changed(&mut self, roots: &[PathBuf]) {
        for plugin in &mut self.plugins {
            plugin.on_roots_changed(roots);
        }
    }

    pub fn notify_workspace_name(&mut self, name: Option<String>) {
        for plugin in &mut self.plugins {
            plugin.set_workspace_name(name.clone());
        }
    }

    pub fn notify_active_file(&mut self, file: Option<&Path>) {
        for plugin in &mut self.plugins {
            plugin.set_active_file(file);
        }
    }

    pub fn poll_events(&mut self) -> bool {
        let mut had_event = false;
        for plugin in &mut self.plugins {
            if plugin.poll_events() {
                had_event = true;
            }
        }
        had_event
    }
}

/// Adapts styled sidebar lines for High-Contrast AAA, Screen-Reader outline, and semantic role labels.
pub fn adapt_lines_for_accessibility(
    lines: Vec<ratatui::text::Line<'static>>,
    a11y: &crate::config::AccessibilityConfig,
) -> Vec<ratatui::text::Line<'static>> {
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};

    if !a11y.is_active() {
        return lines;
    }

    let hc = a11y.high_contrast;
    let sr = a11y.screen_reader_mode;
    let roles = a11y.uses_roles();

    lines
        .into_iter()
        .map(|line| {
            let full_text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            let trimmed = full_text.trim();
            let is_separator = !trimmed.is_empty()
                && trimmed.chars().all(|c| c == '─' || c == '━' || c == '═');

            if sr && is_separator {
                let style = line
                    .spans
                    .first()
                    .map(|s| s.style)
                    .unwrap_or_default()
                    .fg(Color::White);
                return Line::from(Span::styled("---".to_string(), style));
            }

            let is_selected_row = full_text.trim_start().starts_with("> ");
            let mut out_spans: Vec<Span<'static>> = line
                .spans
                .into_iter()
                .map(|mut span| {
                    if hc {
                        if let Some(fg) = span.style.fg {
                            span.style = span.style.fg(crate::ui::upgrade_fg_for_high_contrast(fg));
                        }
                        if let Some(bg) = span.style.bg {
                            if bg != Color::Black && bg != Color::Yellow && bg != Color::White {
                                span.style = span.style.bg(Color::Black);
                            }
                        }
                        if is_selected_row {
                            span.style = span.style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
                        }
                    }
                    if sr {
                        let cleaned = span
                            .content
                            .replace('│', " ")
                            .replace('├', " ")
                            .replace('└', " ")
                            .replace('─', "-");
                        span.content = cleaned.into();
                    }
                    span
                })
                .collect();

            if roles && is_selected_row && !full_text.contains("[SELECTED]") {
                out_spans.push(Span::styled(
                    " [SELECTED]",
                    Style::default()
                        .fg(if hc { Color::Yellow } else { Color::Cyan })
                        .add_modifier(Modifier::BOLD),
                ));
            }

            Line::from(out_spans)
        })
        .collect()
}

