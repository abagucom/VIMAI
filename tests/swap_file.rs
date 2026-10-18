use std::fs;
use tempfile::tempdir;
use vimai::swap_file::{find_swap_files, process_swap_files};

#[test]
fn find_swap_files_detects_swp_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let swap_file = dir.path().join(".main.rs.swp");
    fs::write(&swap_file, "b0VIM").unwrap();

    let found = find_swap_files(&target_file, dir.path());
    assert!(found.contains(&swap_file));
}

#[test]
fn find_swap_files_no_swap_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let found = find_swap_files(&target_file, dir.path());
    assert!(found.is_empty());
}

#[test]
fn process_swap_files_deletes_swap_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let swap_file = dir.path().join(".main.rs.swp");
    fs::write(&swap_file, "b0VIM").unwrap();

    let result = process_swap_files(&target_file, "delete", dir.path());
    assert_eq!(result.deleted_swap_files.len(), 1);
    assert!(!swap_file.exists());
}

#[test]
fn process_swap_files_no_op_when_no_swap() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("lib.rs");
    fs::write(&target_file, "pub mod app;").unwrap();

    let result = process_swap_files(&target_file, "delete", dir.path());
    assert!(result.deleted_swap_files.is_empty());
}

