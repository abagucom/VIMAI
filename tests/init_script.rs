use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;
use vimai::init_script::{
    ensure_init_script, find_init_script_path, is_password_prompt, is_shell_prompt,
    load_env_file, parse_init_script_lines, substitute_env_vars,
};

#[test]
fn find_init_script_path_returns_none_when_missing() {
    let dir = tempdir().unwrap();
    let result = find_init_script_path(dir.path());
    assert!(result.is_none());
}

#[test]
fn find_init_script_path_finds_existing_script() {
    let dir = tempdir().unwrap();
    let vimai_dir = dir.path().join(".vimai");
    fs::create_dir(&vimai_dir).unwrap();
    let script = vimai_dir.join("init_script.sh");
    fs::write(&script, "#!/bin/bash\necho hello").unwrap();

    let result = find_init_script_path(dir.path());
    assert!(result.is_some());
    assert_eq!(result.unwrap(), script);
}

#[test]
fn ensure_init_script_creates_script_if_missing() {
    let dir = tempdir().unwrap();
    let path = ensure_init_script(dir.path());
    assert!(path.exists());
    let content = fs::read_to_string(&path).unwrap();
    assert!(!content.is_empty());
}

#[test]
fn ensure_init_script_returns_existing_path() {
    let dir = tempdir().unwrap();
    let first = ensure_init_script(dir.path());
    let second = ensure_init_script(dir.path());
    assert_eq!(first, second);
}

#[test]
fn load_env_file_returns_empty_when_no_env_file() {
    let dir = tempdir().unwrap();
    let result = load_env_file(dir.path());
    assert!(result.is_empty());
}

#[test]
fn load_env_file_parses_key_value_pairs() {
    let dir = tempdir().unwrap();
    let vimai_dir = dir.path().join(".vimai");
    fs::create_dir(&vimai_dir).unwrap();
    let env_file = vimai_dir.join(".env");
    fs::write(&env_file, "FOO=bar\nBAZ=qux\n").unwrap();

    let result = load_env_file(dir.path());
    assert_eq!(result.get("FOO").map(|s| s.as_str()), Some("bar"));
    assert_eq!(result.get("BAZ").map(|s| s.as_str()), Some("qux"));
}

#[test]
fn parse_init_script_lines_basic_commands() {
    let content = "echo hello\nls -la\n";
    let steps = parse_init_script_lines(content);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].command, "echo hello");
    assert_eq!(steps[1].command, "ls -la");
}

#[test]
fn parse_init_script_lines_with_password_placeholder() {
    let content = "su - priti\n{{PRITI_PASSWORD}}\ncd Desktop\n";
    let steps = parse_init_script_lines(content);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].command, "su - priti");
    assert_eq!(steps[0].password_var.as_deref(), Some("PRITI_PASSWORD"));
    assert_eq!(steps[1].command, "cd Desktop");
    assert_eq!(steps[1].password_var, None);
}

#[test]
fn parse_init_script_lines_skips_blank_lines() {
    let content = "echo start\n\necho end\n";
    let steps = parse_init_script_lines(content);
    assert_eq!(steps.len(), 2);
}

#[test]
fn substitute_env_vars_replaces_vars() {
    let mut env = HashMap::new();
    env.insert("HOME".to_string(), "/home/user".to_string());
    let result = substitute_env_vars("cd $HOME", &env);
    assert_eq!(result, "cd /home/user");
}

#[test]
fn substitute_env_vars_unknown_var_stays() {
    let env = HashMap::new();
    let result = substitute_env_vars("echo $UNKNOWN", &env);
    assert_eq!(result, "echo $UNKNOWN");
}

#[test]
fn is_password_prompt_detects_sudo() {
    assert!(is_password_prompt("[sudo] password for ajha: "));
    assert!(is_password_prompt("Password:"));
    assert!(is_password_prompt("Enter password: "));
}

#[test]
fn is_password_prompt_does_not_match_normal_output() {
    assert!(!is_password_prompt("Welcome to bash"));
    assert!(!is_password_prompt("Hello, world!"));
}

#[test]
fn is_shell_prompt_detects_bash_prompt() {
    assert!(is_shell_prompt("ajha@host:~$ "));
    assert!(is_shell_prompt("root@host:# "));
}

#[test]
fn is_shell_prompt_does_not_match_normal_output() {
    assert!(!is_shell_prompt("Hello from bash"));
    assert!(!is_shell_prompt("compiling..."));
}

