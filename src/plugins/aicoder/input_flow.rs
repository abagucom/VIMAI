use crossterm::event::{KeyCode, KeyModifiers};

use crate::flow_canvas::card::{CardKind, CardPayloadKind};
use crate::flow_canvas::{CanvasAction, DragState};
use crate::plugins::SidebarCommand;

use super::{AiCoderNavTarget, AiCoderPlugin, AiCoderSection};

impl AiCoderPlugin {
    pub(super) fn handle_add_flow_shortcut(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Option<Vec<SidebarCommand>> {
        if self.active_section != AiCoderSection::AddFlow {
            return None;
        }
        Some(match code {
            KeyCode::Esc => {
                self.custom_flow_workflow.canvas.drag_state = DragState::None;
                self.custom_flow_workflow.canvas.selected_card_id = None;
                self.custom_flow_workflow.sync_prompt_from_selected();
                vec![SidebarCommand::SetStatus("Cleared card selection".to_string())]
            }
            KeyCode::Char('e') => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_custom_flow = true;
                self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Flow (Type card prompt and press Enter)".to_string(),
                    ),
                ]
            }
            KeyCode::Char('n') => {
                let (new_id, inside_loop) = self.custom_flow_workflow.add_card_for_context();
                let msg = if inside_loop {
                    format!("Added inner card [{}] inside Loop", new_id)
                } else {
                    format!("Added card [{}] to Add Flow", new_id)
                };
                vec![SidebarCommand::OpenCustomFlowCanvas, SidebarCommand::SetStatus(msg)]
            }
            KeyCode::Char('m') if modifiers.is_empty() => {
                if let Some((loop_id, new_id)) = self.custom_flow_workflow.add_inner_card_for_selection() {
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Added inner card [{}] inside Loop [{}]", new_id, loop_id)),
                    ]
                } else {
                    vec![SidebarCommand::SetStatus("Select a Loop card to add an inner card.".to_string())]
                }
            }
            KeyCode::Char('N') => {
                let fname = self.custom_flow_workflow.new_flow();
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(format!("Created new flow [{}]", fname)),
                ]
            }
            KeyCode::Char('F') => {
                if let Some(fname) = self.custom_flow_workflow.cycle_flow() {
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Switched to flow [{}]", fname)),
                    ]
                } else {
                    vec![SidebarCommand::SetStatus("No saved flows in flows/ directory".to_string())]
                }
            }
            KeyCode::Char('k') => self
                .custom_flow_workflow
                .toggle_selected_card_kind()
                .map(|kind| vec![SidebarCommand::SetStatus(format!("Card kind set to {}", kind.status_display()))])
                .unwrap_or_else(|| vec![SidebarCommand::Noop]),
            KeyCode::Char('f') if modifiers.is_empty() => {
                if let Some(kind) = self.custom_flow_workflow.set_selected_card_kind(CardKind::Loop) {
                    vec![SidebarCommand::SetStatus(format!("Card set to {}", kind.status_display()))]
                } else {
                    let new_id = self.custom_flow_workflow.add_loop_card("", CardPayloadKind::Prompt);
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Added Loop card [{}] to Add Flow", new_id)),
                    ]
                }
            }
            KeyCode::Char('i') | KeyCode::Char('o') => {
                if let Some(kind) = self.custom_flow_workflow.set_selected_card_kind(CardKind::Condition) {
                    vec![SidebarCommand::SetStatus(format!("Card set to {}", kind.status_display()))]
                } else {
                    let new_id = self.custom_flow_workflow.add_condition_card("", CardPayloadKind::Prompt);
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Added If card [{}] to Add Flow", new_id)),
                    ]
                }
            }
            KeyCode::Char('l') | KeyCode::Char('c') => {
                match self.custom_flow_workflow.start_linking_or_auto_link() {
                    CanvasAction::StatusMessage(msg) => vec![SidebarCommand::SetStatus(msg)],
                    _ => vec![SidebarCommand::Noop],
                }
            }
            KeyCode::Char('u') | KeyCode::Char('d') => {
                if let Some((title, removed)) = self.custom_flow_workflow.disconnect_selected() {
                    let msg = if removed {
                        format!("Unlinked right-side cards from [{}].", title)
                    } else {
                        format!("Card [{}] has no right-side connections to unlink.", title)
                    };
                    vec![SidebarCommand::SetStatus(msg)]
                } else {
                    vec![SidebarCommand::SetStatus(
                        "No card selected. Select a card to unlink its right-side cards.".to_string(),
                    )]
                }
            }
            KeyCode::F(2) | KeyCode::Char('R') => {
                if let AiCoderNavTarget::FlowItem(flow_idx) = self.nav_target_at(self.selected) {
                    if let Some(flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                        let fname = flow.filename.clone();
                        self.start_renaming_flow(&fname);
                        return Some(vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!(
                                "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                                fname
                            )),
                        ]);
                    }
                }
                if self.custom_flow_workflow.start_renaming_selected() {
                    vec![SidebarCommand::SetStatus(
                        "Type new card name, press <Enter> to save, <Esc> to cancel".to_string(),
                    )]
                } else {
                    vec![SidebarCommand::SetStatus(
                        "No card selected. Select a card to rename.".to_string(),
                    )]
                }
            }
            KeyCode::F(3) => {
                let cur_name = self
                    .custom_flow_workflow
                    .current_flow_filename
                    .clone()
                    .unwrap_or_else(|| self.custom_flow_workflow.canvas.flow_name.clone());
                self.start_renaming_flow(&cur_name);
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(format!(
                        "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                        cur_name
                    )),
                ]
            }
            KeyCode::Char('t') => self
                .custom_flow_workflow
                .toggle_selected_payload_kind()
                .map(|p| vec![SidebarCommand::SetStatus(format!("Card payload set to {}", p.label()))])
                .unwrap_or_else(|| vec![SidebarCommand::Noop]),
            KeyCode::Char('C') => self
                .custom_flow_workflow
                .toggle_selected_schedule()
                .map(|sched| {
                    let msg = match sched {
                        Some(cron) => format!("Card scheduled: {}", cron),
                        None => "Card schedule disabled".to_string(),
                    };
                    vec![SidebarCommand::SetStatus(msg)]
                })
                .unwrap_or_else(|| vec![SidebarCommand::Noop]),
            KeyCode::Char('a') => {
                self.custom_flow_workflow.rearrange_cards();
                vec![SidebarCommand::SetStatus(
                    "Rearranged cards cleanly in topological layers".to_string(),
                )]
            }
            KeyCode::Char('x') | KeyCode::Delete => match self.custom_flow_workflow.try_delete_selected() {
                Ok(_) => vec![SidebarCommand::SetStatus("Card deleted from Add Flow".to_string())],
                Err(err) => vec![SidebarCommand::SetStatus(err)],
            },
            KeyCode::Char('r') => self.run_active_section(),
            KeyCode::Tab => vec![SidebarCommand::OpenCustomFlowCanvas, SidebarCommand::FocusEditor],
            KeyCode::BackTab => {
                self.custom_flow_workflow.select_prev_card();
                vec![SidebarCommand::Noop]
            }
            _ => return None,
        })
    }
}
