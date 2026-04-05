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
    _config: &crate::config::Config,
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
    fn help_lines(&self, _config: &crate::config::Config) -> Vec<String> {
        vec![format!("History: {}/{} to navigate, {} to open file, x to remove", _config.shortcuts.nav_down, _config.shortcuts.nav_up, _config.shortcuts.nav_open)]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &config.shortcuts;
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
    use std::path::Path;
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::layout::Rect;

    use std::sync::Mutex;
    static TEST_MUTEX: Mutex<()> = Mutex::new(());

    fn fresh_store() -> std::sync::MutexGuard<'static, ()> {
        let guard = TEST_MUTEX.lock().unwrap();
        let store_ref = get_global_history();
        let mut store = store_ref.write().unwrap();
        *store = HistoryStore::default();
        guard
    }

    // ── estimate_tokens ────────────────────────────────────────────────────────

    #[test]
    fn estimate_tokens_basics() {
        assert_eq!(estimate_tokens("hello"), 2);
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);     // (4+3)/4 = 1
        assert_eq!(estimate_tokens("abcde"), 2);    // (5+3)/4 = 2
    }

    #[test]
    fn estimate_tokens_larger_strings() {
        let s = "a".repeat(400);
        assert_eq!(estimate_tokens(&s), 100); // (400+3)/4 = 100
    }

    // ── HistoryStore serialization ──────────────────────────────────────────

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

    #[test]
    fn history_store_default_is_empty() {
        let store = HistoryStore::default();
        assert!(store.summary.is_none());
        assert!(store.items.is_empty());
    }

    // ── Global history helpers ─────────────────────────────────────────────

    #[test]
    fn update_history_appends_items() {
        let _guard = fresh_store();
        update_history("request1".to_string(), "response1".to_string());
        update_history("request2".to_string(), "response2".to_string());
        let (_, items) = get_history_content();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0, "request1");
        assert_eq!(items[1].1, "response2");
    }

    #[test]
    fn update_summary_sets_summary() {
        let _guard = fresh_store();
        update_summary("this is the summary".to_string());
        let (summary, _) = get_history_content();
        assert_eq!(summary, Some("this is the summary".to_string()));
    }

    #[test]
    fn get_history_content_returns_both_fields() {
        let _guard = fresh_store();
        update_summary("s".to_string());
        update_history("q".to_string(), "a".to_string());
        let (summary, items) = get_history_content();
        assert_eq!(summary, Some("s".to_string()));
        assert_eq!(items.len(), 1);
    }

    // ── HistoryMemoryExtension::new ────────────────────────────────────────

    #[test]
    fn new_extension_has_zero_scroll() {
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        assert_eq!(ext.scroll(), 0);
    }

    // ── render_lines ──────────────────────────────────────────────────────

    #[test]
    fn render_lines_contains_header() {
        let _guard = fresh_store();
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let lines = ext.render_lines(80);
        let combined: String = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
        assert!(combined.contains("Conversation Summary Memory"));
    }

    #[test]
    fn render_lines_shows_no_summary_message_when_empty() {
        let _guard = fresh_store();
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let lines = ext.render_lines(80);
        let combined: String = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
        assert!(combined.contains("No summary yet"));
    }

    #[test]
    fn render_lines_shows_summary_when_set() {
        let _guard = fresh_store();
        update_summary("great summary here".to_string());
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let lines = ext.render_lines(80);
        let combined: String = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
        assert!(combined.contains("great summary here"));
    }

    #[test]
    fn render_lines_shows_history_items() {
        let _guard = fresh_store();
        update_history("my question".to_string(), "my answer".to_string());
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let lines = ext.render_lines(80);
        let combined: String = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
        assert!(combined.contains("my question"));
        assert!(combined.contains("my answer"));
    }

    #[test]
    fn render_lines_shows_empty_history_when_no_items() {
        let _guard = fresh_store();
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let lines = ext.render_lines(80);
        let combined: String = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
        assert!(combined.contains("History is empty"));
    }

    // ── handle_key ────────────────────────────────────────────────────────

    #[test]
    fn handle_key_nav_up_decrements_scroll() {
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        ext.scroll = 5;
        let config = crate::config::Config::default();
        // nav_up decrements scroll
        ext.handle_key(KeyCode::Up, KeyModifiers::NONE, &config);
        assert_eq!(ext.scroll, 4);
    }

    #[test]
    fn handle_key_nav_down_increments_scroll() {
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let config = crate::config::Config::default();
        ext.handle_key(KeyCode::Down, KeyModifiers::NONE, &config);
        assert_eq!(ext.scroll, 1);
    }

    #[test]
    fn handle_key_nav_up_does_not_underflow() {
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        ext.scroll = 0;
        let config = crate::config::Config::default();
        ext.handle_key(KeyCode::Up, KeyModifiers::NONE, &config);
        assert_eq!(ext.scroll, 0);
    }

    // ── handle_click ──────────────────────────────────────────────────────

    #[test]
    fn handle_click_returns_empty_commands() {
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let inner = Rect::new(0, 0, 80, 40);
        let effects = ext.handle_click(inner, 5, 5);
        assert!(effects.is_empty());
    }

    // ── persist_state & restore_state ────────────────────────────────────

    #[test]
    fn persist_state_serializes_current_global_store() {
        let _guard = fresh_store();
        update_summary("saved summary".to_string());
        update_history("q".to_string(), "a".to_string());
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        let persisted = ext.persist_state();
        assert!(persisted.is_some());
        let val = persisted.unwrap();
        let store: HistoryStore = serde_json::from_value(val).unwrap();
        assert_eq!(store.summary, Some("saved summary".to_string()));
        assert_eq!(store.items.len(), 1);
    }

    #[test]
    fn restore_state_loads_persisted_data_into_global_store() {
        let _guard = fresh_store();
        let old_state = serde_json::json!({
            "summary": "restored summary",
            "items": [["request", "response"]]
        });
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        ext.restore_state(Path::new("/tmp"), Some(&old_state));
        let (summary, items) = get_history_content();
        assert_eq!(summary, Some("restored summary".to_string()));
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn restore_state_with_none_is_a_noop() {
        let _guard = fresh_store();
        update_summary("keep me".to_string());
        let mut ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        ext.restore_state(Path::new("/tmp"), None);
        let (summary, _) = get_history_content();
        assert_eq!(summary, Some("keep me".to_string()));
    }

    // ── id / label checks ─────────────────────────────────────────────────

    #[test]
    fn id_and_label_return_correct_values() {
        let ext = HistoryMemoryExtension::new(Path::new("/tmp"));
        assert_eq!(ext.id(), SIDEBAR_EXTENSION_ID);
        assert_eq!(ext.label(), "history_memory");
        assert_eq!(ext.command_label(), "history");
    }
}
