use std::fs;
use tempfile::tempdir;
use vimai::pid::{kill_existing_vimai_instances, remove_pid_file};

#[test]
fn kill_existing_vimai_instances_creates_pid_file_when_missing() {
    let dir = tempdir().unwrap();
    let pid_file = dir.path().join("temp").join("vimai.pid");

    assert!(!pid_file.exists());
    kill_existing_vimai_instances(dir.path());

    assert!(pid_file.exists(), "pid file should be created");
    let content = fs::read_to_string(&pid_file).unwrap();
    let written_pid: u32 = content.trim().parse().unwrap();
    assert_eq!(written_pid, std::process::id());
}

#[test]
fn kill_existing_vimai_instances_overwrites_existing_pid_file() {
    let dir = tempdir().unwrap();
    let temp_dir = dir.path().join("temp");
    fs::create_dir_all(&temp_dir).unwrap();
    let pid_file = temp_dir.join("vimai.pid");
    fs::write(&pid_file, "99999999").unwrap();

    kill_existing_vimai_instances(dir.path());

    let content = fs::read_to_string(&pid_file).unwrap();
    let written_pid: u32 = content.trim().parse().unwrap();
    assert_eq!(written_pid, std::process::id());
}

#[test]
fn kill_existing_vimai_instances_called_twice_is_idempotent() {
    let dir = tempdir().unwrap();
    kill_existing_vimai_instances(dir.path());
    kill_existing_vimai_instances(dir.path());
    let pid_file = dir.path().join("temp").join("vimai.pid");
    assert!(pid_file.exists());
}

#[test]
fn remove_pid_file_deletes_existing_file() {
    let dir = tempdir().unwrap();
    let temp_dir = dir.path().join("temp");
    fs::create_dir_all(&temp_dir).unwrap();
    let pid_file = temp_dir.join("vimai.pid");
    fs::write(&pid_file, "12345").unwrap();
    assert!(pid_file.exists());

    remove_pid_file(dir.path());

    assert!(!pid_file.exists(), "pid file should be deleted");
}

#[test]
fn remove_pid_file_does_not_panic_when_file_missing() {
    let dir = tempdir().unwrap();
    remove_pid_file(dir.path());
}

#[test]
fn kill_then_remove_pid_file_leaves_no_file() {
    let dir = tempdir().unwrap();
    kill_existing_vimai_instances(dir.path());
    remove_pid_file(dir.path());
    let pid_file = dir.path().join("temp").join("vimai.pid");
    assert!(!pid_file.exists());
}
