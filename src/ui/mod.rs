pub mod contrast;
pub mod icons;
pub mod layout_helpers;
pub mod terminal;
pub mod text;
pub mod theme;

pub use contrast::{
    color_to_rgb, is_alert_message, relative_luminance, sanitize_osc_text,
    upgrade_fg_for_high_contrast, wcag_contrast_ratio,
};
pub use icons::resolve_plugin_icon;
pub use layout_helpers::{
    apply_scroll_delta, centered_rect, compute_scroll_window, contains_point, grid_to_lines,
    layout_toolbar_buttons, navigate_list_index, scroll_from_track_pos, stamp_grid, GridCell,
    ListNavMode,
};
pub use terminal::{
    cursor_position_in_area, render_screen_lines, vt100_cell_style, vt100_color_to_ratatui,
};
pub use text::{
    highlight_query_spans, lines_to_plain, push_wrapped_prompt_input_lines, wrap_prefixed_words,
    wrap_text_line,
};
pub use theme::UiTheme;
