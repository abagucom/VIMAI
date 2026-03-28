use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ratatui::{layout::Rect, text::{Line, Span}, style::{Style, Color}};
use crossterm::event::{KeyCode, KeyModifiers};
use std::sync::{Arc, RwLock, OnceLock};

use super::{SidebarCommand, SidebarExtension};

pub const SIDEBAR_EXTENSION_ID: &str = "history_memory";
pub const SIDEBAR_NAV_ORDER: usize = 99; 

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct HistoryStore {
    pub summary: Option<String>,
    pub items: Vec<(String, String)>, 
}

pub static GLOBAL_HISTORY: OnceLock<Arc<RwLock<HistoryStore>>> = OnceLock::new();

pub fn get_global_history() -> Arc<RwLock<HistoryStore>> {
    GLOBAL_HISTORY.get_or_init(|| {
        Arc::new(RwLock::new(HistoryStore::default()))
    }).clone()
}

pub(crate) struct HistoryMemoryExtension {
    _cwd: PathBuf,
    scroll: usize,
}

impl HistoryMemoryExtension {
    pub fn new(cwd: &Path) -> Self {
        Self {
            _cwd: cwd.to_path_buf(),
            scroll: 0,
        }
    }
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    let mut ext = Box::new(HistoryMemoryExtension::new(cwd));
    ext.restore_state(cwd, persisted.sidebar_extension_state.get(SIDEBAR_EXTENSION_ID));
    ext
}

impl SidebarExtension for HistoryMemoryExtension {
    fn id(&self) -> &'static str {
        SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        "history_memory"
    }

    fn command_label(&self) -> String {
        "history".to_string()
    }

    fn render_lines(&self, _width: u16) -> Vec<Line<'static>> {
        let store_ref = get_global_history();
        let store = store_ref.read().unwrap();
        let mut lines = Vec::new();

        lines.push(Line::from(vec![Span::styled("Conversation Summary Memory", Style::default().fg(Color::Yellow))]));
        lines.push(Line::from(""));

        if let Some(s) = store.summary.as_ref() {
            lines.push(Line::from(vec![Span::styled("Current Summary:", Style::default().fg(Color::Cyan))]));
            let summary_str: &str = s;
            for l in summary_str.lines() {
                lines.push(Line::from(format!("  {}", l)));
            }
            lines.push(Line::from(""));
        } else {
            lines.push(Line::from("  No summary yet."));
            lines.push(Line::from(""));
        }

        lines.push(Line::from(vec![Span::styled("Full History:", Style::default().fg(Color::Cyan))]));
        if store.items.is_empty() {
            lines.push(Line::from("  History is empty."));
        } else {
            for (i, (req, resp)) in store.items.iter().enumerate() {
                lines.push(Line::from(vec![Span::styled(format!("Turn {}:", i + 1), Style::default().fg(Color::Magenta))]));
                lines.push(Line::from("User:"));
                let req_str: &str = req;
                for l in req_str.lines() {
                    lines.push(Line::from(format!("  {}", l)));
                }
                lines.push(Line::from("Assistant:"));
                let resp_str: &str = resp;
                for l in resp_str.lines().take(5) {
                    lines.push(Line::from(format!("  {}", l)));
                }
                if resp_str.lines().count() > 5 {
                    lines.push(Line::from("  ..."));
                }
                lines.push(Line::from("---"));
            }
        }

        lines
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        shortcuts: &crate::config::ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        if crate::extensions::matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            self.scroll = self.scroll.saturating_sub(1);
        } else if crate::extensions::matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            self.scroll = self.scroll.saturating_add(1);
        }
        vec![]
    }

    fn handle_click(&mut self, _inner: Rect, _column: u16, _row: u16) -> Vec<SidebarCommand> {
        vec![]
    }

    fn persist_state(&self) -> Option<Value> {
        let store_ref = get_global_history();
        let store = store_ref.read().unwrap();
        serde_json::to_value(&*store).ok()
    }

    fn restore_state(&mut self, _cwd: &Path, state: Option<&Value>) {
        if let Some(val) = state {
            if let Ok(store) = serde_json::from_value::<HistoryStore>(val.clone()) {
                let store_ref = get_global_history();
                let mut global_store = store_ref.write().unwrap();
                *global_store = store;
            }
        }
    }

    fn scroll(&self) -> usize {
        self.scroll
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

pub fn estimate_tokens(text: &str) -> usize {
    let char_count = text.chars().count();
    (char_count + 3) / 4 
}

pub fn update_history(req: String, resp: String) {
    let store_ref = get_global_history();
    let mut store = store_ref.write().unwrap();
    store.items.push((req, resp));
}

pub fn update_summary(summary: String) {
    let store_ref = get_global_history();
    let mut store = store_ref.write().unwrap();
    store.summary = Some(summary);
}

pub fn get_history_content() -> (Option<String>, Vec<(String, String)>) {
    let store_ref = get_global_history();
    let store = store_ref.read().unwrap();
    (store.summary.clone(), store.items.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_tokens_basics() {
        assert_eq!(estimate_tokens("hello"), 2); 
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn history_store_serialization() {
        let mut store = HistoryStore::default();
        store.summary = Some("summary".to_string());
        store.items.push(("q".to_string(), "a".to_string()));
        let val = serde_json::to_value(&store).unwrap();
        let store2: HistoryStore = serde_json::from_value(val).unwrap();
        assert_eq!(store2.summary, Some("summary".to_string()));
        assert_eq!(store2.items.len(), 1);
    }
}
