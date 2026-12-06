use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::{handle_simple_text_input_key, TextInputAction};
use crate::ui::{navigate_list_index, ListNavMode};

use super::types::ExplorerPlugin;

impl ExplorerPlugin {
    pub(super) fn handle_explorer_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.create_mode.is_some() {
            match handle_simple_text_input_key(&mut self.create_name, code, modifiers, false) {
                TextInputAction::Cancel => {
                    self.create_mode = None;
                    self.create_name.clear();
                }
                TextInputAction::Submit => self.commit_create(),
                TextInputAction::Changed | TextInputAction::None => {}
            }
            return vec![SidebarCommand::Noop];
        }

        if modifiers.is_empty() {
            if code == KeyCode::Home {
                self.selected = 0;
                self.update_last_selected_root();
                return vec![SidebarCommand::Noop];
            }
            if matches!(
                code,
                KeyCode::Up | KeyCode::Down | KeyCode::End | KeyCode::PageUp | KeyCode::PageDown
            ) {
                if let Some(next) = navigate_list_index(
                    self.selected,
                    self.selectable_count(),
                    code,
                    10,
                    ListNavMode::Clamp,
                ) {
                    self.selected = next;
                    self.update_last_selected_root();
                }
                return self.preview_selected_command();
            }

            match code {
                KeyCode::Left | KeyCode::Right => return vec![SidebarCommand::Noop],
                KeyCode::Esc => {
                    self.clear_selected_files();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Enter => return self.execute_by_index(self.selected, config),
                KeyCode::Char(' ') => {
                    if let Some(item) = self.items.get(self.selected) {
                        if item.is_dir {
                            let path = item.path.clone();
                            if !self.expanded.remove(&path) {
                                self.expanded.insert(path);
                            }
                            self.rebuild_tree();
                            return vec![SidebarCommand::Noop];
                        }
                    }
                    return self.toggle_select_file_at(self.selected);
                }
                KeyCode::Char('c') => return self.compare_selected_files(),
                KeyCode::Delete => {
                    self.delete_selected();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('d') => {
                    self.create_auto_dir();
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::Char('n') => {
                    if let Some(path) = self.create_auto_file() {
                        return vec![SidebarCommand::OpenFile {
                            path,
                            line: None,
                            focus: false,
                            add_to_open_editors: false,
                        }];
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::F(2) => {
                    if let Some((path, is_dir)) = self.get_selected_item() {
                        return vec![if is_dir {
                            SidebarCommand::RenameFolder(Some(path))
                        } else {
                            SidebarCommand::RenameFile(Some(path))
                        }];
                    }
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        } else if modifiers == KeyModifiers::SHIFT {
            match code {
                KeyCode::Up | KeyCode::Down => {
                    self.select_file_at(self.selected);
                    if let Some(next) = navigate_list_index(
                        self.selected,
                        self.selectable_count(),
                        code,
                        10,
                        ListNavMode::Clamp,
                    ) {
                        self.selected = next;
                        self.update_last_selected_root();
                    }
                    self.select_file_at(self.selected);
                    return vec![SidebarCommand::Noop];
                }
                _ => {}
            }
        }

        Vec::new()
    }
}
