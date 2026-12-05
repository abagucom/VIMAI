use std::collections::HashMap;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::config::Config;
use super::types::{ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub fn builtin_plugin_ids() -> Vec<&'static str> {
        vec![
            "explorer",
            "search",
            "file_search",
            "git",
            "aicoder",
            "layout",
            "command_palette",
        ]
    }

    pub fn resolve_startup_commands(
        pane2_right_top: &str,
        pane3_right_bottom: &str,
        persisted_panes: &HashMap<u32, String>,
    ) -> (String, String) {
        let primary = persisted_panes
            .get(&PRIMARY_PANE_ID)
            .or_else(|| persisted_panes.get(&2))
            .or_else(|| persisted_panes.get(&3))
            .cloned()
            .unwrap_or_else(|| {
                if !pane2_right_top.is_empty() {
                    pane2_right_top.to_string()
                } else {
                    "vim".to_string()
                }
            });

        let secondary = persisted_panes
            .get(&SECONDARY_PANE_ID)
            .or_else(|| persisted_panes.get(&3))
            .or_else(|| persisted_panes.get(&4))
            .cloned()
            .unwrap_or_else(|| pane3_right_bottom.to_string());

        (primary, secondary)
    }

    pub fn resolve_initial_sidebar_view(
        pane1_left: &str,
        sidebar_default: &str,
        persisted_view: Option<&str>,
    ) -> String {
        if let Some(view) = persisted_view {
            if !view.is_empty() {
                return view.to_string();
            }
        }
        if !pane1_left.is_empty() && Self::builtin_plugin_ids().contains(&pane1_left) {
            pane1_left.to_string()
        } else if !sidebar_default.is_empty() {
            sidebar_default.to_string()
        } else {
            "aicoder".to_string()
        }
    }

    pub fn resolve_open_target_pane_id(open_panes: &[u32], active_pane_id: u32) -> u32 {
        if open_panes.contains(&PRIMARY_PANE_ID) {
            PRIMARY_PANE_ID
        } else {
            active_pane_id
        }
    }

    pub fn build_focus_targets(open_panes: &[u32]) -> Vec<String> {
        let mut targets = vec!["sidebarNav".to_string(), "sidebar".to_string()];
        for pane_id in open_panes {
            targets.push(pane_id.to_string());
        }
        targets
    }

    pub fn resolve_relative_focus_target(
        targets: &[String],
        current: &str,
        delta: isize,
    ) -> String {
        if targets.is_empty() {
            return current.to_string();
        }
        let normalized = match current {
            "0" => "sidebarNav",
            "1" => "sidebar",
            other => other,
        };
        let current_idx = targets
            .iter()
            .position(|t| t == current || t == normalized)
            .unwrap_or(0);
        let len = targets.len() as isize;
        let next_idx = (((current_idx as isize + delta) % len) + len) % len;
        targets[next_idx as usize].clone()
    }

    pub fn pane_id_by_name(name: &str) -> Option<u32> {
        match name.to_lowercase().as_str() {
            "navigation" | "icons" | "sidebarnav" => Some(ICONS_PANE_ID),
            "nav" | "nav-explorer" | "nav-aicoder" | "aicoder" | "explorer" | "sidebar" => Some(NAV_PANE_ID),
            "editor" => Some(PRIMARY_PANE_ID),
            "terminal" => Some(SECONDARY_PANE_ID),
            other => {
                if let Some(stripped) = other.strip_prefix("pane") {
                    stripped.trim().parse::<u32>().ok()
                } else {
                    other.parse::<u32>().ok()
                }
            }
        }
    }

    pub fn pane_name_by_id(pane_id: u32) -> &'static str {
        match pane_id {
            ICONS_PANE_ID => "icons",
            NAV_PANE_ID => "nav-explorer",
            PRIMARY_PANE_ID => "editor",
            SECONDARY_PANE_ID => "terminal",
            _ => "pane",
        }
    }

    pub fn build_sidebar_panel_label(name: &str, is_active: bool) -> String {
        let display_name = if name == "NAV-AICoder:" || name.eq_ignore_ascii_case("aicoder") || name.eq_ignore_ascii_case("nav-aicoder") {
            "NAV-AICoder:".to_string()
        } else {
            name.to_uppercase()
        };
        if is_active {
            format!(" * {} ", display_name)
        } else {
            format!("   {} ", display_name)
        }
    }

    pub fn build_nav_sidebar_label(active_view: &str, is_focused: bool) -> String {
        let name = if active_view == "aicoder" || active_view.eq_ignore_ascii_case("nav-aicoder") {
            "NAV-AICoder:".to_string()
        } else if active_view.is_empty() {
            "nav".to_string()
        } else if active_view.to_lowercase().starts_with("nav-") {
            active_view.to_string()
        } else {
            format!("nav-{}", active_view.replace('_', "-"))
        };
        Self::build_sidebar_panel_label(&name, is_focused)
    }

    pub fn build_pane_label(pane_id: u32, is_focused: bool) -> String {
        let title = match pane_id {
            PRIMARY_PANE_ID => "EDITOR",
            SECONDARY_PANE_ID => "TERMINAL",
            _ => "PANE",
        };
        let prefix = if is_focused { " *" } else { "  " };
        if pane_id == PRIMARY_PANE_ID || pane_id == SECONDARY_PANE_ID {
            format!("{} {} ", prefix, title)
        } else {
            format!("{} {} {} ", prefix, title, pane_id)
        }
    }

    pub fn pane_tab_name(&self, pane_id: u32) -> String {
        match pane_id {
            PRIMARY_PANE_ID => {
                if self.comparing_files.len() >= 2 {
                    if self.comparing_files.len() == 2 {
                        let n1 = self.comparing_files[0]
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "file1".to_string());
                        let n2 = self.comparing_files[1]
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "file2".to_string());
                        format!("{} <-> {} [DIFF]", n1, n2)
                    } else {
                        format!("COMPARE ({} files) [DIFF]", self.comparing_files.len())
                    }
                } else if let Some(ref path) = self.active_file {
                    let base_name = path.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "EDITOR".to_string());
                    if self.is_file_changed(path) {
                        format!("{} [DIFF]", base_name)
                    } else {
                        base_name
                    }
                } else {
                    "EDITOR".to_string()
                }
            }
            SECONDARY_PANE_ID => "TERMINAL".to_string(),
            _ => format!("PANE {}", pane_id),
        }
    }

    pub fn is_explorer_toolbar_visible(&self) -> bool {
        !self.flow_canvas_active
            && self.sidebar_host.get_active_view_id() == "explorer"
            && (self.focused == "sidebar" || self.focused == "1")
    }

    pub fn explorer_selected_files_count(&self) -> usize {
        self.sidebar_host
            .get_plugin("explorer")
            .map(|p| p.selected_files().len())
            .unwrap_or(0)
    }

    /// Computes word-wrapped Explorer Bar items `(x, y, label, item_idx)` and separator row.
    pub fn explorer_toolbar_button_layout(
        &self,
        max_w: u16,
        max_h: u16,
    ) -> (Vec<(u16, u16, String, usize)>, u16) {
        let max_toolbar_rows = (max_h as usize).saturating_sub(2).max(1);
        let selected_count = self.explorer_selected_files_count();
        let items = [
            "[Select (Space)]".to_string(),
            "[Compare Diff (c)]".to_string(),
            "[Clear (Esc)]".to_string(),
            format!("({} selected)", selected_count),
        ];

        let prefix_w = unicode_width::UnicodeWidthStr::width("Explorer Bar: ") as u16;
        let mut cur_y = 0u16;
        let mut cur_x = 2u16 + prefix_w;
        let mut out = Vec::with_capacity(items.len());

        for (idx, text) in items.into_iter().enumerate() {
            let item_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
            if (cur_x as usize) + (item_w as usize) + 1 >= (max_w as usize) && cur_x > 2 {
                if (cur_y as usize) + 1 < max_toolbar_rows {
                    cur_y += 1;
                    cur_x = 2;
                } else {
                    break;
                }
            }
            out.push((cur_x, cur_y, text, idx));
            cur_x += item_w + 2;
        }

        (out, cur_y + 1)
    }

    /// Renders the top Explorer shortcut bar above the editor pane (matching Flow Bar style).
    pub fn build_explorer_toolbar_lines(
        &self,
        width: u16,
        height: u16,
    ) -> (Vec<Line<'static>>, u16) {
        let (buttons, sep_y) = self.explorer_toolbar_button_layout(width, height);
        let bar_height = (sep_y + 1).min(height.saturating_sub(1)).max(1);
        let w = width as usize;
        let h = bar_height as usize;

        let theme = crate::ui::UiTheme::from_config(&self.config.accessibility);
        let selected_count = self.explorer_selected_files_count();

        let mut row_cells: Vec<Vec<(char, Style)>> = vec![vec![(' ', Style::default()); w]; h];
        let stamp = |rows: &mut [Vec<(char, Style)>], x: usize, y: usize, text: &str, style: Style| {
            if y >= rows.len() {
                return;
            }
            let mut cx = x;
            for ch in text.chars() {
                let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1);
                if cx + cw > w || cx >= rows[y].len() {
                    break;
                }
                rows[y][cx] = (ch, style);
                for off in 1..cw {
                    if cx + off < rows[y].len() {
                        rows[y][cx + off] = (' ', style);
                    }
                }
                cx += cw;
            }
        };

        stamp(
            &mut row_cells,
            2,
            0,
            "Explorer Bar: ",
            Style::default()
                .fg(if theme.high_contrast { theme.fg_focus } else { theme.fg_accent })
                .add_modifier(Modifier::BOLD),
        );

        for (bx, by, text, idx) in buttons {
            let style = match idx {
                0 => Style::default()
                    .fg(if theme.high_contrast { theme.fg_primary } else { theme.fg_accent })
                    .add_modifier(Modifier::BOLD),
                1 => Style::default()
                    .fg(if selected_count >= 2 {
                        if theme.high_contrast { theme.fg_focus } else { theme.fg_success }
                    } else {
                        theme.fg_muted
                    })
                    .add_modifier(Modifier::BOLD),
                2 => Style::default()
                    .fg(if selected_count > 0 {
                        theme.fg_danger
                    } else {
                        theme.fg_muted
                    })
                    .add_modifier(Modifier::BOLD),
                _ => Style::default()
                    .fg(if selected_count >= 2 {
                        if theme.high_contrast { theme.fg_focus } else { theme.fg_success }
                    } else if selected_count == 1 {
                        theme.fg_warning
                    } else {
                        theme.fg_muted
                    })
                    .add_modifier(Modifier::BOLD),
            };
            stamp(&mut row_cells, bx as usize, by as usize, &text, style);
        }

        if (sep_y as usize) < h {
            let sep_style = Style::default().fg(theme.fg_border);
            let sep_ch = theme.separator_char();
            for cell in &mut row_cells[sep_y as usize] {
                *cell = (sep_ch, sep_style);
            }
        }

        let lines = row_cells
            .into_iter()
            .map(|row| {
                let mut spans = Vec::new();
                let mut cur_text = String::new();
                let mut cur_style = Style::default();
                for (ch, style) in row {
                    if style == cur_style {
                        cur_text.push(ch);
                    } else {
                        if !cur_text.is_empty() {
                            spans.push(Span::styled(cur_text, cur_style));
                            cur_text = String::new();
                        }
                        cur_style = style;
                        cur_text.push(ch);
                    }
                }
                if !cur_text.is_empty() {
                    spans.push(Span::styled(cur_text, cur_style));
                }
                Line::from(spans)
            })
            .collect();

        (lines, bar_height)
    }

    pub fn build_tab_bar_line<'a>(&self, pane_id: u32, is_focused: bool) -> Line<'a> {
        let (_active_idx, panes) = crate::layout::find_tab_group(&self.layout, pane_id)
            .unwrap_or((0, vec![pane_id]));
        let theme = crate::ui::UiTheme::from_config(&self.config.accessibility);

        let mut spans = Vec::new();
        spans.push(Span::raw(" "));

        let active_bracket_style = if is_focused {
            Style::default().fg(theme.fg_focus_pane).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_border)
        };
        let active_text_style = if is_focused {
            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD)
        };
        let inactive_style = Style::default().fg(theme.fg_muted);

        if pane_id == PRIMARY_PANE_ID {
            // Show only FLOW tab in flow mode; show both EDITOR and FLOW tabs otherwise
            let active_title = if self.flow_canvas_active {
                "1: FLOW".to_string()
            } else {
                format!("1: {}", self.pane_tab_name(PRIMARY_PANE_ID))
            };
            let prefix = if is_focused { "* " } else { "" };
            spans.push(Span::styled("[", active_bracket_style));
            spans.push(Span::styled(format!("{}{}", prefix, active_title), active_text_style));
            if self.maximized_pane == Some(pane_id) {
                spans.push(Span::styled(" [EXPANDED]", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)));
            }
            if is_focused && self.config.accessibility.screen_reader_mode {
                spans.push(Span::styled(" [FOCUSED]", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)));
            }
            spans.push(Span::styled("] ", active_bracket_style));

            if !self.flow_canvas_active {
                spans.push(Span::styled("[2: FLOW] ", inactive_style));
            }

            spans.push(Span::styled("[+]", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)));
            spans.push(Span::raw(" "));

            return Line::from(spans);
        }

        for (i, &p_id) in panes.iter().enumerate() {
            let name = self.pane_tab_name(p_id);
            let is_active_tab = p_id == pane_id;

            if is_active_tab {
                let prefix = if is_focused { "* " } else { "" };

                spans.push(Span::styled("[", active_bracket_style));
                spans.push(Span::styled(format!("{}{}: {}", prefix, i + 1, name), active_text_style));
                if self.maximized_pane == Some(pane_id) {
                    spans.push(Span::styled(" [EXPANDED]", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)));
                }
                if is_focused && self.config.accessibility.screen_reader_mode {
                    spans.push(Span::styled(" [FOCUSED]", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)));
                }
                spans.push(Span::styled("] ", active_bracket_style));
            } else {
                spans.push(Span::styled(format!("[{}: {}] ", i + 1, name), inactive_style));
            }
        }

        spans.push(Span::styled("[+]", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)));
        spans.push(Span::raw(" "));

        Line::from(spans)
    }

    pub fn resolve_sidebar_nav_icon(id: &str) -> &'static str {
        match id {
            "explorer" => "▣",
            "search" => "⌕",
            "file_search" => "▤",
            "git" => "⎇",
            "aicoder" => "✦",
            "layout" => "◫",
            "command_palette" => "⌘",
            _ => "◈",
        }
    }

    pub fn with_a11y_role(&self, role: &str, text: &str) -> String {
        let trimmed = text.trim();
        if self.config.accessibility.uses_roles() {
            format!(" [{}] {} ", role, trimmed)
        } else {
            format!(" {} ", trimmed)
        }
    }

    pub fn build_live_region_line<'a>(&self, message: &str) -> Line<'a> {
        let theme = crate::ui::UiTheme::from_config(&self.config.accessibility);
        let is_alert = crate::ui::is_alert_message(message);
        let tag = if is_alert {
            " [ALERT] "
        } else if theme.a11y_active || theme.screen_reader {
            " [STATUS] "
        } else {
            " [INFO] "
        };
        let (tag_style, msg_style) = if theme.high_contrast {
            (
                Style::default()
                    .bg(Color::Yellow)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .bg(Color::Black)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
        } else if is_alert {
            (
                Style::default()
                    .bg(Color::Rgb(190, 55, 78))
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .bg(theme.bg_live_alert)
                    .fg(theme.fg_warning)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            (
                Style::default()
                    .bg(theme.fg_accent)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
                Style::default()
                    .bg(theme.bg_live_info)
                    .fg(theme.fg_primary),
            )
        };
        Line::from(vec![
            Span::styled(tag, tag_style),
            Span::raw(" "),
            Span::styled(message.to_string(), msg_style),
        ])
    }

    /// Builds navigation bar spans and per-plugin `(start_col, end_col)` hit ranges inside `inner_width`.
    fn build_sidebar_nav_layout(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &crate::config::AccessibilityConfig,
    ) -> (Line<'static>, Vec<(usize, usize)>) {
        let theme = crate::ui::UiTheme::from_config(a11y);
        let inner_width = width.saturating_sub(2) as usize;
        let num = plugins.len().max(1);
        let non_color_focus = is_focused && (a11y.enabled || theme.high_contrast || a11y.screen_reader_mode);
        let compact = inner_width < num * 4;

        let mut spans = Vec::new();
        let mut bounds = Vec::with_capacity(plugins.len());
        let mut col = 0usize;

        if compact {
            let active_overhead = if non_color_focus { 3 } else { 2 };
            let icons_width: usize = plugins
                .iter()
                .map(|p| unicode_width::UnicodeWidthStr::width(Self::resolve_sidebar_nav_icon(p)).max(1))
                .sum();
            let can_pad = inner_width >= icons_width + active_overhead + num.saturating_sub(1);

            for (idx, plugin) in plugins.iter().enumerate() {
                let icon = Self::resolve_sidebar_nav_icon(plugin);
                let icon_w = unicode_width::UnicodeWidthStr::width(icon).max(1);
                let is_active = plugin == active;
                let start = col;
                if is_active {
                    let bracket_style = Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD);
                    let icon_style = if theme.high_contrast {
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme.fg_focus).bg(theme.bg_selection).add_modifier(Modifier::BOLD)
                    };
                    let left = if non_color_focus { "[*" } else { "[" };
                    spans.push(Span::styled(left, bracket_style));
                    spans.push(Span::styled(icon.to_string(), icon_style));
                    spans.push(Span::styled("]", bracket_style));
                    col += left.len() + icon_w + 1;
                } else {
                    let icon_style = Style::default().fg(theme.fg_muted);
                    spans.push(Span::styled(icon.to_string(), icon_style));
                    col += icon_w;
                }
                if can_pad && idx + 1 < plugins.len() {
                    spans.push(Span::raw(" "));
                    col += 1;
                }
                bounds.push((start, col.max(start + 1)));
            }
            return (Line::from(spans), bounds);
        }

        let slot_width = (inner_width / num).max(4);
        for plugin in plugins {
            let icon = Self::resolve_sidebar_nav_icon(plugin);
            let icon_w = unicode_width::UnicodeWidthStr::width(icon).max(1);
            let is_active = plugin == active;
            let start = col;
            let used = if is_active {
                let bracket_style = Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD);
                let icon_style = if theme.high_contrast {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_focus).bg(theme.bg_selection).add_modifier(Modifier::BOLD)
                };
                let left = if non_color_focus && slot_width >= icon_w + 3 { "[*" } else { "[" };
                spans.push(Span::styled(left, bracket_style));
                spans.push(Span::styled(icon.to_string(), icon_style));
                spans.push(Span::styled("]", bracket_style));
                left.len() + icon_w + 1
            } else {
                let icon_style = Style::default().fg(theme.fg_muted);
                spans.push(Span::raw(" "));
                spans.push(Span::styled(icon.to_string(), icon_style));
                spans.push(Span::raw(" "));
                icon_w + 2
            };
            let pad = slot_width.saturating_sub(used);
            if pad > 0 {
                spans.push(Span::raw(" ".repeat(pad)));
            }
            col += used + pad;
            bounds.push((start, col.max(start + 1)));
        }

        (Line::from(spans), bounds)
    }

    pub fn build_sidebar_navigation_spans_with_a11y(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &crate::config::AccessibilityConfig,
    ) -> Line<'static> {
        Self::build_sidebar_nav_layout(plugins, active, width, is_focused, a11y).0
    }

    /// Maps an `icons_area`-relative column offset to the clicked plugin index.
    pub fn sidebar_nav_hit_index(
        plugins: &[String],
        active: &str,
        width: u16,
        is_focused: bool,
        a11y: &crate::config::AccessibilityConfig,
        col_offset: usize,
    ) -> Option<usize> {
        if plugins.is_empty() {
            return None;
        }
        let (_, bounds) = Self::build_sidebar_nav_layout(plugins, active, width, is_focused, a11y);
        bounds
            .iter()
            .position(|&(start, end)| col_offset >= start && col_offset < end)
            .or_else(|| Some(plugins.len() - 1))
    }

    pub fn build_sidebar_navigation_spans(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Line<'static> {
        Self::build_sidebar_navigation_spans_with_a11y(
            plugins,
            active,
            width,
            false,
            &crate::config::AccessibilityConfig::default(),
        )
    }

    pub fn build_sidebar_navigation_lines(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Vec<String> {
        let line = Self::build_sidebar_navigation_spans(plugins, active, width);
        let s: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        vec![s]
    }

    pub fn build_shortcut_help_lines(config: &Config) -> Vec<String> {
        let base = &config.shortcuts.base_shortcut;
        vec![
            format!("Shortcuts Reference (Base: {})", base),
            "────────────────────────────────────────".to_string(),
            format!("  {}+v            : split vertically", base),
            format!("  {}+h            : split horizontally", base),
            format!("  {}+z            : toggle expand/collapse pane", base),
            format!("  {}+t            : new tab", base),
            format!("  {}+]            : next tab", base),
            format!("  {}+[            : previous tab", base),
            format!("  ctrl+w / {}+w   : close pane", base),
            format!("  {}+r            : reset layout", base),
            format!("  {}+Left/Right   : resize width dec/inc", base),
            format!("  {}+Down/Up      : resize height dec/inc", base),
            "  Tab             : focus next panel".to_string(),
            "  Shift+Tab       : focus previous panel".to_string(),
            format!("  {}+m            : toggle shortcuts help", base),
            format!("  {}+s            : save workspace state", base),
            format!("  {}+q            : quit", base),
            format!("  ctrl+e / {}+e   : open file search", base),
            format!("  ctrl+shift+f / {}+f: open search", base),
            format!("  ctrl+shift+e / {}+shift+e: open explorer", base),
            format!("  ctrl+shift+p / {}+p: open command palette", base),
            format!("  ctrl+shift+a / {}+a: open aicoder", base),
            "  ctrl+o          : open file in editor".to_string(),
            "  ctrl+k ctrl+o   : open folder in new window".to_string(),
            "  ctrl+n          : new tab in editor".to_string(),
            "  ctrl+s          : save file in editor".to_string(),
            "".to_string(),
            "Accessibility (WCAG 2.1/2.2):".to_string(),
            format!("  F1 / {}+?        : accessibility & WCAG help guide", base),
            format!("  {}+f1 / {}+f2    : toggle a11y / high contrast", base, base),
            format!("  {}+f3 / {}+f4    : toggle screen reader / reduced motion", base, base),
            "  F6              : skip to main content / cycle landmarks".to_string(),
            "".to_string(),
            "Explorer only:".to_string(),
            "  Space / Shift+Up/Down : select/deselect multiple files".to_string(),
            "  c               : compare selected files (vimdiff)".to_string(),
            "  Esc             : clear multi-file selection".to_string(),
            "  browse and open external file from explorer".to_string(),
            "  browse and add external dir from explorer".to_string(),
            "  open workspace picker from explorer".to_string(),
            "  create file from explorer".to_string(),
            "  create dir from explorer".to_string(),
            "  remove selected external file or dir".to_string(),
            "docs/neovim-shortcuts-reference.md".to_string(),
        ]
    }

    fn status_bar_items(config: &Config) -> Vec<(&'static str, String)> {
        let base = if config.shortcuts.base_shortcut.is_empty() || config.shortcuts.base_shortcut == "ctrl" {
            "alt"
        } else {
            &config.shortcuts.base_shortcut
        };

        let clean_bind = |raw: Option<&String>, fallback: &str| -> String {
            if let Some(s) = raw {
                let cleaned = s
                    .replace("${base_shortcut}+", "")
                    .replace(&format!("{}+", base), "")
                    .replace("alt+", "")
                    .replace("ctrl+", "");
                if cleaned.is_empty() {
                    fallback.to_string()
                } else {
                    cleaned
                }
            } else {
                fallback.to_string()
            }
        };

        let v_bind = clean_bind(config.shortcuts.split_vertical.first(), "v");
        let h_bind = clean_bind(config.shortcuts.split_horizontal.first(), "h");
        let expand_bind = clean_bind(config.shortcuts.toggle_pane_expand.first(), "z");
        let tab_bind = clean_bind(config.shortcuts.new_tab.first(), "t");
        let reset_bind = clean_bind(config.shortcuts.reset_layout.first(), "r");
        let close_bind = clean_bind(
            config
                .shortcuts
                .close_pane
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "w",
        );

        vec![
            ("File Search ", "alt+e".to_string()),
            ("Search ", "alt+f".to_string()),
            ("Split ", format!("alt+{},{}", v_bind, h_bind)),
            ("Expand/Collapse ", format!("alt+{}", expand_bind)),
            ("New Tab ", format!("alt+{}", tab_bind)),
            ("Reset Layout ", format!("alt+{}", reset_bind)),
            ("Close ", format!("alt+{}", close_bind)),
            ("Resize ", "alt+arrows".to_string()),
            ("Focus ", "Tab/Shift+Tab".to_string()),
            ("Help ", "alt+m".to_string()),
            ("Quit ", "alt+q".to_string()),
        ]
    }

    pub fn build_status_bar_content(config: &Config) -> String {
        let items: Vec<String> = Self::status_bar_items(config)
            .into_iter()
            .map(|(label, key)| format!("{}{}", label, key))
            .collect();
        let mut content = format!(" {}", items.join(" | "));
        if config.accessibility.high_contrast {
            content.push_str(" | [WCAG AAA]");
        } else if config.accessibility.enabled {
            content.push_str(" | [A11y: ON]");
        }
        if config.accessibility.screen_reader_mode {
            content.push_str(" | [ScreenReader]");
        }
        if config.accessibility.reduced_motion {
            content.push_str(" | [ReducedMotion]");
        }
        content
    }

    pub fn build_status_bar_line<'a>(config: &Config) -> Line<'a> {
        let theme = crate::ui::UiTheme::from_config(&config.accessibility);
        let (badge_style, label_style, key_style, sep_style) = if theme.high_contrast {
            (
                Style::default().bg(Color::Black).fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White),
            )
        } else {
            (
                Style::default().bg(theme.bg_status_badge).fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_sep),
            )
        };

        let mut spans = vec![
            Span::styled(" VIMAI ", badge_style),
        ];

        if config.accessibility.high_contrast {
            spans.push(Span::styled(
                " [WCAG AAA] ",
                Style::default().bg(Color::Yellow).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
        } else if config.accessibility.enabled {
            spans.push(Span::styled(
                " [A11y: ON] ",
                Style::default().bg(Color::Yellow).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
        }

        if config.accessibility.screen_reader_mode {
            spans.push(Span::styled(
                " [ScreenReader] ",
                Style::default().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
        }

        if config.accessibility.reduced_motion {
            spans.push(Span::styled(
                " [ReducedMotion] ",
                Style::default().bg(Color::White).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
        }

        for (idx, (label, key)) in Self::status_bar_items(config).into_iter().enumerate() {
            spans.push(if idx == 0 {
                Span::raw(" ")
            } else {
                Span::styled(" | ", sep_style)
            });
            spans.push(Span::styled(label, label_style));
            spans.push(Span::styled(key, key_style));
        }

        Line::from(spans)
    }

    pub fn layout_height(height: u16) -> u16 {
        height.saturating_sub(1)
    }

    pub fn compute_body_layout(body_area: Rect) -> (Rect, Rect, Rect) {
        Self::compute_body_layout_with_width(body_area, 20)
    }

    pub fn compute_body_layout_with_width(body_area: Rect, sidebar_width_percent: u16) -> (Rect, Rect, Rect) {
        let sidebar_pct = sidebar_width_percent.clamp(10, 50);
        let panes_pct = 100u16.saturating_sub(sidebar_pct);
        let horizontal_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(sidebar_pct),
                Constraint::Percentage(panes_pct),
            ])
            .split(body_area);

        let sidebar_area = horizontal_chunks[0];
        let panes_area = horizontal_chunks[1];

        let icons_height = 3.min(sidebar_area.height);
        let sidebar_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(icons_height),
                Constraint::Min(0),
            ])
            .split(sidebar_area);

        let icons_area = sidebar_chunks[0];
        let nav_area = sidebar_chunks[1];

        (icons_area, nav_area, panes_area)
    }
}

#[cfg(test)]
mod icon_tests {
    use super::VimaiApp;
    use std::collections::HashSet;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn sidebar_nav_icons_are_modern_monochrome_single_cell_and_distinct() {
        let ids = VimaiApp::builtin_plugin_ids();
        let mut seen = HashSet::new();
        for id in ids {
            let icon = VimaiApp::resolve_sidebar_nav_icon(id);
            assert!(!icon.is_empty(), "icon for {id} must be non-empty");
            assert!(
                !icon.contains('\u{fe0f}'),
                "icon for {id} must not use variation selector"
            );
            assert_eq!(
                icon.width(),
                1,
                "icon '{icon}' for {id} must have monospace cell width 1"
            );
            assert!(seen.insert(icon), "duplicate icon '{icon}' for {id}");
        }
    }
}

