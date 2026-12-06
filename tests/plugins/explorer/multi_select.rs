use crossterm::event::{KeyCode, KeyModifiers};
use std::fs;
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn explorer_multi_select_space_shift_esc_and_compare_shortcut() {
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("alpha.txt");
    let f2 = dir.path().join("beta.txt");
    let f3 = dir.path().join("gamma.txt");
    fs::write(&f1, "one").unwrap();
    fs::write(&f2, "two").unwrap();
    fs::write(&f3, "three").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let alpha_pos = plugin.items.iter().position(|i| i.path == f1).unwrap();
    let beta_pos = plugin.items.iter().position(|i| i.path == f2).unwrap();

    let early_cmds = plugin.handle_key(KeyCode::Char('c'), KeyModifiers::empty(), &cfg);
    assert!(early_cmds
        .iter()
        .any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("at least 2 files"))));

    plugin.set_selected_index(beta_pos);
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone()]);

    plugin.set_selected_index(alpha_pos);
    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone(), f1.clone()]);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("✓ ▤ alpha.txt")));
    assert!(lines.iter().any(|l| l.contains("✓ ▤ beta.txt")));
    let styled = plugin.render_styled_lines(40);
    assert!(styled.iter().any(|l| l.spans.iter().any(|s| s.content.contains("✓"))));

    let cmp_cmds = plugin.handle_key(KeyCode::Char('c'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmp_cmds, vec![SidebarCommand::CompareFiles(vec![f2.clone(), f1.clone()])]);

    let _ = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_files, vec![f2.clone()]);

    let _ = plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(plugin.selected_files.is_empty());

    plugin.set_selected_index(alpha_pos);
    let _ = plugin.handle_key(KeyCode::Down, KeyModifiers::SHIFT, &cfg);
    assert_eq!(plugin.selected_files, vec![f1, f2]);
}
