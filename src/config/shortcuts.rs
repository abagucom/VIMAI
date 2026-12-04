use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutsConfig {
    #[serde(default = "default_base_shortcut")]
    pub base_shortcut: String,
    #[serde(default = "default_split_vertical")]
    pub split_vertical: Vec<String>,
    #[serde(default = "default_split_horizontal")]
    pub split_horizontal: Vec<String>,
    #[serde(default = "default_new_tab")]
    pub new_tab: Vec<String>,
    #[serde(default = "default_next_tab")]
    pub next_tab: Vec<String>,
    #[serde(default = "default_previous_tab")]
    pub previous_tab: Vec<String>,
    #[serde(default = "default_focus_next")]
    pub focus_next: Vec<String>,
    #[serde(default = "default_focus_previous")]
    pub focus_previous: Vec<String>,
    #[serde(default = "default_close_pane")]
    pub close_pane: Vec<String>,
    #[serde(default = "default_reset_layout")]
    pub reset_layout: Vec<String>,
    #[serde(default = "default_resize_width_increase")]
    pub resize_width_increase: Vec<String>,
    #[serde(default = "default_resize_width_decrease")]
    pub resize_width_decrease: Vec<String>,
    #[serde(default = "default_resize_height_increase")]
    pub resize_height_increase: Vec<String>,
    #[serde(default = "default_resize_height_decrease")]
    pub resize_height_decrease: Vec<String>,
    #[serde(default = "default_quit")]
    pub quit: Vec<String>,
    #[serde(default = "default_help")]
    pub help: Vec<String>,
    #[serde(default = "default_save_workspace")]
    pub save_workspace: Vec<String>,
    #[serde(default = "default_command_palette")]
    pub command_palette: Vec<String>,
    #[serde(default = "default_nav_up")]
    pub nav_up: Vec<String>,
    #[serde(default = "default_nav_down")]
    pub nav_down: Vec<String>,
    #[serde(default = "default_nav_page_up")]
    pub nav_page_up: Vec<String>,
    #[serde(default = "default_nav_page_down")]
    pub nav_page_down: Vec<String>,
    #[serde(default = "default_nav_open")]
    pub nav_open: Vec<String>,
    #[serde(default = "default_nav_open_alt")]
    pub nav_open_alt: Vec<String>,
    #[serde(default = "default_nav_left")]
    pub nav_left: Vec<String>,
    #[serde(default = "default_nav_right")]
    pub nav_right: Vec<String>,
    #[serde(default = "default_file_search_popup")]
    pub file_search_popup: Vec<String>,
    #[serde(default = "default_search")]
    pub search: Vec<String>,
    #[serde(default = "default_explorer")]
    pub explorer: Vec<String>,
    #[serde(default = "default_aicoder")]
    pub aicoder: Vec<String>,
    #[serde(default = "default_open_file")]
    pub open_file: Vec<String>,
    #[serde(default = "default_open_folder")]
    pub open_folder: Vec<String>,
    #[serde(default = "default_new_file")]
    pub new_file: Vec<String>,
    #[serde(default = "default_save_file")]
    pub save_file: Vec<String>,
    #[serde(default = "default_rename")]
    pub rename: Vec<String>,
    #[serde(default = "default_accessibility_help")]
    pub accessibility_help: Vec<String>,
    #[serde(default = "default_toggle_accessibility")]
    pub toggle_accessibility: Vec<String>,
    #[serde(default = "default_toggle_high_contrast")]
    pub toggle_high_contrast: Vec<String>,
    #[serde(default = "default_toggle_screen_reader")]
    pub toggle_screen_reader: Vec<String>,
    #[serde(default = "default_toggle_reduced_motion")]
    pub toggle_reduced_motion: Vec<String>,
    #[serde(default = "default_skip_to_main")]
    pub skip_to_main: Vec<String>,
    #[serde(default = "default_toggle_pane_expand")]
    pub toggle_pane_expand: Vec<String>,
}

fn default_base_shortcut() -> String {
    "alt".to_string()
}
fn default_split_vertical() -> Vec<String> {
    vec!["${base_shortcut}+v".to_string()]
}
fn default_split_horizontal() -> Vec<String> {
    vec!["${base_shortcut}+h".to_string()]
}
fn default_new_tab() -> Vec<String> {
    vec!["${base_shortcut}+t".to_string()]
}
fn default_next_tab() -> Vec<String> {
    vec!["${base_shortcut}+]".to_string()]
}
fn default_previous_tab() -> Vec<String> {
    vec!["${base_shortcut}+[".to_string()]
}
fn default_focus_next() -> Vec<String> {
    vec!["tab".to_string()]
}
fn default_focus_previous() -> Vec<String> {
    vec!["shift+tab".to_string()]
}
fn default_close_pane() -> Vec<String> {
    vec!["ctrl+w".to_string(), "${base_shortcut}+w".to_string()]
}
fn default_reset_layout() -> Vec<String> {
    vec!["${base_shortcut}+r".to_string()]
}
fn default_resize_width_increase() -> Vec<String> {
    vec!["${base_shortcut}+right".to_string()]
}
fn default_resize_width_decrease() -> Vec<String> {
    vec!["${base_shortcut}+left".to_string()]
}
fn default_resize_height_increase() -> Vec<String> {
    vec!["${base_shortcut}+up".to_string()]
}
fn default_resize_height_decrease() -> Vec<String> {
    vec!["${base_shortcut}+down".to_string()]
}
fn default_quit() -> Vec<String> {
    vec!["${base_shortcut}+q".to_string()]
}
fn default_help() -> Vec<String> {
    vec!["${base_shortcut}+m".to_string()]
}
fn default_save_workspace() -> Vec<String> {
    vec!["${base_shortcut}+s".to_string()]
}
fn default_command_palette() -> Vec<String> {
    vec![
        "${base_shortcut}+p".to_string(),
        "ctrl+shift+p".to_string(),
    ]
}
fn default_nav_up() -> Vec<String> {
    vec!["up".to_string()]
}
fn default_nav_down() -> Vec<String> {
    vec!["down".to_string()]
}
fn default_nav_page_up() -> Vec<String> {
    vec!["ctrl+b".to_string(), "pageup".to_string()]
}
fn default_nav_page_down() -> Vec<String> {
    vec!["ctrl+f".to_string(), "pagedown".to_string()]
}
fn default_nav_open() -> Vec<String> {
    vec!["enter".to_string(), "right".to_string()]
}
fn default_nav_open_alt() -> Vec<String> {
    vec!["right".to_string()]
}
fn default_nav_left() -> Vec<String> {
    vec!["left".to_string()]
}
fn default_nav_right() -> Vec<String> {
    vec!["right".to_string()]
}
fn default_file_search_popup() -> Vec<String> {
    vec!["ctrl+e".to_string(), "${base_shortcut}+e".to_string()]
}
fn default_search() -> Vec<String> {
    vec![
        "ctrl+shift+f".to_string(),
        "${base_shortcut}+f".to_string(),
        "${base_shortcut}+shift+f".to_string(),
    ]
}
fn default_explorer() -> Vec<String> {
    vec![
        "ctrl+shift+e".to_string(),
        "${base_shortcut}+shift+e".to_string(),
    ]
}
fn default_aicoder() -> Vec<String> {
    vec![
        "${base_shortcut}+a".to_string(),
        "ctrl+shift+a".to_string(),
    ]
}
fn default_open_file() -> Vec<String> {
    vec!["ctrl+o".to_string()]
}
fn default_open_folder() -> Vec<String> {
    vec!["ctrl+k ctrl+o".to_string()]
}
fn default_new_file() -> Vec<String> {
    vec!["ctrl+n".to_string()]
}
fn default_save_file() -> Vec<String> {
    vec!["ctrl+s".to_string()]
}
fn default_rename() -> Vec<String> {
    vec!["f2".to_string()]
}
fn default_accessibility_help() -> Vec<String> {
    vec!["f1".to_string(), "${base_shortcut}+?".to_string()]
}
fn default_toggle_accessibility() -> Vec<String> {
    vec!["${base_shortcut}+f1".to_string()]
}
fn default_toggle_high_contrast() -> Vec<String> {
    vec!["${base_shortcut}+f2".to_string()]
}
fn default_toggle_screen_reader() -> Vec<String> {
    vec!["${base_shortcut}+f3".to_string()]
}
fn default_toggle_reduced_motion() -> Vec<String> {
    vec!["${base_shortcut}+f4".to_string()]
}
fn default_skip_to_main() -> Vec<String> {
    vec!["f6".to_string()]
}
fn default_toggle_pane_expand() -> Vec<String> {
    vec!["${base_shortcut}+z".to_string()]
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            base_shortcut: default_base_shortcut(),
            split_vertical: default_split_vertical(),
            split_horizontal: default_split_horizontal(),
            new_tab: default_new_tab(),
            next_tab: default_next_tab(),
            previous_tab: default_previous_tab(),
            focus_next: default_focus_next(),
            focus_previous: default_focus_previous(),
            close_pane: default_close_pane(),
            reset_layout: default_reset_layout(),
            resize_width_increase: default_resize_width_increase(),
            resize_width_decrease: default_resize_width_decrease(),
            resize_height_increase: default_resize_height_increase(),
            resize_height_decrease: default_resize_height_decrease(),
            quit: default_quit(),
            help: default_help(),
            save_workspace: default_save_workspace(),
            command_palette: default_command_palette(),
            nav_up: default_nav_up(),
            nav_down: default_nav_down(),
            nav_page_up: default_nav_page_up(),
            nav_page_down: default_nav_page_down(),
            nav_open: default_nav_open(),
            nav_open_alt: default_nav_open_alt(),
            nav_left: default_nav_left(),
            nav_right: default_nav_right(),
            file_search_popup: default_file_search_popup(),
            search: default_search(),
            explorer: default_explorer(),
            aicoder: default_aicoder(),
            open_file: default_open_file(),
            open_folder: default_open_folder(),
            new_file: default_new_file(),
            save_file: default_save_file(),
            rename: default_rename(),
            accessibility_help: default_accessibility_help(),
            toggle_accessibility: default_toggle_accessibility(),
            toggle_high_contrast: default_toggle_high_contrast(),
            toggle_screen_reader: default_toggle_screen_reader(),
            toggle_reduced_motion: default_toggle_reduced_motion(),
            skip_to_main: default_skip_to_main(),
            toggle_pane_expand: default_toggle_pane_expand(),
        }
    }
}

