use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::shortcuts::ShortcutsConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandsConfig {
    #[serde(default = "default_pane1_left")]
    pub pane1_left: String,
    #[serde(default = "default_pane2_right_top")]
    pub pane2_right_top: String,
    #[serde(default)]
    pub pane3_right_bottom: String,
    #[serde(default = "default_sidebar_default")]
    pub sidebar_default: String,
}

fn default_pane1_left() -> String {
    "aicoder".to_string()
}
fn default_pane2_right_top() -> String {
    "${managed_vim_command}".to_string()
}
fn default_sidebar_default() -> String {
    "aicoder".to_string()
}

impl Default for CommandsConfig {
    fn default() -> Self {
        Self {
            pane1_left: default_pane1_left(),
            pane2_right_top: default_pane2_right_top(),
            pane3_right_bottom: String::new(),
            sidebar_default: default_sidebar_default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiCommitConfig {
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default)]
    pub use_thinking_model: bool,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

fn default_ai_model() -> String {
    "${env:OPENAI_MODEL:-gpt-4o}".to_string()
}
fn default_timeout_secs() -> u64 {
    300
}

impl Default for AiCommitConfig {
    fn default() -> Self {
        Self {
            model: default_ai_model(),
            use_thinking_model: false,
            timeout_secs: default_timeout_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplorerConfig {
    #[serde(default = "default_true")]
    pub show_second_explorer_toggle: bool,
    #[serde(default = "default_swap_file_action")]
    pub swap_file_action: String,
    #[serde(default)]
    pub ai_commit: Option<AiCommitConfig>,
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub shortcuts: HashMap<String, Vec<String>>,
}

fn default_true() -> bool {
    true
}
fn default_swap_file_action() -> String {
    "delete".to_string()
}

impl Default for ExplorerConfig {
    fn default() -> Self {
        let mut shortcuts = HashMap::new();
        shortcuts.insert(
            "tree_up".to_string(),
            vec!["up".to_string()],
        );
        shortcuts.insert(
            "tree_down".to_string(),
            vec!["down".to_string()],
        );
        shortcuts.insert(
            "tree_open".to_string(),
            vec!["right".to_string()],
        );
        shortcuts.insert("tree_select".to_string(), vec!["enter".to_string()]);
        shortcuts.insert("tree_toggle".to_string(), vec!["space".to_string()]);
        shortcuts.insert(
            "tree_parent".to_string(),
            vec![
                "esc".to_string(),
                "left".to_string(),
                "backspace".to_string(),
            ],
        );
        shortcuts.insert("tree_cancel".to_string(), vec!["esc".to_string()]);

        Self {
            show_second_explorer_toggle: true,
            swap_file_action: default_swap_file_action(),
            ai_commit: Some(AiCommitConfig::default()),
            commands: HashMap::new(),
            shortcuts,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StateConfig {
    #[serde(default)]
    pub load_state_file: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchConfig {
    #[serde(default)]
    pub flags: HashMap<String, String>,
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitConfig {
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub screen_reader_mode: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub show_roles: bool,
    #[serde(default = "default_true")]
    pub audio_alerts: bool,
    #[serde(default = "default_true")]
    pub status_announcements: bool,
}

impl AccessibilityConfig {
    pub fn is_active(&self) -> bool {
        self.enabled || self.high_contrast || self.screen_reader_mode || self.reduced_motion
    }

    pub fn uses_roles(&self) -> bool {
        self.show_roles && (self.enabled || self.screen_reader_mode)
    }

    pub fn uses_high_contrast(&self) -> bool {
        self.high_contrast
    }

    pub fn reduces_motion(&self) -> bool {
        self.reduced_motion
    }
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            high_contrast: false,
            screen_reader_mode: false,
            reduced_motion: false,
            show_roles: true,
            audio_alerts: true,
            status_announcements: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub commands: CommandsConfig,
    #[serde(default)]
    pub shortcuts: ShortcutsConfig,
    #[serde(default)]
    pub explorer: ExplorerConfig,
    #[serde(default)]
    pub state: StateConfig,
    #[serde(default)]
    pub search: SearchConfig,
    #[serde(default)]
    pub git: GitConfig,
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
}

