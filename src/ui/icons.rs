//! Unified monochrome icon constants, badge labels, and separator glyphs.

pub const ICON_EXPLORER: &str = "▣";
pub const ICON_SEARCH: &str = "⌕";
pub const ICON_FILE_SEARCH: &str = "▤";
pub const ICON_GIT: &str = "⎇";
pub const ICON_AICODER: &str = "✦";
pub const ICON_LAYOUT: &str = "◫";
pub const ICON_COMMAND_PALETTE: &str = "⌘";
pub const ICON_DEFAULT: &str = "◈";

pub const GLYPH_FOLDER: &str = "▣";
pub const GLYPH_FILE: &str = "▤";
pub const GLYPH_CHEVRON_OPEN: &str = "▾";
pub const GLYPH_CHEVRON_CLOSED: &str = "▸";
pub const GLYPH_CHECK: &str = "✓";
pub const GLYPH_CROSS: &str = "✕";
pub const GLYPH_BULLET_ACTIVE: &str = "●";
pub const GLYPH_BULLET_INACTIVE: &str = "○";
pub const GLYPH_TIMER: &str = "◷";
pub const GLYPH_TASK: &str = "◈";
pub const GLYPH_CONDITION: &str = "⇄";
pub const GLYPH_LOOP: &str = "↻";
pub const GLYPH_LINKED: &str = "⊕";
pub const GLYPH_GEAR: &str = "⚙";
pub const GLYPH_PARALLEL: &str = "✶";
pub const GLYPH_RUNNING: &str = "◉";
pub const GLYPH_DISABLED: &str = "⊘";

pub const MARKER_SELECTED: &str = "> ";
pub const MARKER_UNSELECTED: &str = "  ";
pub const DEFAULT_SEPARATOR: &str = "────────────────────────────────────────";

pub const BADGE_FINALIZING: &str = "[◉ FINALIZING]";
pub const BADGE_RUNNING: &str = "[◉ RUNNING]";
pub const BADGE_COMPLETE: &str = "[✓ COMPLETE]";
pub const BADGE_FAILED: &str = "[✕ FAILED]";
pub const BADGE_DISABLED: &str = "[⊘ DISABLED]";
pub const BADGE_PENDING: &str = "[◷ PENDING]";

/// Returns the single-cell monochrome glyph associated with a built-in sidebar view ID.
pub fn resolve_plugin_icon(id: &str) -> &'static str {
    match id {
        "explorer" => ICON_EXPLORER,
        "search" => ICON_SEARCH,
        "file_search" => ICON_FILE_SEARCH,
        "git" => ICON_GIT,
        "aicoder" => ICON_AICODER,
        "layout" => ICON_LAYOUT,
        "command_palette" => ICON_COMMAND_PALETTE,
        _ => ICON_DEFAULT,
    }
}
