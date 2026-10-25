use std::path::Path;

use crate::layout::{resize_focused, SplitDirection};
use crate::plugins::SidebarCommand;
use super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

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
                self.ensure_editor_running();
                if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                    if Self::is_session_editor(session) {
                        let _ = session.write_bytes(b"\x1b:setlocal swapfile\r");
                    }
                }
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
            SidebarCommand::ExecuteScript(path) => {
                self.execute_script_in_terminal(&path);
            }
            SidebarCommand::OpenWorkspacePicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenExternalFilePicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
            }
            SidebarCommand::OpenExternalFolderPicker => {
                self.sidebar_host.activate_view("explorer");
                self.focused = "sidebar".to_string();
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
            SidebarCommand::ResizeWidthIncrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, 0.05, SplitDirection::Vertical);
            }
            SidebarCommand::ResizeWidthDecrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, -0.05, SplitDirection::Vertical);
            }
            SidebarCommand::ResizeHeightIncrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, 0.05, SplitDirection::Horizontal);
            }
            SidebarCommand::ResizeHeightDecrease => {
                let id = self.get_active_pane_id();
                resize_focused(&mut self.layout, id, -0.05, SplitDirection::Horizontal);
            }
            SidebarCommand::ResetLayout => self.reset_layout(),
            SidebarCommand::SetStatus(msg) => self.status_message = Some(msg),
            SidebarCommand::ClearStatus => self.status_message = None,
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
                    plugin.execute_file_action("create-file")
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
                    plugin.execute_file_action("create-dir")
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
        }
    }

    pub fn execute_script_in_terminal(&mut self, path: &Path) {
        let mut leaf_ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut leaf_ids);
        let terminal_pane = if self.panes.contains_key(&SECONDARY_PANE_ID) {
            SECONDARY_PANE_ID
        } else {
            leaf_ids
                .into_iter()
                .find(|&id| id != PRIMARY_PANE_ID)
                .unwrap_or(SECONDARY_PANE_ID)
        };

        let session_alive = self
            .panes
            .get_mut(&terminal_pane)
            .map(|s| s.is_alive())
            .unwrap_or(false);

        if !session_alive {
            let env_map = crate::init_script::load_env_file(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            if let Ok(s) = crate::session::PaneSession::new(
                terminal_pane,
                "bash",
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                self.panes.insert(terminal_pane, s);
            }
        }

        let cmd = format!("bash \"{}\"\r", path.display());
        if let Some(session) = self.panes.get_mut(&terminal_pane) {
            let _ = session.write_bytes(cmd.as_bytes());
            self.focused = terminal_pane.to_string();
            self.status_message = Some(format!(
                "Executing {} in terminal pane {}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                terminal_pane
            ));
        }
    }
}

