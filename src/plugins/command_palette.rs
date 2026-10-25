use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::init_script::ensure_init_script;
use crate::plugins::{SidebarCommand, SidebarPlugin};

pub struct CommandPaletteItem {
    pub id: &'static str,
    pub label: &'static str,
    pub command: SidebarCommand,
}

pub struct CommandPalettePlugin {
    pub cwd: PathBuf,
    pub selected: usize,
    pub items: Vec<CommandPaletteItem>,
    /// When Some, we're prompting the user to type a workspace name
    pub save_workspace_input: Option<String>,
}

impl CommandPalettePlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let init_script_path = ensure_init_script(cwd);
        let items = vec![
            CommandPaletteItem {
                id: "open_external_file",
                label: "Open File",
                command: SidebarCommand::OpenExternalFilePicker,
            },
            CommandPaletteItem {
                id: "open_external_dir",
                label: "Open Dir",
                command: SidebarCommand::OpenExternalFolderPicker,
            },
            CommandPaletteItem {
                id: "add_folder_to_workspace",
                label: "Add Folder to Workspace",
                command: SidebarCommand::OpenExternalFolderPicker,
            },
            CommandPaletteItem {
                id: "remove_folder_from_workspace",
                label: "Remove Folder from Workspace",
                command: SidebarCommand::RemoveFolderFromWorkspace(None),
            },
            CommandPaletteItem {
                id: "open_workspace",
                label: "Open Workspace",
                command: SidebarCommand::OpenWorkspacePicker,
            },
            CommandPaletteItem {
                id: "init_script",
                label: "init_script.sh",
                command: SidebarCommand::OpenFile {
                    path: init_script_path,
                    line: None,
                    focus: true,
                    add_to_open_editors: true,
                },
            },
            CommandPaletteItem {
                id: "open_new_window",
                label: "Open New Window",
                command: SidebarCommand::OpenFolderInNewWindow(None),
            },
            CommandPaletteItem {
                id: "rename_file",
                label: "Rename File",
                command: SidebarCommand::RenameFile(None),
            },
            CommandPaletteItem {
                id: "rename_folder",
                label: "Rename Folder",
                command: SidebarCommand::RenameFolder(None),
            },
            CommandPaletteItem {
                id: "new_file",
                label: "New File",
                command: SidebarCommand::CreateFile,
            },
            CommandPaletteItem {
                id: "new_folder",
                label: "New Folder",
                command: SidebarCommand::CreateFolder,
            },
            CommandPaletteItem {
                id: "delete",
                label: "Delete",
                command: SidebarCommand::DeleteSelected,
            },
            CommandPaletteItem {
                id: "restore_deleted",
                label: "Restore Deleted",
                command: SidebarCommand::RestoreDeleted,
            },
            CommandPaletteItem {
                id: "save_workspace",
                label: "Save Workspace",
                command: SidebarCommand::SaveWorkspace(String::new()), // placeholder; handled via input mode
            },
        ];

        Self {
            cwd: cwd.to_path_buf(),
            selected: 0,
            items,
            save_workspace_input: None,
        }
    }

    fn select_item(&mut self, index: usize) -> Vec<SidebarCommand> {
        if index < self.items.len() {
            self.selected = index;
            if self.items[index].id == "save_workspace" {
                // Enter name-input mode instead of firing the command directly
                self.save_workspace_input = Some(String::new());
                return Vec::new();
            }
            vec![self.items[index].command.clone()]
        } else {
            Vec::new()
        }
    }

    pub fn get_init_script_path(&self) -> Option<PathBuf> {
        self.items.iter().find(|it| it.id == "init_script").and_then(|it| {
            if let SidebarCommand::OpenFile { path, .. } = &it.command {
                Some(path.clone())
            } else {
                None
            }
        })
    }

    pub fn get_init_script_preview_lines(&self) -> Vec<String> {
        if let Some(path) = self.get_init_script_path() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let mut lines = Vec::new();
                lines.push("     ┌─ Preview ─────────────────".to_string());
                let mut count = 0;
                for l in content.lines() {
                    let trimmed = l.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    lines.push(format!("     │ {}", trimmed));
                    count += 1;
                    if count >= 3 {
                        break;
                    }
                }
                lines.push("     └───────────────────────────".to_string());
                return lines;
            }
        }
        Vec::new()
    }

    fn row_to_item_index(&self, row: usize) -> Option<usize> {
        let mut cur_row = 0;
        for (i, item) in self.items.iter().enumerate() {
            if cur_row == row {
                return Some(i);
            }
            cur_row += 1;
            if item.id == "init_script" && i == self.selected {
                let preview_len = self.get_init_script_preview_lines().len();
                if row >= cur_row && row < cur_row + preview_len {
                    return Some(i);
                }
                cur_row += preview_len;
            }
        }
        None
    }
}

impl SidebarPlugin for CommandPalettePlugin {
    fn id(&self) -> &'static str {
        "command_palette"
    }

    fn label(&self) -> &'static str {
        "command_palette"
    }

    fn icon(&self) -> &'static str {
        "⚙️"
    }

    fn command_label(&self) -> String {
        "Command Palette".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(ref input) = self.save_workspace_input {
            lines.push(format!("Workspace name: {}_ (Enter save, Esc cancel)", input));
            return lines;
        }
        for (i, item) in self.items.iter().enumerate() {
            let marker = if i == self.selected { "> " } else { "  " };
            if item.id == "init_script" {
                lines.push(format!("{}{}. {}  ▶", marker, i + 1, item.label));
                if i == self.selected {
                    for prev_line in self.get_init_script_preview_lines() {
                        lines.push(prev_line);
                    }
                }
            } else {
                lines.push(format!("{}{}. {}", marker, i + 1, item.label));
            }
        }
        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.select_item(index)
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        // Handle workspace-name input mode
        if let Some(ref mut input) = self.save_workspace_input {
            match code {
                KeyCode::Esc => {
                    self.save_workspace_input = None;
                    return Vec::new();
                }
                KeyCode::Enter => {
                    let name = input.trim().to_string();
                    self.save_workspace_input = None;
                    if name.is_empty() {
                        return vec![SidebarCommand::SaveWorkspace(String::new())];
                    }
                    return vec![SidebarCommand::SaveWorkspace(name)];
                }
                KeyCode::Backspace => {
                    input.pop();
                    return Vec::new();
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    input.push(c);
                    return Vec::new();
                }
                _ => return Vec::new(),
            }
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.selected == 0 {
                        self.selected = self.items.len().saturating_sub(1);
                    } else {
                        self.selected -= 1;
                    }
                    if self.items[self.selected].id == "init_script" {
                        if let Some(path) = self.get_init_script_path() {
                            return vec![SidebarCommand::OpenFile {
                                path,
                                line: None,
                                focus: false,
                                add_to_open_editors: false,
                            }];
                        }
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.selected = (self.selected + 1) % self.items.len();
                    if self.items[self.selected].id == "init_script" {
                        if let Some(path) = self.get_init_script_path() {
                            return vec![SidebarCommand::OpenFile {
                                path,
                                line: None,
                                focus: false,
                                add_to_open_editors: false,
                            }];
                        }
                    }
                    return Vec::new();
                }
                KeyCode::Enter => {
                    return self.select_item(self.selected);
                }
                KeyCode::Char(c) if (c == 'x' || c == 'p' || c == 'r') && self.items[self.selected].id == "init_script" => {
                    if let Some(path) = self.get_init_script_path() {
                        return vec![SidebarCommand::ExecuteScript(path)];
                    }
                }
                KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                    let idx = (c as usize) - ('1' as usize);
                    return self.select_item(idx);
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, _config: &Config) -> Vec<SidebarCommand> {
        let idx = self.row_to_item_index(row).unwrap_or(row);
        self.select_item(idx)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        col: usize,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        if let Some(idx) = self.row_to_item_index(row) {
            if self.items[idx].id == "init_script" && col >= 18 {
                if let Some(path) = self.get_init_script_path() {
                    return vec![SidebarCommand::ExecuteScript(path)];
                }
            }
            self.select_item(idx)
        } else {
            self.select_item(row)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn command_palette_plugin_navigation_and_items() {
        let dir = tempdir().unwrap();
        let cfg = Config::default();
        let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

        assert_eq!(plugin.id(), "command_palette");
        assert_eq!(plugin.selected_index(), Some(0));

        // Down navigates
        plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(1));

        // Up navigates
        plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(0));

        // Items 0..5
        assert_eq!(
            plugin.execute_by_index(0, &cfg),
            vec![SidebarCommand::OpenExternalFilePicker]
        );
        assert_eq!(
            plugin.execute_by_index(1, &cfg),
            vec![SidebarCommand::OpenExternalFolderPicker]
        );
        assert_eq!(
            plugin.execute_by_index(2, &cfg),
            vec![SidebarCommand::OpenExternalFolderPicker]
        );
        assert_eq!(
            plugin.execute_by_index(3, &cfg),
            vec![SidebarCommand::RemoveFolderFromWorkspace(None)]
        );
        assert_eq!(
            plugin.execute_by_index(4, &cfg),
            vec![SidebarCommand::OpenWorkspacePicker]
        );
        let init_cmds = plugin.execute_by_index(5, &cfg);
        assert_eq!(init_cmds.len(), 1);
        match &init_cmds[0] {
            SidebarCommand::OpenFile { path, .. } => {
                assert!(path.to_string_lossy().ends_with("init_script.sh"));
            }
            _ => panic!("Expected OpenFile"),
        }
        assert_eq!(
            plugin.execute_by_index(6, &cfg),
            vec![SidebarCommand::OpenFolderInNewWindow(None)]
        );
        assert_eq!(
            plugin.execute_by_index(7, &cfg),
            vec![SidebarCommand::RenameFile(None)]
        );
        assert_eq!(
            plugin.execute_by_index(8, &cfg),
            vec![SidebarCommand::RenameFolder(None)]
        );
        assert_eq!(
            plugin.execute_by_index(9, &cfg),
            vec![SidebarCommand::CreateFile]
        );
        assert_eq!(
            plugin.execute_by_index(10, &cfg),
            vec![SidebarCommand::CreateFolder]
        );
        assert_eq!(
            plugin.execute_by_index(11, &cfg),
            vec![SidebarCommand::DeleteSelected]
        );
        assert_eq!(
            plugin.execute_by_index(12, &cfg),
            vec![SidebarCommand::RestoreDeleted]
        );

        // Render check
        let lines = plugin.render_lines(40);
        assert_eq!(lines.len(), 14);
        assert!(lines[0].contains("Open File"));
        assert!(lines[6].contains("Open New Window"));
        assert!(lines[7].contains("Rename File"));
        assert!(lines[8].contains("Rename Folder"));
        assert!(lines[9].contains("New File"));
        assert!(lines[10].contains("New Folder"));
        assert!(lines[11].contains("Delete"));
        assert!(lines[12].contains("Restore Deleted"));
        assert!(lines[13].contains("Save Workspace"));
    }
}
