use std::path::Path;

use crate::layout::SplitDirection;
use crate::plugins::SidebarCommand;
use super::types::{PRIMARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub fn remove_folder_from_workspace(&mut self, target: Option<&Path>) {
        if self.workspace_roots.len() <= 1 {
            self.status_message = Some("Workspace must contain at least one folder".to_string());
            return;
        }

        let removed = if let Some(target_path) = target {
            if let Some(pos) = self
                .workspace_roots
                .iter()
                .position(|r| r == target_path || target_path.starts_with(r))
            {
                Some(self.workspace_roots.remove(pos))
            } else {
                Some(self.workspace_roots.pop().unwrap())
            }
        } else {
            Some(self.workspace_roots.pop().unwrap())
        };

        if let Some(ref r) = removed {
            let name = r.file_name().unwrap_or_default().to_string_lossy();
            let display_name = if name.is_empty() {
                r.to_string_lossy()
            } else {
                name
            };
            self.status_message = Some(format!("Removed '{}' from workspace", display_name));
        }

        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
    }

    pub fn apply_sidebar_command(&mut self, cmd: SidebarCommand) {
        match cmd {
            SidebarCommand::Noop => {}
            SidebarCommand::FocusEditor => {
                self.on_focus_editor();
                self.focused = PRIMARY_PANE_ID.to_string();
            }
            SidebarCommand::FocusSidebarNav => {
                self.focused = "sidebarNav".to_string();
            }
            SidebarCommand::ActivateView(id) => {
                let cmds = self.sidebar_host.activate_view(&id);
                self.focused = "sidebar".to_string();
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::OpenFile { path, line, focus, .. } => {
                self.open_file_in_editor_with_focus(&path, line, focus);
            }
            SidebarCommand::CompareFiles(paths) => {
                self.compare_files_in_editor(&paths);
            }
            SidebarCommand::OpenWorkspacePicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenExternalFilePicker => {
                self.show_open_file_popup();
            }
            SidebarCommand::OpenExternalFolderPicker => {
                self.show_open_folder_popup();
            }
            SidebarCommand::OpenFolderInNewWindow(folder) => {
                if let Some(path) = folder {
                    self.open_folder_in_new_window(&path);
                } else {
                    self.show_open_folder_popup();
                }
            }
            SidebarCommand::RemoveExternal => {
                self.remove_folder_from_workspace(None);
            }
            SidebarCommand::RemoveFolderFromWorkspace(target) => {
                let actual_target = target.or_else(|| {
                    self.sidebar_host
                        .get_plugin("explorer")
                        .and_then(|p| p.get_selected_path())
                });
                self.remove_folder_from_workspace(actual_target.as_deref());
            }
            SidebarCommand::SplitVertical => self.split_active_pane(SplitDirection::Vertical),
            SidebarCommand::SplitHorizontal => self.split_active_pane(SplitDirection::Horizontal),
            SidebarCommand::ClosePane => self.close_focused_pane(),
            SidebarCommand::NewTab => self.add_new_tab(),
            SidebarCommand::NewFileTab => self.new_file_in_editor(),
            SidebarCommand::SaveFile => self.save_file_in_editor(),
            SidebarCommand::SaveFileAs(target) => self.save_file_as_in_editor(&target),
            SidebarCommand::ResizeWidthIncrease => self.resize_pane_width(0.01),
            SidebarCommand::ResizeWidthDecrease => self.resize_pane_width(-0.01),
            SidebarCommand::ResizeHeightIncrease => self.resize_pane_height(0.01),
            SidebarCommand::ResizeHeightDecrease => self.resize_pane_height(-0.01),
            SidebarCommand::ResetLayout => self.reset_layout(),
            SidebarCommand::SetStatus(msg) => {
                self.announce(&msg);
                self.status_message = Some(msg);
            }
            SidebarCommand::ClearStatus => self.status_message = None,
            SidebarCommand::ToggleAccessibility => self.toggle_accessibility_mode(),
            SidebarCommand::ToggleHighContrast => self.toggle_high_contrast(),
            SidebarCommand::ToggleScreenReader => self.toggle_screen_reader(),
            SidebarCommand::ShowAccessibilityHelp => self.show_accessibility_help(),
            SidebarCommand::TogglePaneExpand => self.toggle_pane_expand(),
            SidebarCommand::FocusTarget => self.focus_next_pane(),
            SidebarCommand::SetWorkspaceRoots(roots) => {
                self.workspace_roots = roots.clone();
                self.sidebar_host.notify_roots_changed(&roots);
            }
            SidebarCommand::RenameFile(target) => {
                self.show_rename_popup(target, Some(false));
            }
            SidebarCommand::RenameFolder(target) => {
                self.show_rename_popup(target, Some(true));
            }
            SidebarCommand::CreateFile => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("create-auto-file")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::CreateFolder => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("create-auto-dir")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::DeleteSelected => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("delete")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::RestoreDeleted => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
                let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
                    plugin.execute_file_action("restore")
                } else {
                    Vec::new()
                };
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
            }
            SidebarCommand::SaveWorkspace(name) => {
                let saved_name = if name.is_empty() { None } else { Some(name.clone()) };
                self.workspace_name = saved_name.clone();
                self.sidebar_host.notify_workspace_name(saved_name);
                let display = if name.is_empty() {
                    "Workspace name cleared".to_string()
                } else {
                    format!("Workspace saved as '{}'", name)
                };
                self.status_message = Some(display);
            }
            SidebarCommand::OpenFlowCanvas => {
                let prev_focused = self.focused.clone();
                let was_sidebar = self.focused == crate::app::types::NAV_PANE_ID.to_string()
                    || self.focused == "sidebar"
                    || self.focused == crate::app::types::ICONS_PANE_ID.to_string()
                    || self.focused == "sidebarNav"
                    || self.focused == "0"
                    || self.focused == "1";
                self.open_default_flow_canvas();
                if was_sidebar {
                    self.focused = prev_focused;
                }
            }
            SidebarCommand::OpenCustomFlowCanvas => {
                let prev_focused = self.focused.clone();
                let was_sidebar = self.focused == crate::app::types::NAV_PANE_ID.to_string()
                    || self.focused == "sidebar"
                    || self.focused == crate::app::types::ICONS_PANE_ID.to_string()
                    || self.focused == "sidebarNav"
                    || self.focused == "0"
                    || self.focused == "1";
                self.open_custom_flow_canvas();
                if was_sidebar {
                    self.focused = prev_focused;
                }
            }
            SidebarCommand::CloseFlowCanvas => {
                self.close_flow_canvas();
            }
            SidebarCommand::RunFlowPipeline => {
                let prev_focused = self.focused.clone();
                let was_sidebar = self.focused == crate::app::types::NAV_PANE_ID.to_string() || self.focused == "sidebar";
                self.open_flow_canvas();
                self.active_flow_canvas_mut().start_pipeline();
                if was_sidebar {
                    self.focused = prev_focused;
                }
            }
            SidebarCommand::ScrollSidebar(delta) => {
                let total = self.get_sidebar_total_lines(40);
                let max_scroll = total.saturating_sub(1);
                self.scroll_sidebar(delta, max_scroll);
            }
        }
    }
}

