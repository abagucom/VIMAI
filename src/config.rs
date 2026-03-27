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
    #[serde(default)]
    pub extensions: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct AicoderConfig {
    pub endpoint: String,
    pub model: String,
    #[serde(default = "default_thinking_val")]
    pub default_thinking: bool,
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
}

fn default_thinking_val() -> bool {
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

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct StateConfig {
    pub load_state_file: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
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
    pub resize_increase: ShortcutBindings,
    pub resize_decrease: ShortcutBindings,
    pub quit: ShortcutBindings,
    pub help: ShortcutBindings,
    pub nav_up: ShortcutBindings,
    pub nav_down: ShortcutBindings,
    pub nav_page_up: ShortcutBindings,
    pub nav_page_down: ShortcutBindings,
    pub nav_open: ShortcutBindings,
    pub nav_left: ShortcutBindings,
    pub nav_right: ShortcutBindings,
    pub tree_up: ShortcutBindings,
    pub tree_down: ShortcutBindings,
    pub tree_open: ShortcutBindings,
    pub tree_parent: ShortcutBindings,
    pub tree_create_dir_prefix: ShortcutBindings,
    pub tree_create_dir: ShortcutBindings,
    pub tree_create_file: ShortcutBindings,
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

// Manual Default impls removed; rely on derived Default for these types.



impl Config {
    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(parsed) = toml::from_str::<Config>(&content) {
                let mut config = parsed;
                config.shortcuts.expand_placeholders();
                config.aicoder.expand_placeholders(&config.shortcuts.base_shortcut);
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

impl AicoderConfig {
    pub fn expand_placeholders(&mut self, base: &str) {
        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }

        fn expand(bindings: &mut ShortcutBindings, base: &str) {
            for s in bindings.0.iter_mut() {
                *s = s.replace("${base_shortcut}", base);
            }
        }

        expand(&mut self.attach_shortcut, base);
        expand(&mut self.refresh_shortcut, base);
    }
}

impl ShortcutsConfig {
    pub fn expand_placeholders(&mut self) {
        let base = self.base_shortcut.clone();

        if base.is_empty() || base == "${base_shortcut}" {
            // No concrete base in config; skip expansion so source contains no hard-coded literal.
            return;
        }

        fn expand(bindings: &mut ShortcutBindings, base: &str) {
            for s in bindings.0.iter_mut() {
                *s = s.replace("${base_shortcut}", base);
            }
        }

        expand(&mut self.split_vertical, &base);
        expand(&mut self.split_horizontal, &base);
        expand(&mut self.new_tab, &base);
        expand(&mut self.focus_next, &base);
        expand(&mut self.focus_previous, &base);
        expand(&mut self.close_pane, &base);
        expand(&mut self.reset_layout, &base);
        expand(&mut self.resize_increase, &base);
        expand(&mut self.resize_decrease, &base);
        expand(&mut self.quit, &base);
        expand(&mut self.help, &base);
        expand(&mut self.nav_up, &base);
        expand(&mut self.nav_down, &base);
        expand(&mut self.nav_page_up, &base);
        expand(&mut self.nav_page_down, &base);
        expand(&mut self.nav_open, &base);
        expand(&mut self.nav_left, &base);
        expand(&mut self.nav_right, &base);
        expand(&mut self.tree_up, &base);
        expand(&mut self.tree_down, &base);
        expand(&mut self.tree_open, &base);
        expand(&mut self.tree_parent, &base);
        expand(&mut self.tree_create_dir_prefix, &base);
        expand(&mut self.tree_create_dir, &base);
        expand(&mut self.tree_create_file, &base);
        expand(&mut self.file_search_popup, &base);
        expand(&mut self.log_clear, &base);
        expand(&mut self.log_top, &base);
        expand(&mut self.log_bottom, &base);
        expand(&mut self.output_open, &base);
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
    fn config_backfills_missing_nav_shortcuts_from_defaults() {
        // This test removed: defaults are no longer provided in source; shortcuts must be declared in `vimai.toml`.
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
}
