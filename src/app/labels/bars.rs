use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{is_alert_message, UiTheme};

use super::super::types::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

impl VimaiApp {
    pub fn build_sidebar_panel_label(name: &str, is_active: bool) -> String {
        let display_name = if name == "NAV-AICoder:"
            || name.eq_ignore_ascii_case("aicoder")
            || name.eq_ignore_ascii_case("nav-aicoder")
        {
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
                        let name_of = |p: &std::path::Path, fallback: &str| {
                            p.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| fallback.to_string())
                        };
                        format!(
                            "{} <-> {} [DIFF]",
                            name_of(&self.comparing_files[0], "file1"),
                            name_of(&self.comparing_files[1], "file2")
                        )
                    } else {
                        format!("COMPARE ({} files) [DIFF]", self.comparing_files.len())
                    }
                } else if let Some(ref path) = self.active_file {
                    let base_name = path
                        .file_name()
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
        let (_active_idx, panes) =
            crate::layout::find_tab_group(&self.layout, pane_id).unwrap_or((0, vec![pane_id]));
        let theme = UiTheme::from_config(&self.config.accessibility);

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

        let mut spans = vec![Span::raw(" ")];
        let push_active_tab = |spans: &mut Vec<Span<'a>>, title: String| {
            let prefix = if is_focused { "* " } else { "" };
            spans.push(Span::styled("[", active_bracket_style));
            spans.push(Span::styled(format!("{}{}", prefix, title), active_text_style));
            if self.maximized_pane == Some(pane_id) {
                spans.push(Span::styled(
                    " [EXPANDED]",
                    Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                ));
            }
            if is_focused && self.config.accessibility.screen_reader_mode {
                spans.push(Span::styled(
                    " [FOCUSED]",
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                ));
            }
            spans.push(Span::styled("] ", active_bracket_style));
        };

        if pane_id == PRIMARY_PANE_ID {
            let active_title = if self.flow_canvas_active {
                "1: FLOW".to_string()
            } else {
                format!("1: {}", self.pane_tab_name(PRIMARY_PANE_ID))
            };
            push_active_tab(&mut spans, active_title);
            if !self.flow_canvas_active {
                spans.push(Span::styled("[2: FLOW] ", inactive_style));
            }
            spans.push(Span::styled(
                "[+]",
                Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(" "));
            return Line::from(spans);
        }

        for (i, &p_id) in panes.iter().enumerate() {
            let name = self.pane_tab_name(p_id);
            if p_id == pane_id {
                push_active_tab(&mut spans, format!("{}: {}", i + 1, name));
            } else {
                spans.push(Span::styled(format!("[{}: {}] ", i + 1, name), inactive_style));
            }
        }

        spans.push(Span::styled(
            "[+]",
            Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw(" "));
        Line::from(spans)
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
        let theme = UiTheme::from_config(&self.config.accessibility);
        let is_alert = is_alert_message(message);
        let tag = if is_alert {
            " [ALERT] "
        } else if theme.a11y_active || theme.screen_reader {
            " [STATUS] "
        } else {
            " [INFO] "
        };
        let (tag_style, msg_style) = if theme.high_contrast {
            (
                Style::default().bg(Color::Yellow).fg(Color::Black).add_modifier(Modifier::BOLD),
                Style::default().bg(Color::Black).fg(Color::White).add_modifier(Modifier::BOLD),
            )
        } else if is_alert {
            (
                Style::default().bg(Color::Rgb(190, 55, 78)).fg(Color::White).add_modifier(Modifier::BOLD),
                Style::default().bg(theme.bg_live_alert).fg(theme.fg_warning).add_modifier(Modifier::BOLD),
            )
        } else {
            (
                Style::default().bg(theme.fg_accent).fg(Color::Black).add_modifier(Modifier::BOLD),
                Style::default().bg(theme.bg_live_info).fg(theme.fg_primary),
            )
        };
        Line::from(vec![
            Span::styled(tag, tag_style),
            Span::raw(" "),
            Span::styled(message.to_string(), msg_style),
        ])
    }
}
