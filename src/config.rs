use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub commands: CommandsConfig,
    pub shortcuts: ShortcutsConfig,
    #[serde(default)]
    pub extensions: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ShortcutsConfig {
    pub split_vertical: String,
    pub split_horizontal: String,
    pub new_tab: String,
    pub next_tab: String,
    pub prev_tab: String,
    pub focus_next: String,
    pub focus_previous: String,
    pub close_pane: String,
    pub reset_layout: String,
    pub resize_increase: String,
    pub resize_decrease: String,
    pub quit: String,
    pub help: String,
    pub tree_up: String,
    pub tree_down: String,
    pub tree_open: String,
    pub tree_parent: String,
    pub tree_create_dir_prefix: String,
    pub tree_create_dir: String,
    pub tree_create_file: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            commands: CommandsConfig {
                pane1_left: "tree".to_string(),
                pane2_right_top: "nvim -p".to_string(),
                pane3_right_bottom: "".to_string(),
            },
            shortcuts: ShortcutsConfig {
                split_vertical: "alt+shift+v".to_string(),
                split_horizontal: "alt+shift+s".to_string(),
                new_tab: "alt+shift+t".to_string(),
                next_tab: "alt+shift+]".to_string(),
                prev_tab: "alt+shift+[".to_string(),
                focus_next: "alt+shift+n".to_string(),
                focus_previous: "alt+shift+p".to_string(),
                close_pane: "alt+shift+w".to_string(),
                reset_layout: "alt+shift+r".to_string(),
                resize_increase: "alt+shift+l".to_string(),
                resize_decrease: "alt+shift+h".to_string(),
                quit: "alt+shift+q".to_string(),
                help: "alt+shift+m".to_string(),
                tree_up: "k".to_string(),
                tree_down: "j".to_string(),
                tree_open: "enter".to_string(),
                tree_parent: "esc".to_string(),
                tree_create_dir_prefix: "n".to_string(),
                tree_create_dir: "d".to_string(),
                tree_create_file: "f".to_string(),
            },
            extensions: std::collections::HashMap::new(),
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
