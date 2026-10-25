use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub const INIT_SCRIPT_NAME: &str = "init_script.sh";
pub const INIT_SCRIPT_COMMAND_ID: &str = "init_script";
pub const INIT_SCRIPT_COMMAND_LABEL: &str = "init_script.sh";

pub const DEFAULT_INIT_SCRIPT_CONTENT: &str = r#"#!/bin/bash
# ==============================================================================
# VIMAI Terminal Initialization Script (init_script.sh)
# ==============================================================================
# This script runs automatically whenever any terminal pane is opened or split.
# Environment variables from .env (e.g. {{VAR_NAME}}) are substituted automatically.
# When an interactive command (e.g. 'su - <user>' or 'sudo') prompts for a password,
# it is answered automatically using the matching {{ENV_VAR}} from your .env file.
#
# Example:
#   su - priti
#   {{PRITI_PASSWORD}}
#   cd Desktop/llama
#   ls -ltr
# ==============================================================================

# su - priti
# {{PRITI_PASSWORD}}
# cd Desktop/llama
# ls -ltr
"#;

pub fn find_init_script_path(workspace_root: &Path) -> Option<PathBuf> {
    let candidates = [
        workspace_root.join(INIT_SCRIPT_NAME),
        workspace_root.join(".vimai").join(INIT_SCRIPT_NAME),
        workspace_root.join(".bashrc"),
        workspace_root.join(".vimai").join(".bashrc"),
        workspace_root.join("rc.local"),
        workspace_root.join(".vimai").join("rc.local"),
        workspace_root.join("init.sh"),
    ];
    candidates.into_iter().find(|candidate| candidate.exists())
}

pub fn ensure_init_script(workspace_root: &Path) -> PathBuf {
    if let Some(existing) = find_init_script_path(workspace_root) {
        return existing;
    }
    let target = workspace_root.join(INIT_SCRIPT_NAME);
    if !target.exists() {
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&target, DEFAULT_INIT_SCRIPT_CONTENT);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(metadata) = fs::metadata(&target) {
                let mut perms = metadata.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&target, perms);
            }
        }
    }
    target
}

pub fn load_env_file(workspace_root: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();

    let candidates = [
        workspace_root.join(".env"),
        workspace_root.join(".vimai").join(".env"),
    ];

    for candidate in candidates {
        if let Ok(content) = fs::read_to_string(candidate) {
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
                    map.insert(k, v);
                }
            }
        }
    }

    map
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitScriptStep {
    pub command: String,
    pub password_var: Option<String>,
}

pub fn parse_init_script_lines(content: &str) -> Vec<InitScriptStep> {
    let raw_lines: Vec<&str> = content
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    let mut steps: Vec<InitScriptStep> = Vec::new();
    let re_placeholder = regex::Regex::new(r"^\{\{([a-zA-Z0-9_]+)\}\}$").unwrap();
    let re_su = regex::Regex::new(r"^su\s+(?:-\s+)?([a-zA-Z0-9_-]+)").unwrap();
    let re_sudo = regex::Regex::new(r"^sudo(?:\s+-u\s+([a-zA-Z0-9_-]+))?").unwrap();

    for line in raw_lines {
        if let Some(caps) = re_placeholder.captures(line) {
            let var_name = caps[1].to_string();
            if let Some(last) = steps.last_mut() {
                last.password_var = Some(var_name);
            } else {
                steps.push(InitScriptStep {
                    command: line.to_string(),
                    password_var: Some(var_name),
                });
            }
        } else {
            let user = if let Some(caps) = re_su.captures(line) {
                caps.get(1).map(|m| m.as_str())
            } else if let Some(caps) = re_sudo.captures(line) {
                caps.get(1).map(|m| m.as_str())
            } else {
                None
            };

            let is_su_or_sudo = re_su.is_match(line) || re_sudo.is_match(line);
            let default_password_var = if let Some(u) = user {
                let cleaned: String = u
                    .to_uppercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                Some(format!("{}_PASSWORD", cleaned))
            } else if is_su_or_sudo {
                Some("PASSWORD".to_string())
            } else {
                None
            };

            steps.push(InitScriptStep {
                command: line.to_string(),
                password_var: default_password_var,
            });
        }
    }

    steps
}

pub fn substitute_env_vars(text: &str, env: &HashMap<String, String>) -> String {
    let re_curly = regex::Regex::new(r"\{\{([a-zA-Z0-9_]+)\}\}").unwrap();
    let res1 = re_curly.replace_all(text, |caps: &regex::Captures| {
        let key = &caps[1];
        if let Some(val) = env.get(key) {
            val.to_string()
        } else if let Ok(val) = std::env::var(key) {
            val
        } else {
            caps[0].to_string()
        }
    });

    let re_bracket = regex::Regex::new(r"\$\{([a-zA-Z0-9_]+)\}").unwrap();
    let res2 = re_bracket.replace_all(&res1, |caps: &regex::Captures| {
        let key = &caps[1];
        if let Some(val) = env.get(key) {
            val.to_string()
        } else if let Ok(val) = std::env::var(key) {
            val
        } else {
            caps[0].to_string()
        }
    });

    let re_dollar = regex::Regex::new(r"\$([a-zA-Z0-9_]+)").unwrap();
    let res3 = re_dollar.replace_all(&res2, |caps: &regex::Captures| {
        let key = &caps[1];
        if let Some(val) = env.get(key) {
            val.to_string()
        } else if let Ok(val) = std::env::var(key) {
            val
        } else {
            caps[0].to_string()
        }
    });

    res3.into_owned()
}

pub fn is_password_prompt(data: &str) -> bool {
    let clean = strip_ansi_escapes::strip(data);
    let text = String::from_utf8_lossy(&clean);
    let trimmed = text.trim_end();
    let re1 = regex::Regex::new(r"(?i)(?:password|Password|PASSWORD)[^:\n]*:\s*$").unwrap();
    let re2 = regex::Regex::new(r"(?i)\[sudo\] password for [^:\n]*:\s*$").unwrap();
    re1.is_match(trimmed) || re2.is_match(trimmed)
}

pub fn is_shell_prompt(data: &str) -> bool {
    let clean = strip_ansi_escapes::strip(data);
    let text = String::from_utf8_lossy(&clean);
    let trimmed = text.trim_end();
    let re = regex::Regex::new(r"[#$%>]\s*$").unwrap();
    re.is_match(trimmed) || trimmed.ends_with('$') || trimmed.ends_with('#')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_steps_with_password_placeholder() {
        let content = "su - priti\n{{PRITI_PASSWORD}}\ncd Desktop\n";
        let steps = parse_init_script_lines(content);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].command, "su - priti");
        assert_eq!(steps[0].password_var.as_deref(), Some("PRITI_PASSWORD"));
        assert_eq!(steps[1].command, "cd Desktop");
        assert_eq!(steps[1].password_var, None);
    }

    #[test]
    fn detects_prompts() {
        assert!(is_password_prompt("[sudo] password for ajha: "));
        assert!(is_password_prompt("Password:"));
        assert!(!is_password_prompt("Welcome to bash"));

        assert!(is_shell_prompt("ajha@host:~$ "));
        assert!(is_shell_prompt("root@host:# "));
    }
}

