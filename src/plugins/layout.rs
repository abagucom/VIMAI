use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

pub struct LayoutAction {
    pub label: &'static str,
    pub shortcut: &'static str,
    pub command: SidebarCommand,
}

pub struct LayoutPlugin {
    pub selected: usize,
    pub actions: Vec<LayoutAction>,
}

impl Default for LayoutPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutPlugin {
    pub fn new() -> Self {
        let actions = vec![
            LayoutAction {
                label: "Split Pane Vertically",
                shortcut: "Ctrl+W v",
                command: SidebarCommand::SplitVertical,
            },
            LayoutAction {
                label: "Split Pane Horizontally",
                shortcut: "Ctrl+W s",
                command: SidebarCommand::SplitHorizontal,
            },
            LayoutAction {
                label: "Close Pane",
                shortcut: "Ctrl+W c",
                command: SidebarCommand::ClosePane,
            },
            LayoutAction {
                label: "New Tab",
                shortcut: "Ctrl+W t",
                command: SidebarCommand::NewTab,
            },
            LayoutAction {
                label: "Increase Pane Width",
                shortcut: "Alt+Shift+l",
                command: SidebarCommand::ResizeWidthIncrease,
            },
            LayoutAction {
                label: "Decrease Pane Width",
                shortcut: "Alt+Shift+h",
                command: SidebarCommand::ResizeWidthDecrease,
            },
            LayoutAction {
                label: "Increase Pane Height",
                shortcut: "Alt+Shift+k",
                command: SidebarCommand::ResizeHeightIncrease,
            },
            LayoutAction {
                label: "Decrease Pane Height",
                shortcut: "Alt+Shift+j",
                command: SidebarCommand::ResizeHeightDecrease,
            },
            LayoutAction {
                label: "Reset Layout",
                shortcut: "Alt+Shift+r",
                command: SidebarCommand::ResetLayout,
            },
        ];

        Self {
            selected: 0,
            actions,
        }
    }

    fn select_action(&mut self, index: usize) -> Vec<SidebarCommand> {
        if index < self.actions.len() {
            self.selected = index;
            vec![self.actions[index].command.clone()]
        } else {
            Vec::new()
        }
    }
}

impl SidebarPlugin for LayoutPlugin {
    fn id(&self) -> &'static str {
        "layout"
    }

    fn label(&self) -> &'static str {
        "layout"
    }

    fn icon(&self) -> &'static str {
        "🪟"
    }

    fn command_label(&self) -> String {
        "Layout".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        for (i, action) in self.actions.iter().enumerate() {
            let marker = if i == self.selected { "> " } else { "  " };
            let shortcut_label = if !action.shortcut.is_empty() {
                format!("  [{}]", action.shortcut)
            } else {
                String::new()
            };
            lines.push(format!("{}{}. {}{}", marker, i + 1, action.label, shortcut_label));
        }
        lines
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.select_action(index)
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        if modifiers.is_empty() {
            match code {
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.selected == 0 {
                        self.selected = self.actions.len().saturating_sub(1);
                    } else {
                        self.selected -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.selected = (self.selected + 1) % self.actions.len();
                    return Vec::new();
                }
                KeyCode::Enter => {
                    return self.select_action(self.selected);
                }
                KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                    let idx = (c as usize) - ('1' as usize);
                    return self.select_action(idx);
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.select_action(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_plugin_navigation_and_actions() {
        let mut plugin = LayoutPlugin::new();
        let cfg = Config::default();

        assert_eq!(plugin.id(), "layout");
        assert_eq!(plugin.selected_index(), Some(0));

        // Down navigates
        plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(1));

        // Up navigates
        plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(0));

        // Pressing 1 selects SplitVertical
        let cmds = plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
        assert_eq!(cmds, vec![SidebarCommand::SplitVertical]);

        // Pressing 2 selects SplitHorizontal
        let cmds2 = plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
        assert_eq!(cmds2, vec![SidebarCommand::SplitHorizontal]);

        // Pressing 9 selects ResetLayout
        let cmds9 = plugin.handle_key(KeyCode::Char('9'), KeyModifiers::empty(), &cfg);
        assert_eq!(cmds9, vec![SidebarCommand::ResetLayout]);

        // Render lines check
        let lines = plugin.render_lines(40);
        assert_eq!(lines.len(), 9);
        assert!(lines[0].contains("Split Pane Vertically"));
    }
}
