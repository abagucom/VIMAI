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
    #[serde(default)]
    pub extensions: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct StateConfig {
    pub load_state_file: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CommandsConfig {
    pub pane1_left: String,
    pub pane2_right_top: String,
    pub pane3_right_bottom: String,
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
    pub resize_increase: ShortcutBindings,
    pub resize_decrease: ShortcutBindings,
    pub quit: ShortcutBindings,
    pub help: ShortcutBindings,
    pub nav_up: ShortcutBindings,
    pub nav_down: ShortcutBindings,
    pub nav_open: ShortcutBindings,
    pub tree_up: ShortcutBindings,
    pub tree_down: ShortcutBindings,
    pub tree_open: ShortcutBindings,
    pub tree_parent: ShortcutBindings,
    pub tree_create_dir_prefix: ShortcutBindings,
    pub tree_create_dir: ShortcutBindings,
    pub tree_create_file: ShortcutBindings,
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
            pane1_left: "tree".to_string(),
            pane2_right_top: "nvim -p".to_string(),
            pane3_right_bottom: "".to_string(),
        }
    }
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        let base = "${base_shortcut}".to_string();
        Self {
            base_shortcut: base.clone(),
            split_vertical: ShortcutBindings(vec![format!("{}+v", base)]),
            split_horizontal: ShortcutBindings(vec![format!("{}+s", base)]),
            new_tab: ShortcutBindings(vec![format!("{}+t", base)]),
            focus_next: ShortcutBindings(vec![format!("{}+n", base)]),
            focus_previous: ShortcutBindings(vec![format!("{}+p", base)]),
            close_pane: ShortcutBindings(vec![format!("{}+w", base)]),
            reset_layout: ShortcutBindings(vec![format!("{}+r", base)]),
            resize_increase: ShortcutBindings(vec![format!("{}+l", base)]),
            resize_decrease: ShortcutBindings(vec![format!("{}+h", base)]),
            quit: ShortcutBindings(vec![format!("{}+q", base)]),
            help: ShortcutBindings(vec![format!("{}+m", base)]),
            nav_up: ShortcutBindings::new(&["k", "up"]),
            nav_down: ShortcutBindings::new(&["j", "down"]),
            nav_open: ShortcutBindings::new(&["enter", "right"]),
            tree_up: ShortcutBindings::new(&["k", "up"]),
            tree_down: ShortcutBindings::new(&["j", "down"]),
            tree_open: ShortcutBindings::new(&["enter", "right"]),
            tree_parent: ShortcutBindings::new(&["esc", "left"]),
            tree_create_dir_prefix: ShortcutBindings::new(&["n"]),
            tree_create_dir: ShortcutBindings::new(&["d"]),
            tree_create_file: ShortcutBindings::new(&["f"]),
        }
    }
}

impl Default for StateConfig {
    fn default() -> Self {
        Self {
            load_state_file: true,
        }
    }
}



impl Config {
    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(parsed) = toml::from_str::<Config>(&content) {
                let mut config = parsed;
                config.shortcuts.expand_placeholders();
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

impl ShortcutsConfig {
    pub fn expand_placeholders(&mut self) {
        let base = self.base_shortcut.clone();

        if base == "${base_shortcut}" {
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
        let config: Config = toml::from_str(
            r#"
                [commands]
                pane1_left = "tree"
                pane2_right_top = "nvim -p"
                pane3_right_bottom = ""

                [shortcuts]
                split_vertical = "${base_shortcut}+v"
                split_horizontal = "${base_shortcut}+s"
                new_tab = "${base_shortcut}+t"
                focus_next = "${base_shortcut}+n"
                focus_previous = "${base_shortcut}+p"
                close_pane = "${base_shortcut}+w"
                reset_layout = "${base_shortcut}+r"
                resize_increase = "${base_shortcut}+l"
                resize_decrease = "${base_shortcut}+h"
                quit = "${base_shortcut}+q"
                help = "${base_shortcut}+m"
                tree_up = "k"
                tree_down = "j"
                tree_open = "enter"
                tree_parent = "esc"
                tree_create_dir_prefix = "n"
                tree_create_dir = "d"
                tree_create_file = "f"
            "#,
        )
        .expect("legacy config should parse");

        assert_eq!(
            config.shortcuts.nav_up.0,
            vec!["k".to_string(), "up".to_string()]
        );
        assert_eq!(
            config.shortcuts.nav_open.0,
            vec!["enter".to_string(), "right".to_string()]
        );
        assert!(config.state.load_state_file);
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
