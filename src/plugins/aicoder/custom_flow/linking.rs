use crossterm::event::{KeyCode, KeyModifiers};

use crate::flow_canvas::edge::LinkSessionMode;
use crate::flow_canvas::engine::CanvasAction;

use super::AddFlowWorkflow;

impl AddFlowWorkflow {
    pub fn connect_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        session_mode: LinkSessionMode,
    ) -> Option<String> {
        let res = self.canvas.connect_with_session(from_id, to_id, session_mode);
        if res.is_some() {
            self.status = format!("Linked [{}] ──► [{}] ({})", from_id, to_id, session_mode.label());
        } else {
            self.status = format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, to_id
            );
        }
        self.autosave();
        res
    }

    pub fn connect(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        let res = self.canvas.connect(from_id, to_id);
        if res.is_some() {
            self.status = format!("Linked [{}] ──► [{}]", from_id, to_id);
        } else {
            self.status = format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, to_id
            );
        }
        self.autosave();
        res
    }

    pub fn link(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    fn apply_link_action(&mut self, action: CanvasAction) -> CanvasAction {
        if let CanvasAction::StatusMessage(ref msg) = action {
            self.status = msg.clone();
            if msg.starts_with("Linked [") {
                self.autosave();
            }
        }
        action
    }

    pub fn start_linking_or_auto_link(&mut self) -> CanvasAction {
        let action = self.canvas.start_linking_or_auto_link();
        self.apply_link_action(action)
    }

    pub fn handle_link_popup_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> CanvasAction {
        let action = self.canvas.handle_link_popup_key(code, modifiers);
        self.apply_link_action(action)
    }

    pub fn disconnect_selected(&mut self) -> Option<(String, bool)> {
        let res = self.canvas.disconnect_selected();
        if let Some((ref title, removed)) = res {
            self.status = if removed {
                format!("Unlinked right-side cards from [{}].", title)
            } else {
                format!("Card [{}] has no right-side connections to unlink.", title)
            };
        } else {
            self.status = "No card selected. Select a card to unlink.".to_string();
        }
        self.autosave();
        res
    }

    pub fn unlink_selected(&mut self) -> Option<(String, bool)> {
        self.disconnect_selected()
    }
}
