use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub commands: CommandsConfig,
    pub shortcuts: ShortcutsConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ShortcutsConfig {
    pub split_vertical: char,
    pub split_horizontal: char,
    pub focus_next: char,
    pub focus_previous: char,
    pub close_pane: char,
    pub reset_layout: char,
    pub resize_increase: char,
    pub resize_decrease: char,
    pub quit: char,
    pub help: char,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            commands: CommandsConfig {
                pane1_left: "tree".to_string(),
                pane2_right_top: "".to_string(),
                pane3_right_bottom: "".to_string(),
            },
            shortcuts: ShortcutsConfig {
                split_vertical: 'v',
                split_horizontal: 's',
                focus_next: 'n',
                focus_previous: 'p',
                close_pane: 'w',
                reset_layout: 'r',
                resize_increase: 'l',
                resize_decrease: 'h',
                quit: 'q',
                help: '?',
            },
        }
    }
}

impl Config {
    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(config) = toml::from_str(&content) {
                return config;
            }
        }
        let config = Config::default();
        if let Ok(toml_str) = toml::to_string_pretty(&config) {
            let _ = fs::write(path, toml_str);
        }
        config
    }
}
