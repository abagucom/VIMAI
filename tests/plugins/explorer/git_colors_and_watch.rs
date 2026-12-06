use ratatui::style::{Color, Modifier};
use std::fs;
use std::process::Command;
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::SidebarPlugin;

fn init_git_repo(dir: &std::path::Path) {
    let _ = Command::new("git").args(["init"]).current_dir(dir).output();
    let _ = Command::new("git").args(["config", "user.name", "Tester"]).current_dir(dir).output();
    let _ = Command::new("git").args(["config", "user.email", "test@example.com"]).current_dir(dir).output();
}

#[test]
fn explorer_styled_lines_renders_changed_files_in_red() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let file = dir.path().join("modified.txt");
    fs::write(&file, "initial").unwrap();
    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();
    fs::write(&file, "modified content").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_eq!(span.style.fg, Some(Color::Red));
                found_span = true;
            }
        }
    }
    assert!(found_span);
}

#[test]
fn explorer_poll_events_detects_git_commit_and_restores_original_color() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let file = dir.path().join("modified.txt");
    fs::write(&file, "initial").unwrap();
    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();
    fs::write(&file, "modified content").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let styled_before = plugin.render_styled_lines(40);
    let mut red_before = false;
    for line in &styled_before {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_eq!(span.style.fg, Some(Color::Red));
                red_before = true;
            }
        }
    }
    assert!(red_before);

    let _ = Command::new("git").args(["add", "modified.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "commit change"]).current_dir(dir.path()).output();

    std::thread::sleep(std::time::Duration::from_millis(120));
    assert!(plugin.poll_events());

    let styled_after = plugin.render_styled_lines(40);
    let mut found_after = false;
    for line in &styled_after {
        for span in &line.spans {
            if span.content == "modified.txt" {
                assert_ne!(span.style.fg, Some(Color::Red));
                assert_eq!(span.style.fg, None);
                found_after = true;
            }
        }
        assert!(!line.spans.iter().any(|s| s.content.contains("[M]")));
    }
    assert!(found_after);
}

#[test]
fn explorer_styled_lines_renders_new_files_in_green() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let file = dir.path().join("new_untracked.txt");
    fs::write(&file, "brand new file").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "new_untracked.txt" {
                assert_eq!(span.style.fg, Some(Color::Green));
                found_span = true;
            }
        }
    }
    assert!(found_span);
}

#[test]
fn explorer_styled_lines_renders_deleted_files_with_strikethrough() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("delete_me.txt");
    fs::write(&file, "will be deleted").unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = plugin.items.iter().position(|i| i.path == file).unwrap();
    plugin.delete_selected();

    assert!(!file.exists());
    assert!(plugin.items.iter().any(|i| i.path == file && i.is_deleted));

    let styled_lines = plugin.render_styled_lines(40);
    let mut found_span = false;
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "delete_me.txt" {
                assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
                found_span = true;
            }
        }
    }
    assert!(found_span);
}

#[test]
fn deleted_file_content_is_previewable_without_affecting_git_status() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let file = dir.path().join("deleted_tracked.txt");
    fs::write(&file, "precious original content").unwrap();
    let _ = Command::new("git").args(["add", "deleted_tracked.txt"]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "add tracked file"]).current_dir(dir.path()).output();
    fs::remove_file(&file).unwrap();

    let status_before = Command::new("git").args(["status", "--porcelain"]).current_dir(dir.path()).output().unwrap();
    let status_str_before = String::from_utf8_lossy(&status_before.stdout).to_string();
    assert!(status_str_before.contains("D deleted_tracked.txt"));

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.rebuild_tree();

    let deleted_item = plugin.items.iter().find(|i| i.path == file).unwrap();
    assert!(deleted_item.is_deleted);

    let preview_path = plugin.get_preview_path_for_item(deleted_item);
    assert!(preview_path.exists());
    assert_eq!(fs::read_to_string(&preview_path).unwrap(), "precious original content");
    assert!(!file.exists());

    let status_after = Command::new("git").args(["status", "--porcelain"]).current_dir(dir.path()).output().unwrap();
    assert_eq!(status_str_before, String::from_utf8_lossy(&status_after.stdout).to_string());
}

#[test]
fn explorer_parent_folder_changes_to_same_red_color_when_file_is_modified() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let sub_dir = dir.path().join("src").join("sub");
    fs::create_dir_all(&sub_dir).unwrap();
    let file = sub_dir.join("app.rs");
    fs::write(&file, "fn init() {}").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init app"]).current_dir(dir.path()).output();
    fs::write(&file, "fn init() { panic!(); }").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.expanded.insert(dir.path().join("src"));
    plugin.expanded.insert(sub_dir.clone());
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let root_name = dir.path().file_name().unwrap().to_string_lossy();
    let (mut file_red, mut sub_red, mut src_red, mut root_red) = (false, false, false, false);

    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "app.rs" {
                assert_eq!(span.style.fg, Some(Color::Red));
                file_red = true;
            } else if span.content == "sub" {
                assert_eq!(span.style.fg, Some(Color::Red));
                sub_red = true;
            } else if span.content == "src" {
                assert_eq!(span.style.fg, Some(Color::Red));
                src_red = true;
            } else if span.content.contains(&*root_name) {
                assert_eq!(span.style.fg, Some(Color::Red));
                root_red = true;
            }
        }
    }
    assert!(file_red && sub_red && src_red && root_red);
}

#[test]
fn explorer_parent_folder_changes_to_same_green_color_when_file_is_new_or_untracked() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    fs::write(dir.path().join("README.md"), "# Readme").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "initial commit"]).current_dir(dir.path()).output();

    let comp_dir = dir.path().join("components");
    fs::create_dir_all(&comp_dir).unwrap();
    fs::write(comp_dir.join("button.rs"), "pub struct Button;").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.expanded.insert(comp_dir.clone());
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    let root_name = dir.path().file_name().unwrap().to_string_lossy();
    let (mut button_green, mut comp_green, mut root_green) = (false, false, false);
    for line in &styled_lines {
        for span in &line.spans {
            if span.content == "button.rs" {
                assert_eq!(span.style.fg, Some(Color::Green));
                button_green = true;
            } else if span.content == "components" {
                assert_eq!(span.style.fg, Some(Color::Green));
                comp_green = true;
            } else if span.content.contains(&*root_name) {
                assert_eq!(span.style.fg, Some(Color::Green));
                root_green = true;
            }
        }
    }
    assert!(button_green && comp_green && root_green);
}

#[test]
fn explorer_collapsed_parent_folder_still_reflects_descendant_change_color() {
    let dir = tempdir().unwrap();
    init_git_repo(dir.path());
    let sub_dir = dir.path().join("src");
    fs::create_dir_all(&sub_dir).unwrap();
    let file = sub_dir.join("lib.rs");
    fs::write(&file, "pub fn hello() {}").unwrap();
    let _ = Command::new("git").args(["add", "."]).current_dir(dir.path()).output();
    let _ = Command::new("git").args(["commit", "-m", "init"]).current_dir(dir.path()).output();
    fs::write(&file, "pub fn hello() { println!(\"changed\"); }").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.expanded.remove(&sub_dir);
    plugin.rebuild_tree();

    let styled_lines = plugin.render_styled_lines(40);
    assert!(styled_lines.iter().any(|line| {
        line.spans.iter().any(|s| s.content == "src" && s.style.fg == Some(Color::Red))
    }));
}
