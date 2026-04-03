use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Config {
    pub commands: CommandsConfig,
    pub shortcuts: ShortcutsConfig,
    pub state: StateConfig,
    pub aicoder: AicoderConfig,
    pub git: GitConfig,
    pub workspace: WorkspaceConfig,
    pub extensions: std::collections::HashMap<String, String>,
    #[serde(flatten)]
    pub extension_configs: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct AicoderConfig {
    pub endpoint: String,
    pub model: String,
    #[serde(default = "use_thinking_model_val")]
    pub use_thinking_model: bool,
    #[serde(default = "default_token_count_val")]
    pub token_count: String,
    #[serde(default = "default_no_of_parallel_requests_val")]
    pub no_of_parallel_requests: usize,
    pub attach_shortcut: ShortcutBindings,
    pub refresh_shortcut: ShortcutBindings,
    #[serde(default = "default_summary_trigger_percent")]
    pub summary_trigger_percent: f64,
    #[serde(default = "default_output_buffer_percent")]
    pub output_buffer_percent: f64,
    #[serde(default = "default_summary_percent")]
    pub summary_percent: f64,
    #[serde(default = "default_show_mode_val")]
    pub default_show_mode: String,
}

fn use_thinking_model_val() -> bool {
    true
}

fn default_token_count_val() -> String {
    "2048".to_string()
}

fn default_no_of_parallel_requests_val() -> usize {
    1
}

fn default_summary_trigger_percent() -> f64 {
    0.8
}

fn default_output_buffer_percent() -> f64 {
    0.5
}

fn default_summary_percent() -> f64 {
    0.2
}

fn default_show_mode_val() -> String {
    "parsed".to_string()
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct StateConfig {
    pub load_state_file: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct GitConfig {
    pub default_path: String,
    #[serde(flatten)]
    pub extension_fields: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct WorkspaceConfig {
    #[serde(default = "default_workspace_base_val")]
    pub base_path: String,
}

fn default_workspace_base_val() -> String {
    dirs::home_dir()
        .map(|p: std::path::PathBuf| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
    pub sidebar_default: String,
    pub output_default: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ShortcutsConfig {
    pub base_shortcut: String,
    pub split_vertical: ShortcutBindings,
    pub split_horizontal: ShortcutBindings,
    pub new_tab: ShortcutBindings,
    pub focus_next: ShortcutBindings,
    pub focus_previous: ShortcutBindings,
    pub close_pane: ShortcutBindings,
    pub reset_layout: ShortcutBindings,
    pub resize_width_increase: ShortcutBindings,
    pub resize_width_decrease: ShortcutBindings,
    pub resize_height_increase: ShortcutBindings,
    pub resize_height_decrease: ShortcutBindings,
    pub quit: ShortcutBindings,
    pub help: ShortcutBindings,
    pub nav_up: ShortcutBindings,
    pub nav_down: ShortcutBindings,
    pub nav_page_up: ShortcutBindings,
    pub nav_page_down: ShortcutBindings,
    pub nav_open: ShortcutBindings,
    pub nav_left: ShortcutBindings,
    pub nav_right: ShortcutBindings,
    pub file_search_popup: ShortcutBindings,
    pub log_clear: ShortcutBindings,
    pub log_top: ShortcutBindings,
    pub log_bottom: ShortcutBindings,
    pub output_open: ShortcutBindings,
}

#[derive(Debug, Serialize, Clone, Default, Eq, PartialEq)]
#[serde(transparent)]
pub struct ShortcutBindings(pub Vec<String>);

#[derive(Deserialize)]
#[serde(untagged)]
enum ShortcutBindingsRepr {
    Single(String),
    Multiple(Vec<String>),
}

impl<'de> Deserialize<'de> for ShortcutBindings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = ShortcutBindingsRepr::deserialize(deserializer)?;
        let bindings = match repr {
            ShortcutBindingsRepr::Single(value) => vec![value],
            ShortcutBindingsRepr::Multiple(values) => values,
        };
        Ok(Self(bindings))
    }
}

impl ShortcutBindings {
    pub fn new(bindings: &[&str]) -> Self {
        Self(
            bindings
                .iter()
                .map(|binding| (*binding).to_string())
                .collect(),
        )
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

impl fmt::Display for ShortcutBindings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.join(" / "))
    }
}

impl Default for CommandsConfig {
    fn default() -> Self {
        Self {
            pane1_left: "aicoder".to_string(),
            pane2_right_top: "nvim -p".to_string(),
            pane3_right_bottom: String::new(),
            sidebar_default: "aicoder".to_string(),
            output_default: "aicoder".to_string(),
        }
    }
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            base_shortcut: "alt+shift".to_string(),
            split_vertical: ShortcutBindings::new(&["${base_shortcut}+v"]),
            split_horizontal: ShortcutBindings::new(&["${base_shortcut}+s"]),
            new_tab: ShortcutBindings::new(&["${base_shortcut}+t"]),
            focus_next: ShortcutBindings::new(&["${base_shortcut}+n"]),
            focus_previous: ShortcutBindings::new(&["${base_shortcut}+p"]),
            close_pane: ShortcutBindings::new(&["${base_shortcut}+w"]),
            reset_layout: ShortcutBindings::new(&["${base_shortcut}+r"]),
            resize_width_increase: ShortcutBindings::new(&["${base_shortcut}+l"]),
            resize_width_decrease: ShortcutBindings::new(&["${base_shortcut}+h"]),
            resize_height_increase: ShortcutBindings::new(&["${base_shortcut}+k"]),
            resize_height_decrease: ShortcutBindings::new(&["${base_shortcut}+j"]),
            quit: ShortcutBindings::new(&["${base_shortcut}+q"]),
            help: ShortcutBindings::new(&["${base_shortcut}+m"]),
            nav_up: ShortcutBindings::new(&["k", "up"]),
            nav_down: ShortcutBindings::new(&["j", "down"]),
            nav_page_up: ShortcutBindings::new(&["ctrl+b", "pageup"]),
            nav_page_down: ShortcutBindings::new(&["ctrl+f", "pagedown"]),
            nav_open: ShortcutBindings::new(&["enter", "right"]),
            nav_left: ShortcutBindings::new(&["h", "left"]),
            nav_right: ShortcutBindings::new(&["l", "right"]),
            file_search_popup: ShortcutBindings::new(&["${base_shortcut}+e"]),
            log_clear: ShortcutBindings::new(&["gg d G", "d G", ": % d"]),
            log_top: ShortcutBindings::new(&["g g"]),
            log_bottom: ShortcutBindings::new(&["G"]),
            output_open: ShortcutBindings::new(&["enter"]),
        }
    }
}

impl Config {
    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(parsed) = toml::from_str::<Config>(&content) {
                let mut config = parsed;
                config.shortcuts.expand_placeholders();
                config
                    .aicoder
                    .expand_placeholders(&config.shortcuts.base_shortcut);
                return config;
            }
        }
        let config = Config::default();
        if let Ok(toml_str) = toml::to_string_pretty(&config) {
            let _ = fs::write(path, toml_str);
        }
        config
    }

    pub fn get_extension_config<T: serde::de::DeserializeOwned + Default>(&self, id: &str) -> T {
        self.extension_configs
            .get(id)
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }
}

fn expand_shortcut_placeholders(bindings: &mut ShortcutBindings, base: &str) {
    for binding in &mut bindings.0 {
        *binding = binding.replace("${base_shortcut}", base);
    }
}

impl AicoderConfig {
    pub fn expand_placeholders(&mut self, base: &str) {
        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }

        expand_shortcut_placeholders(&mut self.attach_shortcut, base);
        expand_shortcut_placeholders(&mut self.refresh_shortcut, base);
    }
}

impl ShortcutsConfig {
    pub fn expand_placeholders(&mut self) {
        let base = self.base_shortcut.clone();

        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }

        expand_shortcut_placeholders(&mut self.split_vertical, &base);
        expand_shortcut_placeholders(&mut self.split_horizontal, &base);
        expand_shortcut_placeholders(&mut self.new_tab, &base);
        expand_shortcut_placeholders(&mut self.focus_next, &base);
        expand_shortcut_placeholders(&mut self.focus_previous, &base);
        expand_shortcut_placeholders(&mut self.close_pane, &base);
        expand_shortcut_placeholders(&mut self.reset_layout, &base);
        expand_shortcut_placeholders(&mut self.resize_width_increase, &base);
        expand_shortcut_placeholders(&mut self.resize_width_decrease, &base);
        expand_shortcut_placeholders(&mut self.resize_height_increase, &base);
        expand_shortcut_placeholders(&mut self.resize_height_decrease, &base);
        expand_shortcut_placeholders(&mut self.quit, &base);
        expand_shortcut_placeholders(&mut self.help, &base);
        expand_shortcut_placeholders(&mut self.nav_up, &base);
        expand_shortcut_placeholders(&mut self.nav_down, &base);
        expand_shortcut_placeholders(&mut self.nav_page_up, &base);
        expand_shortcut_placeholders(&mut self.nav_page_down, &base);
        expand_shortcut_placeholders(&mut self.nav_open, &base);
        expand_shortcut_placeholders(&mut self.nav_left, &base);
        expand_shortcut_placeholders(&mut self.nav_right, &base);
        expand_shortcut_placeholders(&mut self.file_search_popup, &base);
        expand_shortcut_placeholders(&mut self.log_clear, &base);
        expand_shortcut_placeholders(&mut self.log_top, &base);
        expand_shortcut_placeholders(&mut self.log_bottom, &base);
        expand_shortcut_placeholders(&mut self.output_open, &base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct ShortcutWrapper {
        shortcut: ShortcutBindings,
    }

    #[test]
    fn shortcut_bindings_deserialize_from_single_string_or_list() {
        let single: ShortcutWrapper =
            toml::from_str("shortcut = \"j\"").expect("single shortcut should parse");
        assert_eq!(single.shortcut.0, vec!["j".to_string()]);

        let multiple: ShortcutWrapper = toml::from_str("shortcut = [\"j\", \"down\"]")
            .expect("multiple shortcuts should parse");
        assert_eq!(
            multiple.shortcut.0,
            vec!["j".to_string(), "down".to_string()]
        );
    }

    #[test]
    fn config_get_extension_config_returns_defaults_for_missing_or_invalid_entries() {
        #[derive(Debug, Deserialize, Default, PartialEq, Eq)]
        struct DummyExtensionConfig {
            value: String,
        }

        let mut config = Config::default();
        config.extension_configs.insert(
            "dummy".to_string(),
            serde_json::json!({ "value": "configured" }),
        );
        config
            .extension_configs
            .insert("broken".to_string(), serde_json::json!("not-an-object"));

        assert_eq!(
            config.get_extension_config::<DummyExtensionConfig>("dummy"),
            DummyExtensionConfig {
                value: "configured".to_string(),
            }
        );
        assert_eq!(
            config.get_extension_config::<DummyExtensionConfig>("missing"),
            DummyExtensionConfig::default()
        );
        assert_eq!(
            config.get_extension_config::<DummyExtensionConfig>("broken"),
            DummyExtensionConfig::default()
        );
    }

    #[test]
    fn config_parses_state_loading_toggle() {
        let config: Config = toml::from_str(
            r#"
                [state]
                load_state_file = false
            "#,
        )
        .expect("state config should parse");

        assert!(!config.state.load_state_file);
    }

    #[test]
    fn shortcut_bindings_helpers() {
        let sb = ShortcutBindings::new(&["ctrl+a", "b"]);
        assert_eq!(sb.0, vec!["ctrl+a".to_string(), "b".to_string()]);
        assert_eq!(sb.iter().collect::<Vec<_>>(), vec!["ctrl+a", "b"]);
        assert_eq!(format!("{}", sb), "ctrl+a / b");
    }

    #[test]
    fn expand_placeholders_works() {
        let mut shortcuts = ShortcutsConfig::default();
        shortcuts.base_shortcut = "ctrl+a".to_string();
        shortcuts.split_vertical = ShortcutBindings::new(&["${base_shortcut} v"]);
        shortcuts.expand_placeholders();
        assert_eq!(shortcuts.split_vertical.0, vec!["ctrl+a v".to_string()]);

        let mut aicoder = AicoderConfig::default();
        aicoder.attach_shortcut = ShortcutBindings::new(&["${base_shortcut} a"]);
        aicoder.expand_placeholders("ctrl+a");
        assert_eq!(aicoder.attach_shortcut.0, vec!["ctrl+a a".to_string()]);
    }

    #[test]
    fn default_workspace_base_uses_non_empty_path() {
        assert!(!default_workspace_base_val().trim().is_empty());
    }

    #[test]
    fn config_load_or_default_creates_file() {
        let temp = std::env::temp_dir().join("vimai_test_config.toml");
        if temp.exists() {
            let _ = fs::remove_file(&temp);
        }
        let config = Config::load_or_default(&temp);
        assert!(temp.exists());
        assert_eq!(config.aicoder.endpoint, "");
        let _ = fs::remove_file(&temp);
    }

    #[test]
    fn default_values_check() {
        assert_eq!(use_thinking_model_val(), true);
        assert_eq!(default_token_count_val(), "2048");
        assert_eq!(default_no_of_parallel_requests_val(), 1);
        assert_eq!(default_summary_trigger_percent(), 0.8);
        assert_eq!(default_output_buffer_percent(), 0.5);
        assert_eq!(default_summary_percent(), 0.2);
        assert_eq!(default_show_mode_val(), "parsed");
    }
}
