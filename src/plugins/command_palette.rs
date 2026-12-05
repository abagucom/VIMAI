use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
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
    pub row_to_item: std::sync::Mutex<Vec<usize>>,
}

impl CommandPalettePlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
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
            CommandPaletteItem {
                id: "accessibility_help",
                label: "Accessibility Help & WCAG Guide (F1)",
                command: SidebarCommand::ShowAccessibilityHelp,
            },
            CommandPaletteItem {
                id: "toggle_accessibility",
                label: "Toggle Accessibility Mode",
                command: SidebarCommand::ToggleAccessibility,
            },
            CommandPaletteItem {
                id: "toggle_high_contrast",
                label: "Toggle High Contrast (WCAG AAA)",
                command: SidebarCommand::ToggleHighContrast,
            },
            CommandPaletteItem {
                id: "toggle_screen_reader",
                label: "Toggle Screen Reader Mode",
                command: SidebarCommand::ToggleScreenReader,
            },
            CommandPaletteItem {
                id: "open_flow_canvas",
                label: "Open Flow (Parallel & Sequential DAG)",
                command: SidebarCommand::OpenFlowCanvas,
            },
        ];

        Self {
            cwd: cwd.to_path_buf(),
            selected: 0,
            items,
            save_workspace_input: None,
            row_to_item: std::sync::Mutex::new(Vec::new()),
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

    fn row_to_item_index(&self, row: usize) -> Option<usize> {
        if let Ok(map) = self.row_to_item.lock() {
            if let Some(&item_idx) = map.get(row) {
                return Some(item_idx);
            }
        }
        if row < self.items.len() {
            Some(row)
        } else {
            None
        }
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

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 80 };
        let mut lines = Vec::new();
        let mut row_map = Vec::new();

        if let Some(ref input) = self.save_workspace_input {
            let full = format!("Workspace name: {}_ (Enter save, Esc cancel)", input);
            if full.len() <= max_w {
                lines.push(full);
                row_map.push(0);
            } else {
                lines.push(format!("Workspace name: {}_", input));
                lines.push("  (Enter save, Esc cancel)".to_string());
                row_map.push(0);
                row_map.push(0);
            }
            if let Ok(mut lock) = self.row_to_item.lock() {
                *lock = row_map;
            }
            return lines;
        }

        for (i, item) in self.items.iter().enumerate() {
            let marker = if i == self.selected { "> " } else { "  " };
            let prefix = format!("{}{}. ", marker, i + 1);
            let prefix_len = prefix.len();
            let full_line = format!("{}{}", prefix, item.label);

            if full_line.len() <= max_w {
                lines.push(full_line);
                row_map.push(i);
            } else {
                let cont_indent = " ".repeat(prefix_len);
                let words: Vec<&str> = item.label.split_whitespace().collect();
                let mut current_line = prefix.clone();

                for word in words {
                    if current_line == prefix {
                        current_line.push_str(word);
                    } else if current_line.len() + 1 + word.len() <= max_w {
                        current_line.push(' ');
                        current_line.push_str(word);
                    } else {
                        lines.push(current_line);
                        row_map.push(i);
                        current_line = format!("{}{}", cont_indent, word);
                    }
                }
                if !current_line.is_empty() {
                    lines.push(current_line);
                    row_map.push(i);
                }
            }
        }

        if let Ok(mut lock) = self.row_to_item.lock() {
            *lock = row_map;
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let lines = self.render_lines(width);
        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let sel_bg = Color::Rgb(38, 66, 108);

        if self.save_workspace_input.is_some() {
            return lines
                .into_iter()
                .map(|l| {
                    Line::from(Span::styled(
                        l,
                        Style::default().fg(accent).add_modifier(Modifier::BOLD),
                    ))
                })
                .collect();
        }

        let selected_item = self.selected;
        let map = self.row_to_item.lock().ok();
        let mut styled = Vec::new();

        for (row_idx, line) in lines.into_iter().enumerate() {
            let is_selected_row = if let Some(ref m) = map {
                m.get(row_idx) == Some(&selected_item)
            } else {
                line.starts_with("> ")
            };

            let row_bg = if is_selected_row { Some(sel_bg) } else { None };
            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
            let label_style = apply_bg(
                Style::default()
                    .fg(if is_selected_row { focus_fg } else { primary_fg })
                    .add_modifier(if is_selected_row { Modifier::BOLD } else { Modifier::empty() }),
            );

            let mut spans = Vec::new();
            if let Some(dot_pos) = line.find(". ") {
                let prefix_end = dot_pos + 2;
                let (marker_num, rest) = line.split_at(prefix_end);
                spans.push(Span::styled(
                    marker_num.to_string(),
                    apply_bg(Style::default().fg(if is_selected_row { focus_fg } else { muted_fg }).add_modifier(Modifier::BOLD)),
                ));
                if let Some(paren_pos) = rest.rfind(" (") {
                    let (title, tag) = rest.split_at(paren_pos);
                    spans.push(Span::styled(title.to_string(), label_style));
                    spans.push(Span::styled(
                        tag.to_string(),
                        apply_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                    ));
                } else {
                    spans.push(Span::styled(rest.to_string(), label_style));
                }
            } else {
                spans.push(Span::styled(line, label_style));
            }
            styled.push(Line::from(spans));
        }
        styled
    }

    fn selected_index(&self) -> Option<usize> {
        if let Ok(map) = self.row_to_item.lock() {
            if let Some(visual_row) = map.iter().position(|&item_idx| item_idx == self.selected) {
                return Some(visual_row);
            }
        }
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
                KeyCode::Up => {
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down => {
                    self.selected = (self.selected + 1) % self.items.len();
                    return Vec::new();
                }
                KeyCode::Home => {
                    self.selected = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    self.selected = self.items.len().saturating_sub(1);
                    return Vec::new();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(6);
                    return Vec::new();
                }
                KeyCode::PageDown => {
                    self.selected = (self.selected + 6).min(self.items.len().saturating_sub(1));
                    return Vec::new();
                }
                KeyCode::Enter => {
                    return self.select_item(self.selected);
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

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        _col: usize,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        let idx = self.row_to_item_index(row).unwrap_or(row);
        self.select_item(idx)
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

        // Down navigates with arrow
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(1));

        // Up navigates with arrow
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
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
        assert_eq!(
            plugin.execute_by_index(5, &cfg),
            vec![SidebarCommand::OpenFolderInNewWindow(None)]
        );
        assert_eq!(
            plugin.execute_by_index(6, &cfg),
            vec![SidebarCommand::RenameFile(None)]
        );
        assert_eq!(
            plugin.execute_by_index(7, &cfg),
            vec![SidebarCommand::RenameFolder(None)]
        );
        assert_eq!(
            plugin.execute_by_index(8, &cfg),
            vec![SidebarCommand::CreateFile]
        );
        assert_eq!(
            plugin.execute_by_index(9, &cfg),
            vec![SidebarCommand::CreateFolder]
        );
        assert_eq!(
            plugin.execute_by_index(10, &cfg),
            vec![SidebarCommand::DeleteSelected]
        );
        assert_eq!(
            plugin.execute_by_index(11, &cfg),
            vec![SidebarCommand::RestoreDeleted]
        );
        assert_eq!(
            plugin.execute_by_index(13, &cfg),
            vec![SidebarCommand::ShowAccessibilityHelp]
        );
        assert_eq!(
            plugin.execute_by_index(14, &cfg),
            vec![SidebarCommand::ToggleAccessibility]
        );
        assert_eq!(
            plugin.execute_by_index(15, &cfg),
            vec![SidebarCommand::ToggleHighContrast]
        );
        assert_eq!(
            plugin.execute_by_index(16, &cfg),
            vec![SidebarCommand::ToggleScreenReader]
        );
        assert_eq!(
            plugin.execute_by_index(17, &cfg),
            vec![SidebarCommand::OpenFlowCanvas]
        );

        // Render check at width 80 (no wrap needed)
        let wide_lines = plugin.render_lines(80);
        assert_eq!(wide_lines.len(), 18);

        // Render check at width 40 (word wraps item 14 and item 18)
        let lines = plugin.render_lines(40);
        assert_eq!(lines.len(), 20);
        for line in &lines {
            assert!(line.chars().count() <= 40, "Line exceeds width 40: {:?}", line);
        }
        assert!(lines[0].contains("Open File"));
        assert!(lines[5].contains("Open New Window"));
        assert!(lines[6].contains("Rename File"));
        assert!(lines[7].contains("Rename Folder"));
        assert!(lines[8].contains("New File"));
        assert!(lines[9].contains("New Folder"));
        assert!(lines[10].contains("Delete"));
        assert!(lines[11].contains("Restore Deleted"));
        assert!(lines[12].contains("Save Workspace"));
        assert!(lines[13].contains("Accessibility Help & WCAG Guide"));
        assert!(lines[14].contains("(F1)"));
        assert!(lines[15].contains("Toggle Accessibility Mode"));
        assert!(lines[16].contains("Toggle High Contrast"));
        assert!(lines[17].contains("Toggle Screen Reader Mode"));
        assert!(lines[18].contains("Open Flow"));

        // Clicking either line 13 or line 14 triggers Accessibility Help
        assert_eq!(plugin.handle_click(13, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
        assert_eq!(plugin.handle_click(14, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
        assert_eq!(plugin.handle_click(15, &cfg), vec![SidebarCommand::ToggleAccessibility]);
        assert_eq!(plugin.handle_click(18, &cfg), vec![SidebarCommand::OpenFlowCanvas]);
        assert_eq!(plugin.handle_click(19, &cfg), vec![SidebarCommand::OpenFlowCanvas]);
    }
}
