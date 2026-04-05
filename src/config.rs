use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

const DEFAULT_EDITOR_COMMAND: &str = "nvim -p";

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    pub commands: CommandsConfig,
    pub shortcuts: ShortcutsConfig,
    pub state: StateConfig,
    pub aicoder: AicoderConfig,
    pub git: GitConfig,
    #[serde(default)]
    pub workspace: WorkspaceConfig,
    #[serde(default)]
    pub neovim: crate::neovim::NeovimConfig,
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
#[serde(default)]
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

#[derive(Debug, Serialize, Clone)]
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

#[derive(Debug, Deserialize)]
struct ShortcutsConfigRepr {
    base_shortcut: Option<String>,
    split_vertical: Option<ShortcutBindings>,
    split_horizontal: Option<ShortcutBindings>,
    new_tab: Option<ShortcutBindings>,
    focus_next: Option<ShortcutBindings>,
    focus_previous: Option<ShortcutBindings>,
    close_pane: Option<ShortcutBindings>,
    reset_layout: Option<ShortcutBindings>,
    resize_width_increase: Option<ShortcutBindings>,
    resize_width_decrease: Option<ShortcutBindings>,
    resize_height_increase: Option<ShortcutBindings>,
    resize_height_decrease: Option<ShortcutBindings>,
    quit: Option<ShortcutBindings>,
    help: Option<ShortcutBindings>,
    nav_up: Option<ShortcutBindings>,
    nav_down: Option<ShortcutBindings>,
    nav_page_up: Option<ShortcutBindings>,
    nav_page_down: Option<ShortcutBindings>,
    nav_open: Option<ShortcutBindings>,
    nav_left: Option<ShortcutBindings>,
    nav_right: Option<ShortcutBindings>,
    file_search_popup: Option<ShortcutBindings>,
    log_clear: Option<ShortcutBindings>,
    log_top: Option<ShortcutBindings>,
    log_bottom: Option<ShortcutBindings>,
    output_open: Option<ShortcutBindings>,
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

impl<'de> Deserialize<'de> for ShortcutsConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = ShortcutsConfigRepr::deserialize(deserializer)?;
        let defaults = ShortcutsConfig::default();

        Ok(Self {
            base_shortcut: repr.base_shortcut.unwrap_or(defaults.base_shortcut),
            split_vertical: repr.split_vertical.unwrap_or(defaults.split_vertical),
            split_horizontal: repr.split_horizontal.unwrap_or(defaults.split_horizontal),
            new_tab: repr.new_tab.unwrap_or(defaults.new_tab),
            focus_next: repr.focus_next.unwrap_or(defaults.focus_next),
            focus_previous: repr.focus_previous.unwrap_or(defaults.focus_previous),
            close_pane: repr.close_pane.unwrap_or(defaults.close_pane),
            reset_layout: repr.reset_layout.unwrap_or(defaults.reset_layout),
            resize_width_increase: repr
                .resize_width_increase
                .unwrap_or(defaults.resize_width_increase),
            resize_width_decrease: repr
                .resize_width_decrease
                .unwrap_or(defaults.resize_width_decrease),
            resize_height_increase: repr
                .resize_height_increase
                .unwrap_or(defaults.resize_height_increase),
            resize_height_decrease: repr
                .resize_height_decrease
                .unwrap_or(defaults.resize_height_decrease),
            quit: repr.quit.unwrap_or(defaults.quit),
            help: repr.help.unwrap_or(defaults.help),
            nav_up: repr.nav_up.unwrap_or(defaults.nav_up),
            nav_down: repr.nav_down.unwrap_or(defaults.nav_down),
            nav_page_up: repr.nav_page_up.unwrap_or(defaults.nav_page_up),
            nav_page_down: repr.nav_page_down.unwrap_or(defaults.nav_page_down),
            nav_open: repr.nav_open.unwrap_or(defaults.nav_open),
            nav_left: repr.nav_left.unwrap_or(defaults.nav_left),
            nav_right: repr.nav_right.unwrap_or(defaults.nav_right),
            file_search_popup: repr.file_search_popup.unwrap_or(defaults.file_search_popup),
            log_clear: repr.log_clear.unwrap_or(defaults.log_clear),
            log_top: repr.log_top.unwrap_or(defaults.log_top),
            log_bottom: repr.log_bottom.unwrap_or(defaults.log_bottom),
            output_open: repr.output_open.unwrap_or(defaults.output_open),
        })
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
        let raw = toml::from_str::<toml::Value>(&content).expect("Failed to parse vimai.toml");
        let mut config = toml::from_str::<Config>(&content).expect("Failed to parse vimai.toml");

        apply_legacy_shortcut_fallbacks(&raw, &mut config.shortcuts);

        config.shortcuts.expand_placeholders();
        config
            .aicoder
            .expand_placeholders(&config.shortcuts.base_shortcut);
        config.commands.expand_placeholders(
            &config.neovim.build_launch_command(),
            &config.neovim.base_command,
        );

        config
    }

    pub fn finalize_for_workspace(&mut self, cwd: &Path) {
        self.commands.pane2_right_top = self
            .neovim
            .rewrite_command_for_workspace(cwd, &self.commands.pane2_right_top);
    }

    pub fn get_extension_config<T: serde::de::DeserializeOwned + Default>(&self, id: &str) -> T {
        self.extension_configs
            .get(id)
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default() // Internal plugin config resolution can still default missing payloads dynamically
    }
}

fn apply_legacy_shortcut_fallbacks(raw: &toml::Value, shortcuts: &mut ShortcutsConfig) {
    apply_legacy_shortcut_fallback(raw, "file_search_popup", &mut shortcuts.file_search_popup);
    apply_legacy_shortcut_fallback(raw, "log_clear", &mut shortcuts.log_clear);
    apply_legacy_shortcut_fallback(raw, "log_top", &mut shortcuts.log_top);
    apply_legacy_shortcut_fallback(raw, "log_bottom", &mut shortcuts.log_bottom);
    apply_legacy_shortcut_fallback(raw, "output_open", &mut shortcuts.output_open);
}

fn apply_legacy_shortcut_fallback(raw: &toml::Value, key: &str, target: &mut ShortcutBindings) {
    if root_shortcut_key_exists(raw, key) {
        return;
    }

    let Some(value) = legacy_explorer_shortcut_value(raw, key) else {
        return;
    };

    if let Ok(bindings) = value.clone().try_into() {
        *target = bindings;
    }
}

fn root_shortcut_key_exists(raw: &toml::Value, key: &str) -> bool {
    raw.get("shortcuts")
        .and_then(toml::Value::as_table)
        .is_some_and(|table| table.contains_key(key))
}

fn legacy_explorer_shortcut_value<'a>(raw: &'a toml::Value, key: &str) -> Option<&'a toml::Value> {
    raw.get("explorer")
        .and_then(toml::Value::as_table)
        .and_then(|explorer| explorer.get("shortcuts"))
        .and_then(toml::Value::as_table)
        .and_then(|shortcuts| shortcuts.get(key))
}

impl CommandsConfig {
    pub fn expand_placeholders(&mut self, managed_neovim_command: &str, base_command: &str) {
        if self
            .pane2_right_top
            .contains(crate::neovim::MANAGED_NEOVIM_COMMAND_PLACEHOLDER)
        {
            self.pane2_right_top = self.pane2_right_top.replace(
                crate::neovim::MANAGED_NEOVIM_COMMAND_PLACEHOLDER,
                managed_neovim_command,
            );
            return;
        }

        if self.pane2_right_top.trim() == DEFAULT_EDITOR_COMMAND
            || self.pane2_right_top.trim() == base_command.trim()
        {
            self.pane2_right_top = managed_neovim_command.to_string();
        }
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

impl Default for ShortcutBindings {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            commands: CommandsConfig::default(),
            shortcuts: ShortcutsConfig::default(),
            state: StateConfig::default(),
            aicoder: AicoderConfig::default(),
            git: GitConfig::default(),
            workspace: WorkspaceConfig::default(),
            neovim: crate::neovim::NeovimConfig::default(),
            extensions: std::collections::HashMap::new(),
            extension_configs: std::collections::HashMap::new(),
        }
    }
}

impl Default for CommandsConfig {
    fn default() -> Self {
        Self {
            pane1_left: "aicoder".to_string(),
            pane2_right_top: crate::neovim::NeovimConfig::default().build_launch_command(),
            pane3_right_bottom: "".to_string(),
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

impl Default for StateConfig {
    fn default() -> Self {
        Self {
            load_state_file: false,
        }
    }
}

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

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            default_path: "/".to_string(),
            extension_fields: std::collections::HashMap::new(),
        }
    }
}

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
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[derive(Debug, Deserialize)]
    struct ShortcutWrapper {
        shortcut: ShortcutBindings,
    }

    fn create_test_file_path(name: &str) -> std::path::PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        std::env::current_dir()
            .expect("current dir should exist")
            .join("target")
            .join(format!("{name}-{now}.toml"))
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

    #[test]
    fn commands_expand_managed_neovim_placeholder() {
        let mut commands = CommandsConfig {
            pane1_left: String::new(),
            pane2_right_top: crate::neovim::MANAGED_NEOVIM_COMMAND_PLACEHOLDER.to_string(),
            pane3_right_bottom: String::new(),
            sidebar_default: String::new(),
            output_default: String::new(),
        };

        commands.expand_placeholders("NVIM_APPNAME=vimai nvim -p", "nvim -p");

        assert_eq!(commands.pane2_right_top, "NVIM_APPNAME=vimai nvim -p");
    }

    #[test]
    fn config_load_upgrades_plain_nvim_command_to_managed_runtime() {
        let path = create_test_file_path("config-load-upgrades-nvim");
        let toml = r#"
[commands]
pane1_left = "explorer"
pane2_right_top = "nvim -p"
pane3_right_bottom = ""
sidebar_default = "explorer"
output_default = "explorer"

[shortcuts]
base_shortcut = "alt+shift"
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+s"]
new_tab = ["${base_shortcut}+t"]
focus_next = ["${base_shortcut}+n"]
focus_previous = ["${base_shortcut}+p"]
close_pane = ["${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+l"]
resize_width_decrease = ["${base_shortcut}+h"]
resize_height_increase = ["${base_shortcut}+k"]
resize_height_decrease = ["${base_shortcut}+j"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
nav_up = ["k", "up"]
nav_down = ["j", "down"]
nav_page_up = ["ctrl+b", "pageup"]
nav_page_down = ["ctrl+f", "pagedown"]
nav_open = ["enter", "right"]
nav_left = ["h", "left"]
nav_right = ["l", "right"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G", "d G", ": % d"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]

[state]
load_state_file = false

[aicoder]
endpoint = "http://127.0.0.1:11434/api/generate"
model = "qwen3.5:9b"
use_thinking_model = true
token_count = "32768"
no_of_parallel_requests = 1
attach_shortcut = ["@"]
refresh_shortcut = ["ctrl+r"]
summary_trigger_percent = 0.8
output_buffer_percent = 0.5
summary_percent = 0.2
default_show_mode = "raw"

[git]
default_path = "/"

[workspace]
base_path = "/"

[extensions]
"#;

        fs::write(&path, toml).expect("config fixture should be written");

        let config = Config::load(&path);

        assert_eq!(
            config.commands.pane2_right_top,
            "NVIM_APPNAME=vimai nvim -p"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn config_finalize_for_workspace_uses_repo_local_managed_runtime() {
        let mut config = Config::default();

        config.finalize_for_workspace(Path::new("/workspace"));

        assert_eq!(
            config.commands.pane2_right_top,
            "XDG_CONFIG_HOME=/workspace/.vimai/nvim/config XDG_DATA_HOME=/workspace/.vimai/nvim/data XDG_STATE_HOME=/workspace/.vimai/nvim/state XDG_CACHE_HOME=/workspace/.vimai/nvim/cache NVIM_APPNAME=vimai nvim -p"
        );
    }

    #[test]
    fn config_finalize_for_workspace_preserves_custom_editor_command() {
        let mut config = Config::default();
        config.commands.pane2_right_top = "hx".to_string();

        config.finalize_for_workspace(Path::new("/workspace"));

        assert_eq!(config.commands.pane2_right_top, "hx");
    }

    #[test]
    fn config_load_accepts_legacy_explorer_shortcut_location() {
        let path = create_test_file_path("config-load-legacy-explorer-shortcuts");
        let toml = r#"
[commands]
pane1_left = "explorer"
pane2_right_top = "${managed_neovim_command}"
pane3_right_bottom = ""
sidebar_default = "explorer"
output_default = "explorer"

[shortcuts]
base_shortcut = "alt+shift"
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+s"]
new_tab = ["${base_shortcut}+t"]
focus_next = ["${base_shortcut}+n"]
focus_previous = ["${base_shortcut}+p"]
close_pane = ["${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+l"]
resize_width_decrease = ["${base_shortcut}+h"]
resize_height_increase = ["${base_shortcut}+k"]
resize_height_decrease = ["${base_shortcut}+j"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
nav_up = ["k", "up"]
nav_down = ["j", "down"]
nav_page_up = ["ctrl+b", "pageup"]
nav_page_down = ["ctrl+f", "pagedown"]
nav_open = ["enter", "right"]
nav_left = ["h", "left"]
nav_right = ["l", "right"]

[explorer.shortcuts]
tree_up = ["k", "up"]
tree_down = ["j", "down"]
tree_open = ["l"]
tree_toggle = [" "]
tree_parent = ["esc", "left", "backspace"]
tree_create_dir_prefix = ["n"]
tree_create_dir = ["d"]
tree_create_file = ["f"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]

[state]
load_state_file = false

[aicoder]
endpoint = "http://127.0.0.1:11434/api/generate"
model = "qwen3.5:9b"
use_thinking_model = true
token_count = "32768"
no_of_parallel_requests = 1
attach_shortcut = ["@"]
refresh_shortcut = ["ctrl+r"]
summary_trigger_percent = 0.8
output_buffer_percent = 0.5
summary_percent = 0.2
default_show_mode = "raw"

[git]
default_path = "/"

[workspace]
base_path = "/"

[extensions]
"#;

        fs::write(&path, toml).expect("legacy config fixture should be written");

        let config = Config::load(&path);

        assert_eq!(
            config.shortcuts.file_search_popup,
            ShortcutBindings::new(&["alt+shift+e"])
        );
        assert_eq!(
            config.shortcuts.log_clear,
            ShortcutBindings::new(&["gg d G"])
        );
        assert_eq!(
            config.shortcuts.output_open,
            ShortcutBindings::new(&["enter"])
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn config_load_accepts_missing_workspace_section() {
        let path = create_test_file_path("config-load-missing-workspace");
        let toml = r#"
[commands]
pane1_left = "explorer"
pane2_right_top = "${managed_neovim_command}"
pane3_right_bottom = ""
sidebar_default = "explorer"
output_default = "explorer"

[shortcuts]
base_shortcut = "alt+shift"
split_vertical = ["${base_shortcut}+v"]
split_horizontal = ["${base_shortcut}+s"]
new_tab = ["${base_shortcut}+t"]
focus_next = ["${base_shortcut}+n"]
focus_previous = ["${base_shortcut}+p"]
close_pane = ["${base_shortcut}+w"]
reset_layout = ["${base_shortcut}+r"]
resize_width_increase = ["${base_shortcut}+l"]
resize_width_decrease = ["${base_shortcut}+h"]
resize_height_increase = ["${base_shortcut}+k"]
resize_height_decrease = ["${base_shortcut}+j"]
quit = ["${base_shortcut}+q"]
help = ["${base_shortcut}+m"]
nav_up = ["k", "up"]
nav_down = ["j", "down"]
nav_page_up = ["ctrl+b", "pageup"]
nav_page_down = ["ctrl+f", "pagedown"]
nav_open = ["enter", "right"]
nav_left = ["h", "left"]
nav_right = ["l", "right"]
file_search_popup = ["${base_shortcut}+e"]
log_clear = ["gg d G", "d G", ": % d"]
log_top = ["g g"]
log_bottom = ["G"]
output_open = ["enter"]

[state]
load_state_file = false

[aicoder]
endpoint = "http://127.0.0.1:11434/api/generate"
model = "qwen3.5:9b"
use_thinking_model = true
token_count = "32768"
no_of_parallel_requests = 1
attach_shortcut = ["@"]
refresh_shortcut = ["ctrl+r"]
summary_trigger_percent = 0.8
output_buffer_percent = 0.5
summary_percent = 0.2
default_show_mode = "raw"

[git]
default_path = "/"

[extensions]
"#;

        fs::write(&path, toml).expect("missing workspace fixture should be written");

        let config = Config::load(&path);

        assert_eq!(config.workspace.base_path, "/");

        let _ = fs::remove_file(&path);
    }
}
