// VIMAI Search Extension - Pipeline Based
use std::{
    any::Any,
    path::{Path, PathBuf},
    collections::HashMap,
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    contains_point, cursor_position_in_area, execute_pipeline_with_env, explorer::EXPLORER_SIDEBAR_EXTENSION_ID,
    SidebarCommand, SidebarExtension,
};

pub const SEARCH_SIDEBAR_EXTENSION_ID: &str = "search";
pub const SIDEBAR_NAV_ORDER: usize = 10;

pub const SEARCH_MAX_RESULTS: usize = 300;
pub const SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const SEARCH_HEADER_LINES: usize = 6;
pub const SEARCH_PROMPT_PREFIX: &str = "search: ";

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SearchFlagsConfig {
    pub case_insensitive: String,
    pub whole_word: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SearchCommandsConfig {
    pub search: Vec<String>,
    pub replace: Vec<String>,
    pub replace_all: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SearchConfig {
    pub commands: SearchCommandsConfig,
    pub flags: SearchFlagsConfig,
}

impl Default for SearchFlagsConfig {
    fn default() -> Self {
        Self {
            case_insensitive: "-i".to_string(),
            whole_word: "-w".to_string(),
        }
    }
}

impl Default for SearchCommandsConfig {
    fn default() -> Self {
        Self {
            search: vec![
                "grep $FLAGS -rnE \"$QUERY\" .".to_string(),
                "head -n 300".to_string(),
            ],
            replace: vec!["sed -i \"s/$QUERY/$REPLACEMENT/g\" \"$FILE\"".to_string()],
            replace_all: vec![
                "grep $FLAGS -lRE \"$QUERY\" .".to_string(),
                "xargs sed -i \"s/$QUERY/$REPLACEMENT/g\"".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub relative_path: String,
    pub line_number: usize,
    pub column: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub query: String,
    pub results: Vec<SearchMatch>,
    pub selected: usize,
    pub scroll: usize,
    pub searched: bool,
    pub replacement: String,
    pub whole_word: bool,
    pub case_sensitive: bool,
    pub preserve_case: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSearchState {
    #[serde(default)]
    query: String,
    #[serde(default)]
    replacement: String,
    #[serde(default)]
    whole_word: bool,
    #[serde(default)]
    case_sensitive: bool,
    #[serde(default)]
    preserve_case: bool,
}

pub struct SearchSidebar {
    cwd: PathBuf,
    pub(crate) state: SearchState,
    focus: usize,
    config: SearchConfig,
}

pub(crate) fn create_extension(
    cwd: &Path,
    persisted: &crate::state::PersistedState,
    config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
    let search_config = if let Some(config_val) = config.extension_configs.get(SEARCH_SIDEBAR_EXTENSION_ID) {
        serde_json::from_value(config_val.clone()).unwrap_or_default()
    } else {
        SearchConfig::default()
    };
    let s = SearchSidebar::new(
        cwd,
        persisted
            .sidebar_extension_state
            .get(SEARCH_SIDEBAR_EXTENSION_ID),
        search_config,
    );
    crate::extensions::extension_log(SEARCH_SIDEBAR_EXTENSION_ID, "initialized");
    Box::new(s)
}

impl SearchSidebar {
    fn replace_selected(&mut self, all: bool) -> Vec<SidebarCommand> {
        let mut replaced = 0;
        let mut errors = Vec::new();

        let mut envs = build_search_envs(
            &self.state.query,
            &self.state.replacement,
            self.state.case_sensitive,
            self.state.whole_word,
            &self.config.flags,
        );

        if all {
            if self.config.commands.replace_all.is_empty() {
                return vec![SidebarCommand::SetError("No replace_all command configured in vimai.toml".to_string())];
            }
            match execute_pipeline_with_env(&self.config.commands.replace_all, None, &envs, Some(&self.cwd)) {
                Ok(_) => replaced = 1, 
                Err(e) => errors.push(format!("Failed to replace all: {}", e)),
            }
        } else {
            let Some(m) = self.state.results.get(self.state.selected) else {
                return vec![SidebarCommand::SetError("No result selected".to_string())];
            };
            if self.config.commands.replace.is_empty() {
                return vec![SidebarCommand::SetError("No replace command configured in vimai.toml".to_string())];
            }
            envs.insert("FILE".to_string(), m.path.to_string_lossy().to_string());
            match execute_pipeline_with_env(&self.config.commands.replace, None, &envs, Some(&self.cwd)) {
                Ok(_) => replaced = 1,
                Err(e) => errors.push(format!("Failed to replace in {}: {}", m.relative_path, e)),
            }
        }

        if replaced > 0 {
            self.refresh_results();
        }
        let mut cmds = Vec::new();
        if replaced > 0 {
            cmds.push(SidebarCommand::SetStatus("Replace operation completed".to_string()));
        }
        if !errors.is_empty() {
            cmds.push(SidebarCommand::SetError(errors.join(", ")));
        }
        cmds
    }
    

    
    pub fn new(cwd: &Path, persisted: Option<&Value>, config: SearchConfig) -> Self {
        let mut sidebar = Self {
            cwd: cwd.to_path_buf(),
            state: SearchState::default(),
            focus: 3, 
            config,
        };
        sidebar.restore_state(cwd, persisted);
        sidebar
    }

    fn refresh_results(&mut self) -> Vec<SidebarCommand> {
        refresh_search(&self.cwd, &mut self.state, &self.config);
        if self.state.query.trim().is_empty() {
            return vec![SidebarCommand::ClearStatus];
        }

        vec![SidebarCommand::SetStatus(format!(
            "search: {} result(s) for '{}'",
            self.state.results.len(),
            self.state.query.trim()
        ))]
    }

    fn move_selection(&mut self, delta: isize) {
        if self.state.results.is_empty() {
            self.state.selected = 0;
            return;
        }
        let max_index = self.state.results.len().saturating_sub(1) as isize;
        self.state.selected = (self.state.selected as isize + delta).clamp(0, max_index) as usize;
    }

    fn open_selected_result(&mut self) -> Vec<SidebarCommand> {
        if self.state.results.is_empty() {
            return vec![SidebarCommand::SetStatus(
                std::io::Error::from(std::io::ErrorKind::NotFound).to_string(),
            )];
        }

        let selected = self
            .state
            .selected
            .min(self.state.results.len().saturating_sub(1));
        let result = &self.state.results[selected];
        vec![
            SidebarCommand::OpenFile {
                path: result.path.clone(),
                line_number: Some(result.line_number),
                focus: true,
                add_to_open_editors: true,
            },
            SidebarCommand::SetStatus(format!(
                "opened {}:{}",
                result.relative_path, result.line_number
            )),
        ]
    }
}

