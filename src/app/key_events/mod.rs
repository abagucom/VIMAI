pub mod focus;
pub mod navigation;
pub mod popups;
pub mod shortcuts;

use crossterm::event::{KeyCode, KeyModifiers};

use super::types::VimaiApp;

impl VimaiApp {
    pub fn handle_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if self.handle_modal_key_event(code, modifiers) {
            return;
        }
        if self.handle_global_shortcut(code, modifiers) {
            return;
        }
        self.handle_focused_target_key(code, modifiers);
    }
}
