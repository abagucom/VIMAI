use std::{
    collections::HashMap,
    env, fs,
    path::Path,
};

use super::types::Config;

pub struct ConfigManager;

impl ConfigManager {
    pub fn defaults() -> Config {
        let mut cfg = Config::default();
        Self::expand_placeholders(&mut cfg, &HashMap::new());
        cfg
    }

    pub fn load_env_bindings(cwd: &Path) -> HashMap<String, String> {
        let mut bindings = HashMap::new();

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

        let re_bracket = regex::Regex::new(r"\$\{([a-zA-Z0-9_]+)\}").unwrap();
        let result3 = re_bracket.replace_all(&result2, |caps: &regex::Captures| {
            let var = &caps[1];
            if let Some(val) = env_bindings.get(var) {
                val.to_string()
            } else if let Ok(val) = env::var(var) {
                val
            } else {
                caps[0].to_string()
            }
        });

        let re_dollar = regex::Regex::new(r"\$([a-zA-Z0-9_]+)").unwrap();
        let result4 = re_dollar.replace_all(&result3, |caps: &regex::Captures| {
            let var = &caps[1];
            if let Some(val) = env_bindings.get(var) {
                val.to_string()
            } else if let Ok(val) = env::var(var) {
                val
            } else {
                caps[0].to_string()
            }
        });

        result4.into_owned()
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
        expand(&mut cfg.shortcuts.next_tab);
        expand(&mut cfg.shortcuts.previous_tab);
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
        expand(&mut cfg.shortcuts.nav_up);
        expand(&mut cfg.shortcuts.nav_down);
        expand(&mut cfg.shortcuts.nav_page_up);
        expand(&mut cfg.shortcuts.nav_page_down);
        expand(&mut cfg.shortcuts.nav_open);
        expand(&mut cfg.shortcuts.nav_open_alt);
        expand(&mut cfg.shortcuts.nav_left);
        expand(&mut cfg.shortcuts.nav_right);
        expand(&mut cfg.shortcuts.file_search_popup);
        expand(&mut cfg.shortcuts.search);
        expand(&mut cfg.shortcuts.explorer);
        expand(&mut cfg.shortcuts.aicoder);
        expand(&mut cfg.shortcuts.open_file);
        expand(&mut cfg.shortcuts.open_folder);
        expand(&mut cfg.shortcuts.new_file);
        expand(&mut cfg.shortcuts.save_file);
        expand(&mut cfg.shortcuts.rename);
        expand(&mut cfg.shortcuts.accessibility_help);
        expand(&mut cfg.shortcuts.toggle_accessibility);
        expand(&mut cfg.shortcuts.toggle_high_contrast);
        expand(&mut cfg.shortcuts.toggle_screen_reader);
        expand(&mut cfg.shortcuts.toggle_reduced_motion);
        expand(&mut cfg.shortcuts.skip_to_main);
        expand(&mut cfg.shortcuts.toggle_pane_expand);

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

        let system_paths = [
            Path::new("/etc/vimai/vimai.toml"),
            Path::new("/usr/local/share/vimai/vimai.toml"),
        ];
        for sys_path in &system_paths {
            if sys_path.exists() {
                if let Ok(content) = fs::read_to_string(sys_path) {
                    if let Ok(parsed) = toml::from_str::<Config>(&content) {
                        base_config = parsed;
                        break;
                    }
                }
            }
        }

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

