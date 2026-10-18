use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env, fs,
    path::Path,
};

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
    "explorer".to_string()
}
fn default_pane2_right_top() -> String {
    "${managed_vim_command}".to_string()
}
fn default_sidebar_default() -> String {
    "explorer".to_string()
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
pub struct ShortcutsConfig {
    #[serde(default = "default_base_shortcut")]
    pub base_shortcut: String,
    #[serde(default = "default_split_vertical")]
    pub split_vertical: Vec<String>,
    #[serde(default = "default_split_horizontal")]
    pub split_horizontal: Vec<String>,
    #[serde(default = "default_new_tab")]
    pub new_tab: Vec<String>,
    #[serde(default = "default_focus_next")]
    pub focus_next: Vec<String>,
    #[serde(default = "default_focus_previous")]
    pub focus_previous: Vec<String>,
    #[serde(default = "default_close_pane")]
    pub close_pane: Vec<String>,
    #[serde(default = "default_reset_layout")]
    pub reset_layout: Vec<String>,
    #[serde(default = "default_resize_width_increase")]
    pub resize_width_increase: Vec<String>,
    #[serde(default = "default_resize_width_decrease")]
    pub resize_width_decrease: Vec<String>,
    #[serde(default = "default_resize_height_increase")]
    pub resize_height_increase: Vec<String>,
    #[serde(default = "default_resize_height_decrease")]
    pub resize_height_decrease: Vec<String>,
    #[serde(default = "default_quit")]
    pub quit: Vec<String>,
    #[serde(default = "default_help")]
    pub help: Vec<String>,
    #[serde(default = "default_save_workspace")]
    pub save_workspace: Vec<String>,
    #[serde(default = "default_command_palette")]
    pub command_palette: Vec<String>,
    #[serde(default = "default_nav_up")]
    pub nav_up: Vec<String>,
    #[serde(default = "default_nav_down")]
    pub nav_down: Vec<String>,
    #[serde(default = "default_nav_page_up")]
    pub nav_page_up: Vec<String>,
    #[serde(default = "default_nav_page_down")]
    pub nav_page_down: Vec<String>,
    #[serde(default = "default_nav_open")]
    pub nav_open: Vec<String>,
    #[serde(default = "default_nav_open_alt")]
    pub nav_open_alt: Vec<String>,
    #[serde(default = "default_nav_left")]
    pub nav_left: Vec<String>,
    #[serde(default = "default_nav_right")]
    pub nav_right: Vec<String>,
    #[serde(default = "default_file_search_popup")]
    pub file_search_popup: Vec<String>,
    #[serde(default = "default_search")]
    pub search: Vec<String>,
    #[serde(default = "default_explorer")]
    pub explorer: Vec<String>,
    #[serde(default = "default_open_file")]
    pub open_file: Vec<String>,
    #[serde(default = "default_new_file")]
    pub new_file: Vec<String>,
    #[serde(default = "default_save_file")]
    pub save_file: Vec<String>,
    #[serde(default = "default_rename")]
    pub rename: Vec<String>,
}

fn default_base_shortcut() -> String {
    "alt+shift".to_string()
}
fn default_split_vertical() -> Vec<String> {
    vec!["${base_shortcut}+v".to_string()]
}
fn default_split_horizontal() -> Vec<String> {
    vec!["${base_shortcut}+space".to_string()]
}
fn default_new_tab() -> Vec<String> {
    vec!["${base_shortcut}+t".to_string()]
}
fn default_focus_next() -> Vec<String> {
    vec!["tab".to_string(), "${base_shortcut}+n".to_string()]
}
fn default_focus_previous() -> Vec<String> {
    vec!["shift+tab".to_string(), "${base_shortcut}+b".to_string()]
}
fn default_close_pane() -> Vec<String> {
    vec!["ctrl+w".to_string(), "${base_shortcut}+w".to_string()]
}
fn default_reset_layout() -> Vec<String> {
    vec!["${base_shortcut}+r".to_string()]
}
fn default_resize_width_increase() -> Vec<String> {
    vec!["${base_shortcut}+l".to_string()]
}
fn default_resize_width_decrease() -> Vec<String> {
    vec!["${base_shortcut}+h".to_string()]
}
fn default_resize_height_increase() -> Vec<String> {
    vec!["${base_shortcut}+k".to_string()]
}
fn default_resize_height_decrease() -> Vec<String> {
    vec!["${base_shortcut}+j".to_string()]
}
fn default_quit() -> Vec<String> {
    vec!["${base_shortcut}+q".to_string()]
}
fn default_help() -> Vec<String> {
    vec!["${base_shortcut}+m".to_string()]
}
fn default_save_workspace() -> Vec<String> {
    vec!["${base_shortcut}+s".to_string()]
}
fn default_command_palette() -> Vec<String> {
    vec![
        "${base_shortcut}+p".to_string(),
        "ctrl+shift+p".to_string(),
    ]
}
fn default_nav_up() -> Vec<String> {
    vec!["k".to_string(), "up".to_string()]
}
fn default_nav_down() -> Vec<String> {
    vec!["j".to_string(), "down".to_string()]
}
fn default_nav_page_up() -> Vec<String> {
    vec!["ctrl+b".to_string(), "pageup".to_string()]
}
fn default_nav_page_down() -> Vec<String> {
    vec!["ctrl+f".to_string(), "pagedown".to_string()]
}
fn default_nav_open() -> Vec<String> {
    vec!["enter".to_string(), "right".to_string()]
}
fn default_nav_open_alt() -> Vec<String> {
    vec!["l".to_string(), "right".to_string()]
}
fn default_nav_left() -> Vec<String> {
    vec!["h".to_string(), "left".to_string()]
}
fn default_nav_right() -> Vec<String> {
    vec!["l".to_string(), "right".to_string()]
}
fn default_file_search_popup() -> Vec<String> {
    vec!["ctrl+e".to_string()]
}
fn default_search() -> Vec<String> {
    vec!["ctrl+shift+f".to_string()]
}
fn default_explorer() -> Vec<String> {
    vec!["ctrl+shift+e".to_string()]
}
fn default_open_file() -> Vec<String> {
    vec!["ctrl+o".to_string()]
}
fn default_new_file() -> Vec<String> {
    vec!["ctrl+n".to_string()]
}
fn default_save_file() -> Vec<String> {
    vec!["ctrl+s".to_string()]
}
fn default_rename() -> Vec<String> {
    vec!["f2".to_string()]
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            base_shortcut: default_base_shortcut(),
            split_vertical: default_split_vertical(),
            split_horizontal: default_split_horizontal(),
            new_tab: default_new_tab(),
            focus_next: default_focus_next(),
            focus_previous: default_focus_previous(),
            close_pane: default_close_pane(),
            reset_layout: default_reset_layout(),
            resize_width_increase: default_resize_width_increase(),
            resize_width_decrease: default_resize_width_decrease(),
            resize_height_increase: default_resize_height_increase(),
            resize_height_decrease: default_resize_height_decrease(),
            quit: default_quit(),
            help: default_help(),
            save_workspace: default_save_workspace(),
            command_palette: default_command_palette(),
            nav_up: default_nav_up(),
            nav_down: default_nav_down(),
            nav_page_up: default_nav_page_up(),
            nav_page_down: default_nav_page_down(),
            nav_open: default_nav_open(),
            nav_open_alt: default_nav_open_alt(),
            nav_left: default_nav_left(),
            nav_right: default_nav_right(),
            file_search_popup: default_file_search_popup(),
            search: default_search(),
            explorer: default_explorer(),
            open_file: default_open_file(),
            new_file: default_new_file(),
            save_file: default_save_file(),
            rename: default_rename(),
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
            vec!["k".to_string(), "up".to_string()],
        );
        shortcuts.insert(
            "tree_down".to_string(),
            vec!["j".to_string(), "down".to_string()],
        );
        shortcuts.insert(
            "tree_open".to_string(),
            vec!["l".to_string(), "right".to_string()],
        );
        shortcuts.insert("tree_select".to_string(), vec!["enter".to_string()]);
        shortcuts.insert("tree_toggle".to_string(), vec!["space".to_string()]);
        shortcuts.insert(
            "tree_parent".to_string(),
            vec![
                "h".to_string(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateConfig {
    #[serde(default)]
    pub load_state_file: bool,
}

impl Default for StateConfig {
    fn default() -> Self {
        Self {
            load_state_file: false,
        }
    }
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
}

pub struct ConfigManager;

impl ConfigManager {
    pub fn defaults() -> Config {
        let mut cfg = Config::default();
        Self::expand_placeholders(&mut cfg, &HashMap::new());
        cfg
    }

    pub fn load_env_bindings(cwd: &Path) -> HashMap<String, String> {
        let mut bindings = HashMap::new();
        for (k, v) in env::vars() {
            bindings.insert(k, v);
        }

        let candidates = [
            cwd.join("env.dev"),
            cwd.join(".env"),
            cwd.join(".vimai").join(".env"),
        ];

        for path in candidates {
            if let Ok(content) = fs::read_to_string(&path) {
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let clean = if let Some(stripped) = line.strip_prefix("export ") {
                        stripped.trim()
                    } else {
                        line
                    };
                    if let Some((k, v)) = clean.split_once('=') {
                        let k = k.trim().to_string();
                        let mut v = v.trim().to_string();
                        if (v.starts_with('"') && v.ends_with('"'))
                            || (v.starts_with('\'') && v.ends_with('\''))
                        {
                            v = v[1..v.len() - 1].to_string();
                        } else if let Some((before_hash, _)) = v.split_once(" #") {
                            v = before_hash.trim().to_string();
                        }
                        bindings.insert(k, v);
                    }
                }
            }
        }

        bindings
    }

    pub fn expand_env_string(input: &str, env_bindings: &HashMap<String, String>) -> String {
        let re_env = regex::Regex::new(r"\$\{env:([a-zA-Z0-9_]+)(?::-([^}]*))?\}").unwrap();
        let result = re_env.replace_all(input, |caps: &regex::Captures| {
            let var = &caps[1];
            let fallback = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            if let Some(val) = env_bindings.get(var) {
                val.to_string()
            } else if let Ok(val) = env::var(var) {
                val
            } else {
                fallback.to_string()
            }
        });

        let re_brace = regex::Regex::new(r"\{\{([a-zA-Z0-9_]+)\}\}").unwrap();
        let result2 = re_brace.replace_all(&result, |caps: &regex::Captures| {
            let var = &caps[1];
            if let Some(val) = env_bindings.get(var) {
                val.to_string()
            } else if let Ok(val) = env::var(var) {
                val
            } else {
                caps[0].to_string()
            }
        });

        result2.into_owned()
    }

    pub fn expand_placeholders(cfg: &mut Config, env_bindings: &HashMap<String, String>) {
        let base = cfg.shortcuts.base_shortcut.clone();
        let expand = |list: &mut Vec<String>| {
            for item in list.iter_mut() {
                *item = item.replace("${base_shortcut}", &base);
            }
        };

        expand(&mut cfg.shortcuts.split_vertical);
        expand(&mut cfg.shortcuts.split_horizontal);
        expand(&mut cfg.shortcuts.new_tab);
        expand(&mut cfg.shortcuts.focus_next);
        expand(&mut cfg.shortcuts.focus_previous);
        expand(&mut cfg.shortcuts.close_pane);
        expand(&mut cfg.shortcuts.reset_layout);
        expand(&mut cfg.shortcuts.resize_width_increase);
        expand(&mut cfg.shortcuts.resize_width_decrease);
        expand(&mut cfg.shortcuts.resize_height_increase);
        expand(&mut cfg.shortcuts.resize_height_decrease);
        expand(&mut cfg.shortcuts.quit);
        expand(&mut cfg.shortcuts.help);
        expand(&mut cfg.shortcuts.save_workspace);
        expand(&mut cfg.shortcuts.command_palette);
        expand(&mut cfg.shortcuts.save_file);
        expand(&mut cfg.shortcuts.rename);

        cfg.commands.pane2_right_top =
            Self::expand_env_string(&cfg.commands.pane2_right_top, env_bindings);
        if let Some(ref mut ai) = cfg.explorer.ai_commit {
            ai.model = Self::expand_env_string(&ai.model, env_bindings);
        }
    }

    pub fn load(config_path: &Path) -> Config {
        let cwd = config_path.parent().unwrap_or_else(|| Path::new("."));
        let env_bindings = Self::load_env_bindings(cwd);

        let mut base_config = Config::default();

        if let Some(home) = dirs::home_dir() {
            let global_path = home.join(".vimai").join("vimai.toml");
            if global_path.exists() {
                if let Ok(content) = fs::read_to_string(&global_path) {
                    if let Ok(parsed) = toml::from_str::<Config>(&content) {
                        base_config = parsed;
                    }
                }
            }
        }

        if config_path.exists() {
            if let Ok(content) = fs::read_to_string(config_path) {
                if let Ok(parsed) = toml::from_str::<Config>(&content) {
                    base_config = parsed;
                }
            }
        }

        Self::expand_placeholders(&mut base_config, &env_bindings);
        base_config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_expands_shortcuts() {
        let cfg = ConfigManager::defaults();
        assert_eq!(cfg.shortcuts.base_shortcut, "alt+shift");
        assert!(cfg
            .shortcuts
            .split_vertical
            .contains(&"alt+shift+v".to_string()));
        assert!(cfg
            .shortcuts
            .split_horizontal
            .contains(&"alt+shift+space".to_string()));
        assert!(cfg.shortcuts.command_palette.contains(&"ctrl+shift+p".to_string()));
        assert!(cfg.shortcuts.close_pane.contains(&"ctrl+w".to_string()));
        assert!(cfg.shortcuts.save_file.contains(&"ctrl+s".to_string()));
        assert!(cfg.shortcuts.rename.contains(&"f2".to_string()));
    }

    #[test]
    fn expand_env_string_works() {
        let mut bindings = HashMap::new();
        bindings.insert("TEST_VAR".to_string(), "hello".to_string());
        let res = ConfigManager::expand_env_string("foo ${env:TEST_VAR:-bar} {{TEST_VAR}}", &bindings);
        assert_eq!(res, "foo hello hello");

        let res2 = ConfigManager::expand_env_string("${env:NONEXISTENT:-fallback_val}", &bindings);
        assert_eq!(res2, "fallback_val");
    }
}
