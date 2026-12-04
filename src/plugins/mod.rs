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

