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
                if let Some(ref path) = self.active_file {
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

    pub fn build_tab_bar_line<'a>(&self, pane_id: u32, is_focused: bool) -> Line<'a> {
        let (_active_idx, panes) = crate::layout::find_tab_group(&self.layout, pane_id)
            .unwrap_or((0, vec![pane_id]));

        let mut spans = Vec::new();
        spans.push(Span::raw(" "));

        if pane_id == PRIMARY_PANE_ID {
            let active_bracket_style = if is_focused {
                if self.config.accessibility.high_contrast {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Green)
                }
            } else {
                if self.config.accessibility.high_contrast {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::DarkGray)
                }
            };
            let active_text_style = if is_focused {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
            };
            let inactive_style = if self.config.accessibility.high_contrast {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            let name = self.pane_tab_name(PRIMARY_PANE_ID);

            // Tab 1: EDITOR
            if !self.flow_canvas_active {
                let prefix = if is_focused { "* " } else { "" };
                spans.push(Span::styled("[", active_bracket_style));
                spans.push(Span::styled(format!("{}1: {}", prefix, name), active_text_style));
                if self.maximized_pane == Some(pane_id) {
                    spans.push(Span::styled(" [EXPANDED]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)));
                }
                if is_focused && self.config.accessibility.screen_reader_mode {
                    spans.push(Span::styled(" [FOCUSED]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
                }
                spans.push(Span::styled("] ", active_bracket_style));
            } else {
                spans.push(Span::styled(format!("[1: {}] ", name), inactive_style));
            }

            // Tab 2: FLOW
            if self.flow_canvas_active {
                let prefix = if is_focused { "* " } else { "" };
                spans.push(Span::styled("[", active_bracket_style));
                spans.push(Span::styled(format!("{}2: FLOW", prefix), active_text_style));
                if self.maximized_pane == Some(pane_id) {
                    spans.push(Span::styled(" [EXPANDED]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)));
                }
                if is_focused && self.config.accessibility.screen_reader_mode {
                    spans.push(Span::styled(" [FOCUSED]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
                }
                spans.push(Span::styled("] ", active_bracket_style));
            } else {
                spans.push(Span::styled("[2: FLOW] ", inactive_style));
            }

            spans.push(Span::styled("[+]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)));
            spans.push(Span::raw(" "));

            return Line::from(spans);
        }

        for (i, &p_id) in panes.iter().enumerate() {
            let name = self.pane_tab_name(p_id);
            let is_active_tab = p_id == pane_id;

            if is_active_tab {
                let bracket_style = if is_focused {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Green)
                    }
                } else {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    }
                };
                let text_style = if is_focused {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
                };
                let prefix = if is_focused { "* " } else { "" };

                spans.push(Span::styled("[", bracket_style));
                spans.push(Span::styled(format!("{}{}: {}", prefix, i + 1, name), text_style));
                if self.maximized_pane == Some(pane_id) {
                    spans.push(Span::styled(" [EXPANDED]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)));
                }
                if is_focused && self.config.accessibility.screen_reader_mode {
                    spans.push(Span::styled(" [FOCUSED]", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
                }
                spans.push(Span::styled("] ", bracket_style));
            } else {
                let inactive_style = if self.config.accessibility.high_contrast {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                spans.push(Span::styled(format!("[{}: {}] ", i + 1, name), inactive_style));
            }
        }

        spans.push(Span::styled("[+]", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)));
        spans.push(Span::raw(" "));

        Line::from(spans)
    }

    pub fn resolve_sidebar_nav_icon(id: &str) -> &'static str {
        match id {
            "explorer" => "📁",
            "search" => "🔍",
            "file_search" => "📄",
            "git" => "🌿",
            "aicoder" => "🤖",
            "layout" => "🪟",
            "command_palette" => "⚙️",
            _ => "📌",
        }
    }

    pub fn build_sidebar_navigation_spans(
        plugins: &[String],
        active: &str,
        width: u16,
    ) -> Line<'static> {
        let inner_width = width.saturating_sub(2) as usize;
        let num = plugins.len().max(1);
        let slot_width = (inner_width / num).max(3);

        let mut spans = Vec::new();
        for plugin in plugins {
            let icon = Self::resolve_sidebar_nav_icon(plugin);
            let is_active = plugin == active;
            if is_active {
                let bracket_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
                let icon_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
                if slot_width >= 4 {
                    spans.push(Span::styled("[", bracket_style));
                    spans.push(Span::styled(icon.to_string(), icon_style));
                    spans.push(Span::styled("]", bracket_style));
                } else {
                    spans.push(Span::styled(">", bracket_style));
                    spans.push(Span::styled(icon.to_string(), icon_style));
                }
            } else {
                let icon_style = Style::default().fg(Color::DarkGray);
                if slot_width >= 4 {
                    spans.push(Span::raw(" "));
                    spans.push(Span::styled(icon.to_string(), icon_style));
                    spans.push(Span::raw(" "));
                } else {
                    spans.push(Span::raw(" "));
                    spans.push(Span::styled(icon.to_string(), icon_style));
                }
            }
            if slot_width > 4 {
                spans.push(Span::raw(" ".repeat(slot_width - 4)));
            }
        }

        Line::from(spans)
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
            format!("  {}+n / Tab      : focus next panel", base),
            format!("  {}+b / Shift+Tab: focus previous panel", base),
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
            "Explorer only:".to_string(),
            "  browse and open external file from explorer".to_string(),
            "  browse and add external dir from explorer".to_string(),
            "  open workspace picker from explorer".to_string(),
            "  create file from explorer".to_string(),
            "  create dir from explorer".to_string(),
            "  remove selected external file or dir".to_string(),
            "docs/neovim-shortcuts-reference.md".to_string(),
        ]
    }

    pub fn build_status_bar_content(config: &Config) -> String {
        let base_str = if config.shortcuts.base_shortcut.is_empty() || config.shortcuts.base_shortcut == "ctrl" {
            "alt"
        } else {
            &config.shortcuts.base_shortcut
        };
        let base = base_str;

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
        let next_bind = clean_bind(
            config
                .shortcuts
                .focus_next
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "n",
        );
        let prev_bind = clean_bind(
            config
                .shortcuts
                .focus_previous
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "b",
        );

        let mut content = format!(
            " Base {} | File Search base+e | Search base+f | Split base+{},{} | Expand/Collapse base+{} | New Tab base+{} | Reset Layout base+{} | Close base+{} | Resize base+arrows | Focus base+{},{} | Help base+m | Quit base+q",
            base, v_bind, h_bind, expand_bind, tab_bind, reset_bind, close_bind, next_bind, prev_bind
        );
        if config.accessibility.high_contrast {
            content.push_str(" | [WCAG AAA]");
        } else if config.accessibility.enabled {
            content.push_str(" | [A11y: ON]");
        }
        if config.accessibility.screen_reader_mode {
            content.push_str(" | [ScreenReader]");
        }
        content
    }

    pub fn build_status_bar_line<'a>(config: &Config) -> Line<'a> {
        let base_str = if config.shortcuts.base_shortcut.is_empty() || config.shortcuts.base_shortcut == "ctrl" {
            "alt"
        } else {
            &config.shortcuts.base_shortcut
        };
        let base = base_str;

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
        let next_bind = clean_bind(
            config
                .shortcuts
                .focus_next
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "n",
        );
        let prev_bind = clean_bind(
            config
                .shortcuts
                .focus_previous
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "b",
        );

        let (badge_style, label_style, key_style, sep_style) = if config.accessibility.high_contrast {
            (
                Style::default().bg(Color::Black).fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White),
            )
        } else {
            (
                Style::default().bg(Color::Rgb(0, 61, 122)).fg(Color::Rgb(255, 255, 255)).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Rgb(255, 255, 255)).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Rgb(255, 235, 59)).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Rgb(140, 195, 255)),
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

        spans.extend(vec![
            Span::styled(" Base ", label_style),
            Span::styled(base.to_string(), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("File Search ", label_style),
            Span::styled("base+e", key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Search ", label_style),
            Span::styled("base+f", key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Split ", label_style),
            Span::styled(format!("base+{},{}", v_bind, h_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Expand/Collapse ", label_style),
            Span::styled(format!("base+{}", expand_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("New Tab ", label_style),
            Span::styled(format!("base+{}", tab_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Reset Layout ", label_style),
            Span::styled(format!("base+{}", reset_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Close ", label_style),
            Span::styled(format!("base+{}", close_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Resize ", label_style),
            Span::styled("base+arrows", key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Focus ", label_style),
            Span::styled(format!("base+{},{}", next_bind, prev_bind), key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Help ", label_style),
            Span::styled("base+m", key_style),
            Span::styled(" | ", sep_style),
            Span::styled("Quit ", label_style),
            Span::styled("base+q", key_style),
        ]);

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

