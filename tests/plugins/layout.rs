use crossterm::event::{KeyCode, KeyModifiers};
use vimai::config::Config;
use vimai::plugins::layout::LayoutPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn layout_plugin_id_is_correct() {
    let plugin = LayoutPlugin::new();
    assert_eq!(plugin.id(), "layout");
}

#[test]
fn layout_plugin_initial_selected_index_is_zero() {
    let plugin = LayoutPlugin::new();
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn layout_plugin_navigates_down() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
}

#[test]
fn layout_plugin_navigates_up() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn layout_plugin_key_1_triggers_split_vertical() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::SplitVertical]);
}

#[test]
fn layout_plugin_key_2_triggers_split_horizontal() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::SplitHorizontal]);
}

#[test]
fn layout_plugin_key_9_triggers_reset_layout() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('9'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::ResetLayout]);
}

#[test]
fn layout_plugin_render_lines_count() {
    let plugin = LayoutPlugin::new();
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 9);
}

#[test]
fn layout_plugin_render_lines_content() {
    let plugin = LayoutPlugin::new();
    let lines = plugin.render_lines(40);
    assert!(lines[0].contains("Split Pane Vertically"));
}

