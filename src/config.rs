use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone)]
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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AicoderConfig {
    pub endpoint: String,
    pub model: String,
    pub use_thinking_model: bool,
    pub token_count: String,
    pub no_of_parallel_requests: usize,
    pub attach_shortcut: ShortcutBindings,
    pub refresh_shortcut: ShortcutBindings,
    pub summary_trigger_percent: f64,
    pub output_buffer_percent: f64,
    pub summary_percent: f64,
    pub default_show_mode: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StateConfig {
    pub load_state_file: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GitConfig {
    pub default_path: String,
    #[serde(flatten)]
    pub extension_fields: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WorkspaceConfig {
    pub base_path: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
    pub sidebar_default: String,
    pub output_default: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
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

#[derive(Debug, Serialize, Clone, Eq, PartialEq)]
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

impl Config {
    pub fn load(path: &Path) -> Self {
        let content = fs::read_to_string(path).expect("Failed to read vimai.toml");
        let mut config = toml::from_str::<Config>(&content).expect("Failed to parse vimai.toml");

        config.shortcuts.expand_placeholders();
        config
            .aicoder
            .expand_placeholders(&config.shortcuts.base_shortcut);

        config
    }

    pub fn get_extension_config<T: serde::de::DeserializeOwned + Default>(&self, id: &str) -> T {
        self.extension_configs
            .get(id)
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default() // Internal plugin config resolution can still default missing payloads dynamically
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

        let mut bindings = vec![&mut self.attach_shortcut, &mut self.refresh_shortcut];

        bindings.par_iter_mut().for_each(|b| {
            expand_shortcut_placeholders(b, base);
        });
    }
}

impl ShortcutsConfig {
    pub fn expand_placeholders(&mut self) {
        let base = self.base_shortcut.clone();

        if base.is_empty() || base == "${base_shortcut}" {
            return;
        }

        let mut all_bindings = vec![
            &mut self.split_vertical,
            &mut self.split_horizontal,
            &mut self.new_tab,
            &mut self.focus_next,
            &mut self.focus_previous,
            &mut self.close_pane,
            &mut self.reset_layout,
            &mut self.resize_width_increase,
            &mut self.resize_width_decrease,
            &mut self.resize_height_increase,
            &mut self.resize_height_decrease,
            &mut self.quit,
            &mut self.help,
            &mut self.nav_up,
            &mut self.nav_down,
            &mut self.nav_page_up,
            &mut self.nav_page_down,
            &mut self.nav_open,
            &mut self.nav_left,
            &mut self.nav_right,
            &mut self.file_search_popup,
            &mut self.log_clear,
            &mut self.log_top,
            &mut self.log_bottom,
            &mut self.output_open,
        ];

        all_bindings.par_iter_mut().for_each(|b| {
            expand_shortcut_placeholders(b, &base);
        });
    }
}

#[cfg(test)]
impl Default for ShortcutBindings {
    fn default() -> Self {
        Self(Vec::new())
    }
}

#[cfg(test)]
impl Default for Config {
    fn default() -> Self {
        Self {
            commands: CommandsConfig::default(),
            shortcuts: ShortcutsConfig::default(),
            state: StateConfig::default(),
            aicoder: AicoderConfig::default(),
            git: GitConfig::default(),
            workspace: WorkspaceConfig::default(),
            extensions: std::collections::HashMap::new(),
            extension_configs: std::collections::HashMap::new(),
        }
    }
}

#[cfg(test)]
impl Default for CommandsConfig {
    fn default() -> Self {
        Self {
            pane1_left: "aicoder".to_string(),
            pane2_right_top: "nvim -p".to_string(),
            pane3_right_bottom: "".to_string(),
            sidebar_default: "aicoder".to_string(),
            output_default: "aicoder".to_string(),
        }
    }
}

#[cfg(test)]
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

#[cfg(test)]
impl Default for StateConfig {
    fn default() -> Self {
        Self {
            load_state_file: false,
        }
    }
}

#[cfg(test)]
impl Default for AicoderConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:11434/api/generate".to_string(),
            model: "model".to_string(),
            use_thinking_model: true,
            token_count: "2048".to_string(),
            no_of_parallel_requests: 1,
            attach_shortcut: ShortcutBindings::new(&["@"]),
            refresh_shortcut: ShortcutBindings::new(&["ctrl+r"]),
            summary_trigger_percent: 0.8,
            output_buffer_percent: 0.5,
            summary_percent: 0.2,
            default_show_mode: "parsed".to_string(),
        }
    }
}

#[cfg(test)]
impl Default for GitConfig {
    fn default() -> Self {
        Self {
            default_path: "/".to_string(),
            extension_fields: std::collections::HashMap::new(),
        }
    }
}

#[cfg(test)]
impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            base_path: "/".to_string(),
        }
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
    fn shortcut_bindings_helpers() {
        let sb = ShortcutBindings::new(&["ctrl+a", "b"]);
        assert_eq!(sb.0, vec!["ctrl+a".to_string(), "b".to_string()]);
        assert_eq!(sb.iter().collect::<Vec<_>>(), vec!["ctrl+a", "b"]);
        assert_eq!(format!("{}", sb), "ctrl+a / b");
    }
}
