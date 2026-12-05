use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
    Frame,
};

use crate::layout::compute_layout_rects;
use crate::ui::{
    centered_rect, compute_scroll_window, cursor_position_in_area, render_screen_lines, UiTheme,
};
use super::types::VimaiApp;

impl VimaiApp {
    pub fn poll_sessions(&mut self) -> bool {
        let mut had_output = false;
        while let Ok(output) = self.session_manager.output_rx.try_recv() {
            if let Some(session) = self.panes.get_mut(&output.pane_id) {
                session.process_output(&output.bytes);
                had_output = true;
            }
        }
        if self.active_file.is_some() {
            if let Some(session) = self.panes.get_mut(&crate::app::PRIMARY_PANE_ID) {
                if !session.is_alive() {
                    self.active_file = None;
                    self.comparing_files.clear();
                    self.file_watcher.unwatch();
                    self.pending_editor_reload = false;
                    self.editing_file_override = Some(false);
                    had_output = true;
                }
            }
        }

        // Event-driven file change notification:
        if self.file_watcher.poll_file_changed() {
            if self.try_reload_active_file() {
                had_output = true;
            }
        } else if self.pending_editor_reload {
            if self.try_reload_active_file() {
                had_output = true;
            }
        }

        // Event-driven sidebar plugins notification (e.g. git status, explorer file changes)
        if self.sidebar_host.poll_events() {
            had_output = true;
        }

        had_output
    }

    fn build_modal_block(&self, title: String, border_fg: ratatui::style::Color, theme: &UiTheme) -> Block<'static> {
        Block::default()
            .borders(theme.borders())
            .border_type(theme.modal_border_type())
            .title(Line::from(Span::styled(
                title,
                Style::default().fg(border_fg).add_modifier(Modifier::BOLD),
            )))
            .border_style(Style::default().fg(border_fg).add_modifier(Modifier::BOLD))
            .style(theme.modal_surface_style())
    }

    fn popup_input_cursor_pos(popup_rect: Rect, row_offset: u16, input: &str) -> Option<Position> {
        if popup_rect.width <= 6 || popup_rect.height <= row_offset + 2 {
            return None;
        }
        let input_w = unicode_width::UnicodeWidthStr::width(input) as u16;
        let max_x = popup_rect.x + popup_rect.width.saturating_sub(2);
        let cx = (popup_rect.x + 4 + input_w).min(max_x);
        let cy = popup_rect.y + 1 + row_offset;
        Some(Position::new(cx, cy))
    }

    pub fn render(&mut self, f: &mut Frame) {
        let size = f.area();
        let a11y_live_visible = self.is_live_region_visible(size.height);
        let body_height = self.effective_body_height(size.height);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(if a11y_live_visible {
                vec![
                    Constraint::Length(body_height),
                    Constraint::Length(1),
                    Constraint::Length(1),
                ]
            } else {
                vec![Constraint::Length(body_height), Constraint::Length(1)]
            })
            .split(size);

        let body_area = chunks[0];
        let live_area = a11y_live_visible.then(|| chunks[1]);
        let status_area = if a11y_live_visible { chunks[2] } else { chunks[1] };

        let theme = UiTheme::from_config(&self.config.accessibility);
        let border_kind = theme.borders();

        // Body split: Sidebar (ICONS 3 lines + NAV customizable %) and Panes (remaining %)
        let (icons_area, nav_area, panes_area) =
            self.compute_current_body_layout(body_area);

        if !self.sidebar_collapsed && icons_area.width > 0 && nav_area.width > 0 {
            // 1. Render Navigation Sidebar
            let icons_focused = self.focused == "sidebarNav" || self.focused == "0";
            let all_plugin_ids = self.sidebar_host.get_all_plugin_ids();
            let active_id = self.sidebar_host.get_active_view_id();
            let active_pos = all_plugin_ids.iter().position(|id| id == active_id).unwrap_or(0);
            let mut icons_label = Self::build_sidebar_panel_label("NAVIGATION", icons_focused);
            if theme.a11y_active || theme.screen_reader {
                icons_label = format!(
                    "{} ({} {}/{}) ",
                    icons_label.trim_end(),
                    active_id,
                    active_pos + 1,
                    all_plugin_ids.len().max(1)
                );
            }
            if theme.uses_roles {
                icons_label = format!(" [LANDMARK: Navigation]{}", icons_label);
            }
            if theme.screen_reader && icons_focused {
                icons_label = format!("{} [FOCUSED]", icons_label.trim_end());
            }
            let icon_line = Self::build_sidebar_navigation_spans_with_a11y(
                &all_plugin_ids,
                active_id,
                icons_area.width,
                icons_focused,
                &self.config.accessibility,
            );

            let icons_title_style = if icons_focused {
                Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg_primary)
            };
            let icon_block = Block::default()
                .borders(border_kind)
                .border_type(theme.panel_border_type(icons_focused))
                .title(Line::from(Span::styled(icons_label, icons_title_style)))
                .border_style(if icons_focused {
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_border)
                });

            let icon_paragraph = Paragraph::new(vec![icon_line])
                .block(icon_block);
            f.render_widget(icon_paragraph, icons_area);

            // 2. Render NAV Sidebar
            let nav_focused = self.focused == "sidebar" || self.focused == "1";
            let mut nav_label = Self::build_nav_sidebar_label(active_id, nav_focused);
            if theme.uses_roles {
                nav_label = format!(" [LANDMARK: Complementary]{}", nav_label);
            }
            if theme.screen_reader && nav_focused {
                nav_label = format!("{} [FOCUSED]", nav_label.trim_end());
            }
            let content_width = nav_area.width.saturating_sub(2);
            let nav_lines = self
                .sidebar_host
                .render_accessible_styled_lines(content_width, &self.config.accessibility);

            let inner_height = nav_area.height.saturating_sub(2) as usize;
            let selected = self
                .sidebar_host
                .get_active_view()
                .and_then(|p| p.selected_index())
                .unwrap_or(0);

            if inner_height > 0 {
                if !self.sidebar_scrollbar_dragging {
                    if active_id == "aicoder" {
                        if selected >= self.sidebar_scroll_offset + inner_height {
                            self.sidebar_scroll_offset = selected + 1 - inner_height;
                        }
                    } else {
                        if selected < self.sidebar_scroll_offset {
                            self.sidebar_scroll_offset = selected;
                        } else if selected >= self.sidebar_scroll_offset + inner_height {
                            self.sidebar_scroll_offset = selected + 1 - inner_height;
                        }
                    }
                }
            } else {
                self.sidebar_scroll_offset = 0;
            }

            let max_scroll = nav_lines.len().saturating_sub(inner_height);
            if max_scroll > 0 {
                self.sidebar_scroll_offset = self.sidebar_scroll_offset.min(max_scroll);
            } else {
                self.sidebar_scroll_offset = 0;
            }
            let scroll_badge = if nav_lines.len() > inner_height && max_scroll > 0 {
                if self.sidebar_scroll_offset == 0 {
                    " [Top] ".to_string()
                } else if self.sidebar_scroll_offset >= max_scroll {
                    " [Bot] ".to_string()
                } else {
                    let pct = (self.sidebar_scroll_offset * 100) / max_scroll;
                    format!(" [{}%] ", pct)
                }
            } else {
                String::new()
            };

            let nav_title_style = if nav_focused {
                Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg_primary)
            };
            let mut nav_block = Block::default()
                .borders(border_kind)
                .border_type(theme.panel_border_type(nav_focused))
                .title(Line::from(Span::styled(nav_label, nav_title_style)))
                .border_style(if nav_focused {
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_border)
                });

            if !scroll_badge.is_empty() {
                nav_block = nav_block.title_top(
                    Line::from(Span::styled(
                        scroll_badge,
                        Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                    ))
                    .alignment(ratatui::layout::Alignment::Right),
                );
            }

            let mut nav_paragraph = Paragraph::new(nav_lines.clone())
                .block(nav_block)
                .scroll((self.sidebar_scroll_offset as u16, 0));
            if active_id == "command_palette" || active_id == "layout" || active_id == "aicoder" {
                nav_paragraph = nav_paragraph.wrap(Wrap { trim: false });
            }
            f.render_widget(nav_paragraph, nav_area);

            if nav_lines.len() > inner_height && inner_height > 0 {
                use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState};
                let mut scrollbar_state = ScrollbarState::new(max_scroll)
                    .position(self.sidebar_scroll_offset);
                let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(Some(if theme.screen_reader { "^" } else { "▲" }))
                    .end_symbol(Some(if theme.screen_reader { "v" } else { "▼" }))
                    .track_symbol(Some(if theme.screen_reader { "|" } else { "│" }))
                    .thumb_symbol(if theme.screen_reader { "#" } else { "█" })
                    .thumb_style(
                        Style::default()
                            .fg(if theme.high_contrast { theme.fg_focus } else { theme.fg_accent })
                            .add_modifier(Modifier::BOLD),
                    )
                    .track_style(Style::default().fg(theme.fg_border));
                f.render_stateful_widget(scrollbar, nav_area, &mut scrollbar_state);
            }
        }

        // 3. Render Panes
        let mut pane_rects = Vec::new();
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            // In Flow mode terminal is collapsed by default, granting Flow Canvas the full editor area
            pane_rects.push((crate::app::types::PRIMARY_PANE_ID, panes_area));
        } else if let Some(max_id) = self.maximized_pane {
            if self.panes.contains_key(&max_id) {
                pane_rects.push((max_id, panes_area));
            } else {
                compute_layout_rects(&self.layout, panes_area, &mut pane_rects);
            }
        } else {
            compute_layout_rects(&self.layout, panes_area, &mut pane_rects);
        }
        let mut focused_cursor = None;
        let popups_active = self.help_visible
            || self.open_folder_popup.is_visible
            || self.open_file_popup.is_visible
            || self.rename_popup.is_visible
            || self.accessibility_help_popup.is_visible;

        for (pane_id, area) in pane_rects {
            let is_focused = self.focused == pane_id.to_string();
            let mut label = self.build_tab_bar_line(pane_id, is_focused);
            if theme.uses_roles {
                let role_tag = if pane_id == crate::app::types::PRIMARY_PANE_ID {
                    " [LANDMARK: Main]"
                } else {
                    " [LANDMARK: Terminal]"
                };
                let mut spans = vec![Span::styled(
                    role_tag,
                    Style::default()
                        .fg(if theme.high_contrast { theme.fg_focus } else { theme.fg_accent })
                        .add_modifier(Modifier::BOLD),
                )];
                spans.extend(label.spans);
                label = Line::from(spans);
            }

            let pane_block = Block::default()
                .borders(border_kind)
                .border_type(theme.panel_border_type(is_focused))
                .title(label)
                .border_style(if is_focused {
                    Style::default().fg(theme.fg_focus_pane).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_border)
                });

            let inner = pane_block.inner(area);
            if pane_id == crate::app::types::PRIMARY_PANE_ID && self.flow_canvas_active {
                let a11y_cfg = self.config.accessibility.clone();
                let canvas = self.active_flow_canvas_mut();
                canvas.tick_with_reduced_motion(a11y_cfg.reduces_motion());
                let canvas_lines = crate::flow_canvas::render_canvas_with_a11y(canvas, inner, &a11y_cfg);
                let p = Paragraph::new(canvas_lines).block(pane_block);
                f.render_widget(p, area);
                continue;
            }
            if pane_id == crate::app::types::PRIMARY_PANE_ID
                && self.is_explorer_toolbar_visible()
                && inner.height >= 4
                && inner.width >= 10
            {
                let (bar_lines, bar_height) =
                    self.build_explorer_toolbar_lines(inner.width, inner.height);
                let toolbar_rect = ratatui::layout::Rect::new(
                    inner.x,
                    inner.y,
                    inner.width,
                    bar_height,
                );
                let editor_rect = ratatui::layout::Rect::new(
                    inner.x,
                    inner.y + bar_height,
                    inner.width,
                    inner.height.saturating_sub(bar_height),
                );
                f.render_widget(pane_block, area);
                f.render_widget(Paragraph::new(bar_lines), toolbar_rect);

                if let Some(session) = self.panes.get_mut(&pane_id) {
                    let _ = session.resize(editor_rect.height, editor_rect.width);
                    let lines = render_screen_lines(session.terminal.screen());
                    f.render_widget(Paragraph::new(lines), editor_rect);

                    if is_focused && !popups_active && !session.terminal.screen().hide_cursor() {
                        let (row, col) = session.terminal.screen().cursor_position();
                        focused_cursor = cursor_position_in_area(
                            editor_rect,
                            col as usize,
                            row as usize,
                            0,
                        );
                    }
                } else {
                    f.render_widget(Paragraph::new("Initializing terminal..."), editor_rect);
                }
                continue;
            }
            if let Some(session) = self.panes.get_mut(&pane_id) {
                let _ = session.resize(inner.height, inner.width);
                let lines = render_screen_lines(session.terminal.screen());
                let p = Paragraph::new(lines).block(pane_block);
                f.render_widget(p, area);

                if is_focused && !popups_active && !session.terminal.screen().hide_cursor() {
                    let (row, col) = session.terminal.screen().cursor_position();
                    focused_cursor = cursor_position_in_area(inner, col as usize, row as usize, 0);
                }
            } else {
                let p = Paragraph::new("Initializing terminal...").block(pane_block);
                f.render_widget(p, area);
            }
        }

        // 3b. Live Status / Notification / WCAG 4.1.3 Alert Region
        if let (Some(l_area), Some(ref msg)) = (live_area, &self.status_message) {
            let live_line = self.build_live_region_line(msg);
            let live_bg = if crate::ui::is_alert_message(msg) {
                theme.bg_live_alert
            } else {
                theme.bg_live_info
            };
            let live_p = Paragraph::new(live_line).style(Style::default().bg(live_bg).fg(theme.fg_primary));
            f.render_widget(live_p, l_area);
        }

        // 4. Render Status Bar (always show status bar shortcuts)
        let status_line = Self::build_status_bar_line(&self.config);
        let status_style = Style::default()
            .bg(theme.bg_status_bar)
            .fg(theme.fg_primary);
        let status_p = Paragraph::new(status_line).style(status_style);
        f.render_widget(status_p, status_area);

        let modal_hint_fg = theme.fg_muted;
        let modal_info_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_accent };
        let modal_sel_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_success };

        // 5. Render Help Overlay if visible (scrollable, styled, keyboard-contained modal)
        if self.help_visible {
            let help_rect = centered_rect(68, 26, size);
            let raw_lines = Self::build_shortcut_help_lines(&self.config);
            let total_lines = raw_lines.len();
            let visible_height = help_rect.height.saturating_sub(2) as usize;
            self.help_visible_height.set(visible_height.max(1));
            let max_scroll = total_lines.saturating_sub(visible_height);
            let offset = self.help_scroll_offset.min(max_scroll);

            let display_lines: Vec<Line> = raw_lines
                .into_iter()
                .skip(offset)
                .take(visible_height)
                .map(|l| {
                    if l.starts_with("Shortcuts Reference")
                        || l.starts_with("Explorer only:")
                        || l.starts_with("Accessibility")
                    {
                        Line::from(Span::styled(
                            l,
                            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                        ))
                    } else if l.chars().all(|c| c == '─' || c == '-') && !l.is_empty() {
                        Line::from(Span::styled(
                            theme.separator_char().to_string().repeat(l.chars().count()),
                            Style::default().fg(theme.fg_border),
                        ))
                    } else if let Some((key_part, desc_part)) = l.split_once(':') {
                        Line::from(vec![
                            Span::styled(
                                key_part.to_string(),
                                Style::default().fg(modal_info_fg).add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(":", Style::default().fg(theme.fg_muted)),
                            Span::styled(desc_part.to_string(), Style::default().fg(theme.fg_primary)),
                        ])
                    } else {
                        Line::from(Span::styled(l, Style::default().fg(theme.fg_muted)))
                    }
                })
                .collect();

            let help_title = self.with_a11y_role("DIALOG", "Shortcuts Help (↑/↓ Scroll, Esc / Alt+m Close)");
            let mut help_block = self.build_modal_block(help_title, modal_info_fg, &theme);
            if total_lines > visible_height {
                let scroll_info = format!(
                    " [{}-{}/{}] ",
                    offset + 1,
                    (offset + visible_height).min(total_lines),
                    total_lines
                );
                help_block = help_block.title_top(
                    Line::from(Span::styled(
                        scroll_info,
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ))
                    .alignment(ratatui::layout::Alignment::Right),
                );
            }
            let help_p = Paragraph::new(display_lines).block(help_block);
            f.render_widget(Clear, help_rect);
            f.render_widget(help_p, help_rect);
        }

        // 6. Render Open Folder Popup if visible
        if self.open_folder_popup.is_visible {
            let popup_rect = centered_rect(72, 16, size);
            let filtered = self.filtered_folder_suggestions();
            let total_sugg = filtered.len();
            let max_visible = popup_rect.height.saturating_sub(7).max(1) as usize;
            let scroll = compute_scroll_window(self.open_folder_popup.selected_index, total_sugg, max_visible);

            let mut popup_lines = vec![
                Line::from(vec![Span::styled(
                    " Enter folder path to open in a new window: ",
                    Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                )]),
                Line::from(vec![
                    Span::styled(" > ", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)),
                    Span::styled(
                        &self.open_folder_popup.input,
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(theme.fg_accent)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    if total_sugg > max_visible {
                        format!(
                            " Suggestions ({}-{} of {}, ↑/↓/PgUp/PgDn/Home/End, Tab complete):",
                            scroll + 1,
                            (scroll + max_visible).min(total_sugg),
                            total_sugg
                        )
                    } else {
                        format!(" Suggestions ({} available, ↑/↓/Home/End, Tab complete):", total_sugg)
                    },
                    Style::default().fg(modal_info_fg),
                )),
            ];

            if filtered.is_empty() {
                popup_lines.push(Line::from(Span::styled(
                    "   No matching folders — press Enter to create/open typed path",
                    Style::default().fg(modal_hint_fg),
                )));
            } else {
                for (idx, suggestion) in filtered.iter().enumerate().skip(scroll).take(max_visible) {
                    let is_selected = idx == self.open_folder_popup.selected_index;
                    let marker = if is_selected { "> " } else { "  " };
                    let pos_tag = if is_selected && theme.uses_roles {
                        format!(" [OPTION {}/{} SELECTED]", idx + 1, total_sugg)
                    } else {
                        String::new()
                    };
                    let icon = if theme.screen_reader { "" } else { "📁 " };
                    let style = if is_selected {
                        theme.selected_list_row_style()
                    } else {
                        Style::default().fg(theme.fg_primary)
                    };
                    popup_lines.push(Line::from(vec![
                        Span::styled(marker, style),
                        Span::styled(format!("{}{}{}", icon, suggestion.display(), pos_tag), style),
                    ]));
                }
            }

            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Open in New Window | Esc: Cancel | Tab: Complete | Ctrl+U: Clear]",
                Style::default().fg(modal_hint_fg),
            )));

            let popup_block = self.build_modal_block(
                self.with_a11y_role("DIALOG", "Open Folder (New Window)"),
                modal_info_fg,
                &theme,
            );

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
            focused_cursor = Self::popup_input_cursor_pos(popup_rect, 1, &self.open_folder_popup.input);
        }

        // 6b. Render Open File Popup if visible
        if self.open_file_popup.is_visible {
            let popup_rect = centered_rect(72, 16, size);
            let filtered_suggestions = self.filtered_file_suggestions();
            let total_sugg = filtered_suggestions.len();
            let max_visible = popup_rect.height.saturating_sub(7).max(1) as usize;
            let scroll = compute_scroll_window(self.open_file_popup.selected_index, total_sugg, max_visible);

            let mut popup_lines = vec![
                Line::from(vec![Span::styled(
                    " Enter file path to open in editor: ",
                    Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                )]),
                Line::from(vec![
                    Span::styled(" > ", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)),
                    Span::styled(
                        &self.open_file_popup.input,
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(theme.fg_accent)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    if total_sugg > max_visible {
                        format!(
                            " Suggestions ({}-{} of {}, ↑/↓/PgUp/PgDn/Home/End, Tab complete):",
                            scroll + 1,
                            (scroll + max_visible).min(total_sugg),
                            total_sugg
                        )
                    } else {
                        format!(" Suggestions ({} matched, ↑/↓/Home/End, Tab complete):", total_sugg)
                    },
                    Style::default().fg(modal_info_fg),
                )),
            ];

            if filtered_suggestions.is_empty() {
                popup_lines.push(Line::from(Span::styled(
                    "   No matching files — press Enter to open typed path or Esc to cancel",
                    Style::default().fg(modal_hint_fg),
                )));
            } else {
                for (idx, suggestion) in filtered_suggestions.iter().enumerate().skip(scroll).take(max_visible) {
                    let is_selected = idx == self.open_file_popup.selected_index;
                    let marker = if is_selected { "> " } else { "  " };
                    let pos_tag = if is_selected && theme.uses_roles {
                        format!(" [OPTION {}/{} SELECTED]", idx + 1, total_sugg)
                    } else {
                        String::new()
                    };
                    let icon = if theme.screen_reader { "" } else { "📄 " };
                    let style = if is_selected {
                        theme.selected_list_row_style()
                    } else {
                        Style::default().fg(theme.fg_primary)
                    };
                    popup_lines.push(Line::from(vec![
                        Span::styled(marker, style),
                        Span::styled(format!("{}{}{}", icon, suggestion.display(), pos_tag), style),
                    ]));
                }
            }

            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Open in Editor | Esc: Cancel | Tab: Complete | Ctrl+U: Clear]",
                Style::default().fg(modal_hint_fg),
            )));

            let popup_block = self.build_modal_block(
                self.with_a11y_role("DIALOG", "Open File"),
                modal_sel_fg,
                &theme,
            );

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
            focused_cursor = Self::popup_input_cursor_pos(popup_rect, 1, &self.open_file_popup.input);
        }

        // 7. Render Rename Popup if visible
        if self.rename_popup.is_visible {
            let popup_rect = centered_rect(66, 10, size);
            let title = if self.rename_popup.is_dir {
                self.with_a11y_role("DIALOG", "Rename Folder [DIR]")
            } else {
                self.with_a11y_role("DIALOG", "Rename File [FILE]")
            };
            let is_empty_input = self.rename_popup.input.trim().is_empty();
            let mut popup_lines = vec![
                Line::from(vec![Span::styled(
                    format!(" Current path: {}", self.rename_popup.target_path.display()),
                    Style::default().fg(modal_info_fg),
                )]),
                Line::from(""),
                Line::from(vec![Span::styled(
                    " Enter new name: ",
                    Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                )]),
                Line::from(vec![
                    Span::styled(" > ", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)),
                    Span::styled(
                        &self.rename_popup.input,
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(theme.fg_accent)),
                ]),
                Line::from(""),
            ];
            if is_empty_input {
                popup_lines.push(Line::from(Span::styled(
                    " [!] Name cannot be empty • [Esc: Cancel]",
                    Style::default().fg(theme.fg_danger).add_modifier(Modifier::BOLD),
                )));
            } else {
                popup_lines.push(Line::from(Span::styled(
                    " [Enter: Rename | Esc: Cancel | Ctrl+U: Clear]",
                    Style::default().fg(modal_hint_fg),
                )));
            }

            let popup_block = self.build_modal_block(title, theme.fg_focus, &theme);

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
            focused_cursor = Self::popup_input_cursor_pos(popup_rect, 3, &self.rename_popup.input);
        }

        // 8. Render Accessibility & WCAG Help Popup if visible
        if self.accessibility_help_popup.is_visible {
            let help_rect = centered_rect(76, 22, size);
            let lines = self.build_accessibility_help_lines();
            let total_lines = lines.len();
            let visible_height = help_rect.height.saturating_sub(2) as usize;
            self.accessibility_help_visible_height.set(visible_height.max(1));
            let offset = self
                .accessibility_help_popup
                .scroll_offset
                .min(total_lines.saturating_sub(visible_height));

            let display_lines: Vec<Line> = lines
                .iter()
                .skip(offset)
                .take(visible_height)
                .map(|l| {
                    let style = if l.starts_with("===") || l.starts_with("KEYBOARD") {
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("1. ") || l.starts_with("2. ") || l.starts_with("3. ") || l.starts_with("4. ") {
                        Style::default().fg(modal_info_fg).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("Status:") {
                        Style::default().fg(modal_sel_fg).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("Press Esc") {
                        Style::default().fg(theme.fg_focus)
                    } else if l.chars().all(|c| c == '─' || c == '-') && !l.is_empty() {
                        Style::default().fg(theme.fg_border)
                    } else {
                        Style::default().fg(theme.fg_primary)
                    };
                    Line::from(Span::styled(l.clone(), style))
                })
                .collect();

            let mut block = self.build_modal_block(
                self.with_a11y_role("DIALOG", "Accessibility & WCAG Help (F1 / Esc)"),
                modal_info_fg,
                &theme,
            );

            if total_lines > visible_height {
                let scroll_info = format!(
                    " [{}-{}/{}] ",
                    offset + 1,
                    (offset + visible_height).min(total_lines),
                    total_lines
                );
                block = block.title_top(
                    Line::from(Span::styled(
                        scroll_info,
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ))
                    .alignment(ratatui::layout::Alignment::Right),
                );
            }

            let help_p = Paragraph::new(display_lines).block(block);
            f.render_widget(Clear, help_rect);
            f.render_widget(help_p, help_rect);
        }

        if let Some(pos) = focused_cursor {
            f.set_cursor_position(pos);
        }
    }
}

