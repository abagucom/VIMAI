use crossterm::event::{KeyCode, KeyModifiers};

use crate::flow_canvas::CanvasAction;
use crate::plugins::SidebarCommand;
use crate::shared::{
    handle_multiline_prompt_key, handle_simple_text_input_key, PromptBufferMut, PromptKeyAction,
    TextInputAction,
};

use super::AiCoderPlugin;

impl AiCoderPlugin {
    pub(super) fn handle_editing_ask_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        wrap_w: usize,
    ) -> Vec<SidebarCommand> {
        match code {
            KeyCode::Enter if modifiers.contains(KeyModifiers::CONTROL) => {
                self.ask_insert_char('\n');
                return vec![SidebarCommand::Noop];
            }
            KeyCode::PageUp => {
                for _ in 0..5 {
                    self.ask_move_up(wrap_w);
                }
                return vec![SidebarCommand::Noop];
            }
            KeyCode::PageDown => {
                for _ in 0..5 {
                    self.ask_move_down(wrap_w);
                }
                return vec![SidebarCommand::Noop];
            }
            KeyCode::Char('a') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.ask_move_home(wrap_w);
                return vec![SidebarCommand::Noop];
            }
            KeyCode::Char('e') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.ask_move_end(wrap_w);
                return vec![SidebarCommand::Noop];
            }
            KeyCode::Char('l') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.clear_session();
                return vec![SidebarCommand::SetStatus(
                    "AI Coder: Session history cleared (New session started)".to_string(),
                )];
            }
            _ => {}
        }

        let mut buf = PromptBufferMut {
            text: &mut self.ask_input,
            cursor: &mut self.ask_cursor,
        };
        match handle_multiline_prompt_key(&mut buf, code, modifiers, wrap_w.saturating_sub(2)) {
            PromptKeyAction::Cancel => {
                self.is_editing_ask = false;
                self.selected = 4;
                vec![SidebarCommand::Noop]
            }
            PromptKeyAction::Submit => {
                if self.ask_input.trim_end().is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Question cannot be empty. Please enter a question.".to_string(),
                    )];
                }
                self.is_editing_ask = true;
                self.run_active_section()
            }
            PromptKeyAction::Changed | PromptKeyAction::None => vec![SidebarCommand::Noop],
        }
    }

    pub(super) fn handle_editing_custom_flow_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        wrap_w: usize,
    ) -> Vec<SidebarCommand> {
        if code == KeyCode::Enter && modifiers.contains(KeyModifiers::CONTROL) {
            self.custom_flow_insert_char('\n');
            return vec![SidebarCommand::Noop];
        }

        let mut buf = PromptBufferMut {
            text: &mut self.custom_flow_workflow.prompt_input,
            cursor: &mut self.custom_flow_cursor,
        };
        match handle_multiline_prompt_key(&mut buf, code, modifiers, wrap_w.saturating_sub(2)) {
            PromptKeyAction::Cancel => {
                self.is_editing_custom_flow = false;
                self.selected = 0;
                vec![SidebarCommand::Noop]
            }
            PromptKeyAction::Submit => {
                self.is_editing_custom_flow = false;
                self.run_active_section()
            }
            PromptKeyAction::Changed => {
                self.custom_flow_workflow.sync_prompt_to_selected();
                vec![SidebarCommand::Noop]
            }
            PromptKeyAction::None => vec![SidebarCommand::Noop],
        }
    }

    pub(super) fn handle_canvas_modal_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Option<Vec<SidebarCommand>> {
        if self.custom_flow_workflow.canvas.is_renaming() {
            return Some(
                match handle_simple_text_input_key(
                    &mut self.custom_flow_workflow.canvas.rename_input,
                    code,
                    modifiers,
                    false,
                ) {
                    TextInputAction::Cancel => {
                        self.custom_flow_workflow.cancel_rename();
                        vec![SidebarCommand::SetStatus("Rename cancelled".to_string())]
                    }
                    TextInputAction::Submit => self
                        .custom_flow_workflow
                        .confirm_rename()
                        .map(|title| vec![SidebarCommand::SetStatus(format!("Renamed card to [{}]", title))])
                        .unwrap_or_else(|| vec![SidebarCommand::Noop]),
                    TextInputAction::Changed | TextInputAction::None => vec![SidebarCommand::Noop],
                },
            );
        }

        if self.custom_flow_workflow.canvas.is_linking() {
            return Some(
                match self.custom_flow_workflow.handle_link_popup_key(code, modifiers) {
                    CanvasAction::StatusMessage(msg) => vec![SidebarCommand::SetStatus(msg)],
                    _ => vec![SidebarCommand::Noop],
                },
            );
        }

        if self.is_renaming_flow {
            return Some(
                match handle_simple_text_input_key(
                    &mut self.flow_rename_input,
                    code,
                    modifiers,
                    false,
                ) {
                    TextInputAction::Cancel => {
                        self.cancel_renaming_flow();
                        vec![SidebarCommand::SetStatus("Flow rename cancelled".to_string())]
                    }
                    TextInputAction::Submit => {
                        if let Some(new_title) = self.confirm_renaming_flow() {
                            vec![
                                SidebarCommand::OpenCustomFlowCanvas,
                                SidebarCommand::SetStatus(format!("Renamed flow to [{}]", new_title)),
                            ]
                        } else {
                            vec![SidebarCommand::SetStatus("Flow rename cancelled".to_string())]
                        }
                    }
                    TextInputAction::Changed | TextInputAction::None => vec![SidebarCommand::Noop],
                },
            );
        }

        None
    }
}
