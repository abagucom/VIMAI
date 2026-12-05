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
                KeyCode::Up => {
                    self.scroll_accessibility_help(-1);
                    return;
                }
                KeyCode::Down => {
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
                KeyCode::End => {
                    self.scroll_accessibility_help(10_000);
                    return;
                }
                _ => return,
            }
        }

        // Open Folder in New Window Popup
        if self.open_folder_popup.is_visible {
            let filtered = self.filtered_folder_suggestions();
            let max_sugg = filtered.len();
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
                    self.clamp_open_folder_selection();
                    return;
                }
                KeyCode::Char('u') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.open_folder_popup.input.clear();
                    self.clamp_open_folder_selection();
                    return;
                }
                KeyCode::Up => {
                    if self.open_folder_popup.selected_index > 0 {
                        self.open_folder_popup.selected_index -= 1;
                    }
                    if max_sugg > 0 {
                        self.announce_polite(&format!(
                            "Folder suggestion {} of {}",
                            self.open_folder_popup.selected_index + 1,
                            max_sugg
                        ));
                    }
                    return;
                }
                KeyCode::Down => {
                    if max_sugg > 0 && self.open_folder_popup.selected_index + 1 < max_sugg {
                        self.open_folder_popup.selected_index += 1;
                    }
                    if max_sugg > 0 {
                        self.announce_polite(&format!(
                            "Folder suggestion {} of {}",
                            self.open_folder_popup.selected_index + 1,
                            max_sugg
                        ));
                    }
                    return;
                }
                KeyCode::PageUp => {
                    self.open_folder_popup.selected_index =
                        self.open_folder_popup.selected_index.saturating_sub(5);
                    return;
                }
                KeyCode::PageDown => {
                    if max_sugg > 0 {
                        self.open_folder_popup.selected_index =
                            (self.open_folder_popup.selected_index + 5).min(max_sugg - 1);
                    }
                    return;
                }
                KeyCode::Home => {
                    self.open_folder_popup.selected_index = 0;
                    return;
                }
                KeyCode::End => {
                    if max_sugg > 0 {
                        self.open_folder_popup.selected_index = max_sugg - 1;
                    }
                    return;
                }
                KeyCode::Tab => {
                    if let Some(s) = filtered.get(self.open_folder_popup.selected_index) {
                        self.open_folder_popup.input = s.display().to_string();
                        self.clamp_open_folder_selection();
                    }
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.open_folder_popup.input.push(c);
                    self.clamp_open_folder_selection();
                    return;
                }
                _ => return,
            }
        }

        // Open File Popup
        if self.open_file_popup.is_visible {
            let filtered_count = self.filtered_file_suggestions().len();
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
                    self.clamp_open_file_selection();
                    return;
                }
                KeyCode::Char('u') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.open_file_popup.input.clear();
                    self.clamp_open_file_selection();
                    return;
                }
                KeyCode::Up => {
                    if self.open_file_popup.selected_index > 0 {
                        self.open_file_popup.selected_index -= 1;
                    }
                    if filtered_count > 0 {
                        self.announce_polite(&format!(
                            "File suggestion {} of {}",
                            self.open_file_popup.selected_index + 1,
                            filtered_count
                        ));
                    }
                    return;
                }
                KeyCode::Down => {
                    if filtered_count > 0
                        && self.open_file_popup.selected_index + 1 < filtered_count
                    {
                        self.open_file_popup.selected_index += 1;
                    }
                    if filtered_count > 0 {
                        self.announce_polite(&format!(
                            "File suggestion {} of {}",
                            self.open_file_popup.selected_index + 1,
                            filtered_count
                        ));
                    }
                    return;
                }
                KeyCode::PageUp => {
                    self.open_file_popup.selected_index =
                        self.open_file_popup.selected_index.saturating_sub(5);
                    return;
                }
                KeyCode::PageDown => {
                    if filtered_count > 0 {
                        self.open_file_popup.selected_index =
                            (self.open_file_popup.selected_index + 5).min(filtered_count - 1);
                    }
                    return;
                }
                KeyCode::Home => {
                    self.open_file_popup.selected_index = 0;
                    return;
                }
                KeyCode::End => {
                    if filtered_count > 0 {
                        self.open_file_popup.selected_index = filtered_count - 1;
                    }
                    return;
                }
                KeyCode::Tab => {
                    let filtered = self.filtered_file_suggestions();
                    if let Some(s) = filtered.get(self.open_file_popup.selected_index) {
                        self.open_file_popup.input = s.display().to_string();
                    }
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.open_file_popup.input.push(c);
                    self.clamp_open_file_selection();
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
                KeyCode::Char('u') if modifiers.contains(KeyModifiers::CONTROL) => {
                    self.rename_popup.input.clear();
                    return;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.rename_popup.input.push(c);
                    return;
                }
                _ => return,
            }
        }

        // Help Overlay (WCAG 2.1.2 modal containment + full keyboard scrolling)
        if self.help_visible {
            if crate::input::matches_any_binding(code, modifiers, &self.config.shortcuts.help) {
                self.help_visible = false;
                self.help_scroll_offset = 0;
                self.announce_polite("Closed Shortcuts Help.");
                return;
            }
            match code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.help_visible = false;
                    self.help_scroll_offset = 0;
                    self.announce_polite("Closed Shortcuts Help.");
                    return;
                }
                KeyCode::Char('q') if modifiers.is_empty() => {
                    self.help_visible = false;
                    self.help_scroll_offset = 0;
                    self.announce_polite("Closed Shortcuts Help.");
                    return;
                }
                KeyCode::Up => {
                    self.scroll_shortcut_help(-1);
                    return;
                }
                KeyCode::Down => {
                    self.scroll_shortcut_help(1);
                    return;
                }
                KeyCode::PageUp => {
                    self.scroll_shortcut_help(-10);
                    return;
                }
                KeyCode::PageDown => {
                    self.scroll_shortcut_help(10);
                    return;
                }
                KeyCode::Home => {
                    self.help_scroll_offset = 0;
                    return;
                }
                KeyCode::End => {
                    self.scroll_shortcut_help(10_000);
                    return;
                }
                _ => return,
            }
        }

        // 1. Global Shortcuts
        if self.handle_global_shortcut(code, modifiers) {
            return;
        }

        // 2. Focused Target Input Handling
        self.handle_focused_target_key(code, modifiers);
    }
}

