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
    pub row_to_action: std::sync::Mutex<Vec<usize>>,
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
                shortcut: "Alt+v",
                command: SidebarCommand::SplitVertical,
            },
            LayoutAction {
                label: "Split Pane Horizontally",
                shortcut: "Alt+Space",
                command: SidebarCommand::SplitHorizontal,
            },
            LayoutAction {
                label: "Close Pane",
                shortcut: "Alt+w / Ctrl+w",
                command: SidebarCommand::ClosePane,
            },
            LayoutAction {
                label: "New Tab",
                shortcut: "Alt+t",
                command: SidebarCommand::NewTab,
            },
            LayoutAction {
                label: "Increase Pane Width",
                shortcut: "Alt+Right",
                command: SidebarCommand::ResizeWidthIncrease,
            },
            LayoutAction {
                label: "Decrease Pane Width",
                shortcut: "Alt+Left",
                command: SidebarCommand::ResizeWidthDecrease,
            },
            LayoutAction {
                label: "Increase Pane Height",
                shortcut: "Alt+Up",
                command: SidebarCommand::ResizeHeightIncrease,
            },
            LayoutAction {
                label: "Decrease Pane Height",
                shortcut: "Alt+Down",
                command: SidebarCommand::ResizeHeightDecrease,
            },
            LayoutAction {
                label: "Reset Layout",
                shortcut: "Alt+r",
                command: SidebarCommand::ResetLayout,
            },
        ];

        Self {
            selected: 0,
            actions,
            row_to_action: std::sync::Mutex::new(Vec::new()),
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

    fn row_to_action_index(&self, row: usize) -> Option<usize> {
        if let Ok(map) = self.row_to_action.lock() {
            if let Some(&act_idx) = map.get(row) {
                return Some(act_idx);
            }
        }
        if row < self.actions.len() {
            Some(row)
        } else {
            None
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

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 80 };
        let mut lines = Vec::new();
        let mut row_map = Vec::new();

        for (i, action) in self.actions.iter().enumerate() {
            let marker = if i == self.selected { "> " } else { "  " };
            let prefix = format!("{}{}. ", marker, i + 1);
            let prefix_len = prefix.len();
            let shortcut_label = if !action.shortcut.is_empty() {
                format!("  [{}]", action.shortcut)
            } else {
                String::new()
            };

            let full_line = format!("{}{}{}", prefix, action.label, shortcut_label);
            if full_line.len() <= max_w {
                lines.push(full_line);
                row_map.push(i);
            } else {
                let cont_indent = " ".repeat(prefix_len);
                let label_line = format!("{}{}", prefix, action.label);
                if label_line.len() <= max_w {
                    lines.push(label_line);
                    row_map.push(i);
                    let shortcut_clean = format!("{}{}", cont_indent, shortcut_label.trim_start());
                    lines.push(shortcut_clean);
                    row_map.push(i);
                } else {
                    let words: Vec<&str> = action.label.split_whitespace().collect();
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

                    if !shortcut_label.is_empty() {
                        let shortcut_trimmed = shortcut_label.trim_start();
                        if current_line.len() + 2 + shortcut_trimmed.len() <= max_w {
                            current_line.push_str("  ");
                            current_line.push_str(shortcut_trimmed);
                            lines.push(current_line);
                            row_map.push(i);
                        } else {
                            if !current_line.is_empty() {
                                lines.push(current_line);
                                row_map.push(i);
                            }
                            lines.push(format!("{}{}", cont_indent, shortcut_trimmed));
                            row_map.push(i);
                        }
                    } else if !current_line.is_empty() {
                        lines.push(current_line);
                        row_map.push(i);
                    }
                }
            }
        }

        if let Ok(mut lock) = self.row_to_action.lock() {
            *lock = row_map;
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Color, Modifier, Style};
        use ratatui::text::{Line, Span};

        let lines = self.render_lines(width);
        let selected_act = self.selected;
        let map = self.row_to_action.lock().ok();
        let accent = Color::Rgb(102, 217, 239);
        let focus_fg = Color::Rgb(255, 213, 90);
        let primary_fg = Color::Rgb(236, 241, 248);
        let muted_fg = Color::Rgb(148, 160, 180);
        let sel_bg = Color::Rgb(38, 66, 108);
        let mut styled = Vec::new();

        for (row_idx, line) in lines.into_iter().enumerate() {
            let is_selected_row = if let Some(ref m) = map {
                m.get(row_idx) == Some(&selected_act)
            } else {
                line.starts_with("> ")
            };

            let row_bg = if is_selected_row { Some(sel_bg) } else { None };
            let apply_bg = |s: Style| if let Some(b) = row_bg { s.bg(b) } else { s };
            let mut spans = Vec::new();

            let (body_part, shortcut_part) = if let Some(idx) = line.rfind("  [") {
                (&line[..idx], Some(&line[idx..]))
            } else if line.trim_start().starts_with('[') && line.trim_end().ends_with(']') {
                ("", Some(line.as_str()))
            } else {
                (line.as_str(), None)
            };

            if !body_part.is_empty() {
                if let Some(dot_pos) = body_part.find(". ") {
                    let prefix_end = dot_pos + 2;
                    let (marker_num, label) = body_part.split_at(prefix_end);
                    spans.push(Span::styled(
                        marker_num.to_string(),
                        apply_bg(Style::default().fg(if is_selected_row { focus_fg } else { muted_fg }).add_modifier(Modifier::BOLD)),
                    ));
                    spans.push(Span::styled(
                        label.to_string(),
                        apply_bg(Style::default().fg(if is_selected_row { focus_fg } else { primary_fg }).add_modifier(if is_selected_row { Modifier::BOLD } else { Modifier::empty() })),
                    ));
                } else {
                    spans.push(Span::styled(
                        body_part.to_string(),
                        apply_bg(Style::default().fg(if is_selected_row { focus_fg } else { primary_fg }).add_modifier(if is_selected_row { Modifier::BOLD } else { Modifier::empty() })),
                    ));
                }
            }

            if let Some(sc) = shortcut_part {
                spans.push(Span::styled(
                    sc.to_string(),
                    apply_bg(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                ));
            }

            styled.push(Line::from(spans));
        }
        styled
    }

    fn selected_index(&self) -> Option<usize> {
        if let Ok(map) = self.row_to_action.lock() {
            if let Some(visual_row) = map.iter().position(|&act_idx| act_idx == self.selected) {
                return Some(visual_row);
            }
        }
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
                KeyCode::Up => {
                    if self.selected > 0 {
                        self.selected -= 1;
                    }
                    return Vec::new();
                }
                KeyCode::Down => {
                    self.selected = (self.selected + 1) % self.actions.len();
                    return Vec::new();
                }
                KeyCode::Home => {
                    self.selected = 0;
                    return Vec::new();
                }
                KeyCode::End => {
                    self.selected = self.actions.len().saturating_sub(1);
                    return Vec::new();
                }
                KeyCode::PageUp => {
                    self.selected = self.selected.saturating_sub(4);
                    return Vec::new();
                }
                KeyCode::PageDown => {
                    self.selected = (self.selected + 4).min(self.actions.len().saturating_sub(1));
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

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(&mut self, row: usize, _col: usize, _config: &Config) -> Vec<SidebarCommand> {
        let idx = self.row_to_action_index(row).unwrap_or(row);
        self.select_action(idx)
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

        // Down navigates with arrow
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(1));

        // Up navigates with arrow
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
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

        // Render lines check at width 80 (unwrapped)
        let wide_lines = plugin.render_lines(80);
        assert_eq!(wide_lines.len(), 9);

        // Render lines check at width 40 (wraps item 2)
        let lines = plugin.render_lines(40);
        assert_eq!(lines.len(), 10);
        for line in &lines {
            assert!(line.chars().count() <= 40, "Line exceeds width 40: {:?}", line);
        }
        assert!(lines[0].contains("Split Pane Vertically"));
        assert!(lines[1].contains("Split Pane Horizontally"));
        assert!(lines[2].contains("[Alt+Space]"));

        // Clicking row 1 or row 2 selects SplitHorizontal
        assert_eq!(plugin.handle_click(1, &cfg), vec![SidebarCommand::SplitHorizontal]);
        assert_eq!(plugin.handle_click(2, &cfg), vec![SidebarCommand::SplitHorizontal]);
        assert_eq!(plugin.handle_click(3, &cfg), vec![SidebarCommand::ClosePane]);
    }
}
