pub mod navigation;
pub mod shortcuts;

use crossterm::event::{KeyCode, KeyModifiers};
use super::types::VimaiApp;

impl VimaiApp {
    pub fn handle_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        // 0. Modal Dialogs: Accessibility & WCAG Help Popup
        if self.accessibility_help_popup.is_visible {
            match code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.close_accessibility_help();
                    return;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.scroll_accessibility_help(-1);
                    return;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.scroll_accessibility_help(1);
                    return;
                }
                KeyCode::PageUp => {
                    self.scroll_accessibility_help(-10);
                    return;
                }
                KeyCode::PageDown => {
                    self.scroll_accessibility_help(10);
                    return;
                }
                KeyCode::Home => {
                    self.accessibility_help_popup.scroll_offset = 0;
                    return;
                }
                _ => return,
            }
        }

        // Open Folder in New Window Popup
        if self.open_folder_popup.is_visible {
            match code {
                KeyCode::Esc => {
                    self.close_open_folder_popup();
                    return;
                }
                KeyCode::Enter => {
                    self.confirm_open_folder_popup();
                    return;
                }
                KeyCode::Backspace => {
                    self.open_folder_popup.input.pop();
                    return;
                }
                KeyCode::Up => {
                    if self.open_folder_popup.selected_index > 0 {
                        self.open_folder_popup.selected_index -= 1;
                    }
                    return;
                }
                KeyCode::Down => {
                    if !self.open_folder_popup.suggestions.is_empty()
                        && self.open_folder_popup.selected_index + 1
                            < self.open_folder_popup.suggestions.len()
                    {
                        self.open_folder_popup.selected_index += 1;
                    }
                    return;
                }
                KeyCode::Tab => {
                    if let Some(s) = self
                        .open_folder_popup
                        .suggestions
                        .get(self.open_folder_popup.selected_index)
                    {
                        self.open_folder_popup.input = s.display().to_string();
                    }
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.open_folder_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

        // Open File Popup
        if self.open_file_popup.is_visible {
            match code {
                KeyCode::Esc => {
                    self.close_open_file_popup();
                    return;
                }
                KeyCode::Enter => {
                    self.confirm_open_file_popup();
                    return;
                }
                KeyCode::Backspace => {
                    self.open_file_popup.input.pop();
                    return;
                }
                KeyCode::Up => {
                    if self.open_file_popup.selected_index > 0 {
                        self.open_file_popup.selected_index -= 1;
                    }
                    return;
                }
                KeyCode::Down => {
                    if !self.open_file_popup.suggestions.is_empty()
                        && self.open_file_popup.selected_index + 1
                            < self.open_file_popup.suggestions.len()
                    {
                        self.open_file_popup.selected_index += 1;
                    }
                    return;
                }
                KeyCode::Tab => {
                    let filtered: Vec<&std::path::PathBuf> = if self.open_file_popup.input.trim().is_empty() {
                        self.open_file_popup.suggestions.iter().collect()
                    } else {
                        let query = self.open_file_popup.input.trim().to_lowercase();
                        self.open_file_popup
                            .suggestions
                            .iter()
                            .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
                            .collect()
                    };
                    if let Some(s) = filtered.get(self.open_file_popup.selected_index) {
                        self.open_file_popup.input = s.display().to_string();
                    }
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.open_file_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

        // Rename Popup
        if self.rename_popup.is_visible {
            match code {
                KeyCode::Esc => {
                    self.close_rename_popup();
                    return;
                }
                KeyCode::Enter => {
                    self.confirm_rename_popup();
                    return;
                }
                KeyCode::Backspace => {
                    self.rename_popup.input.pop();
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.rename_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

        // Help Overlay
        if self.help_visible && (code == KeyCode::Esc || (code == KeyCode::Char('q') && modifiers.is_empty())) {
            self.help_visible = false;
            return;
        }

        // 1. Global Shortcuts
        if self.handle_global_shortcut(code, modifiers) {
            return;
        }

        // 2. Focused Target Input Handling
        self.handle_focused_target_key(code, modifiers);
    }
}

