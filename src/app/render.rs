use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use crate::layout::compute_layout_rects;
use crate::ui::{centered_rect, cursor_position_in_area, render_screen_lines};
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

    pub fn render(&mut self, f: &mut Frame) {
        let size = f.area();
        let main_height = Self::layout_height(size.height);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(main_height), Constraint::Length(1)])
            .split(size);

        let body_area = chunks[0];
        let status_area = chunks[1];

        // Body split: Sidebar (ICONS 3 lines + NAV customizable %) and Panes (remaining %)
        let (icons_area, nav_area, panes_area) =
            self.compute_current_body_layout(body_area);

        if !self.sidebar_collapsed && icons_area.width > 0 && nav_area.width > 0 {
            // 1. Render Navigation Sidebar
            let icons_focused = self.focused == "sidebarNav" || self.focused == "0";
            let mut icons_label = Self::build_sidebar_panel_label("NAVIGATION", icons_focused);
            if self.config.accessibility.screen_reader_mode && icons_focused {
                icons_label = format!("{} [FOCUSED]", icons_label.trim_end());
            }
            let all_plugin_ids = self.sidebar_host.get_all_plugin_ids();
            let active_id = self.sidebar_host.get_active_view_id();
            let icon_line =
                Self::build_sidebar_navigation_spans(&all_plugin_ids, active_id, icons_area.width);

            let icon_block = Block::default()
                .borders(Borders::ALL)
                .title(icons_label)
                .border_style(if icons_focused {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Yellow)
                    }
                } else {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    }
                });

            let icon_paragraph = Paragraph::new(vec![icon_line])
                .block(icon_block);
            f.render_widget(icon_paragraph, icons_area);

            // 2. Render NAV Sidebar
            let nav_focused = self.focused == "sidebar" || self.focused == "1";
            let mut nav_label = Self::build_nav_sidebar_label(active_id, nav_focused);
            if self.config.accessibility.screen_reader_mode && nav_focused {
                nav_label = format!("{} [FOCUSED]", nav_label.trim_end());
            }
            let content_width = nav_area.width.saturating_sub(2);
            let nav_lines = self.sidebar_host.render_active_styled_lines(content_width);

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

            let mut nav_block = Block::default()
                .borders(Borders::ALL)
                .title(nav_label)
                .border_style(if nav_focused {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Yellow)
                    }
                } else {
                    if self.config.accessibility.high_contrast {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    }
                });

            if !scroll_badge.is_empty() {
                nav_block = nav_block.title_top(
                    ratatui::text::Line::from(ratatui::text::Span::styled(
                        scroll_badge,
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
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
                    .begin_symbol(Some("▲"))
                    .end_symbol(Some("▼"))
                    .track_symbol(Some("│"))
                    .thumb_symbol("█")
                    .thumb_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
                    .track_style(Style::default().fg(Color::DarkGray));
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
            let label = self.build_tab_bar_line(pane_id, is_focused);

            let pane_block = Block::default()
                .borders(Borders::ALL)
                .title(label)
                .border_style(if is_focused {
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
                });

            let inner = pane_block.inner(area);
            if pane_id == crate::app::types::PRIMARY_PANE_ID && self.flow_canvas_active {
                let canvas = self.active_flow_canvas_mut();
                canvas.tick();
                let canvas_lines = crate::flow_canvas::render_canvas(canvas, inner);
                let p = Paragraph::new(canvas_lines).block(pane_block);
                f.render_widget(p, area);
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

        // 4. Render Status Bar (always show status bar shortcuts)
        let status_line = Self::build_status_bar_line(&self.config);
        let status_style = if self.config.accessibility.high_contrast {
            Style::default().bg(Color::Black).fg(Color::White)
        } else {
            Style::default()
                .bg(Color::Rgb(0, 85, 170))
                .fg(Color::Rgb(255, 255, 255))
        };
        let status_p = Paragraph::new(status_line).style(status_style);
        f.render_widget(status_p, status_area);

        // 5. Render Help Overlay if visible
        if self.help_visible {
            let help_rect = centered_rect(60, 24, size);
            let help_lines = Self::build_shortcut_help_lines(&self.config);
            let help_block = Block::default()
                .borders(Borders::ALL)
                .title(" Shortcuts Help ")
                .style(Style::default().bg(Color::Black).fg(Color::White));
            let help_p = Paragraph::new(
                help_lines
                    .into_iter()
                    .map(Line::from)
                    .collect::<Vec<Line>>(),
            )
            .block(help_block);
            f.render_widget(Clear, help_rect);
            f.render_widget(help_p, help_rect);
        }

        // 6. Render Open Folder Popup if visible
        if self.open_folder_popup.is_visible {
            let popup_rect = centered_rect(70, 16, size);
            let mut popup_lines = vec![
                Line::from(vec![
                    Span::styled(
                        " Enter folder path to open in a new window: ",
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::raw(" > "),
                    Span::styled(
                        &self.open_folder_popup.input,
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(Color::Gray)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    " Suggestions (Up/Down to navigate, Tab to select):",
                    Style::default().fg(Color::Cyan),
                )),
            ];

            for (idx, suggestion) in self.open_folder_popup.suggestions.iter().take(8).enumerate() {
                let is_selected = idx == self.open_folder_popup.selected_index;
                let marker = if is_selected { "> " } else { "  " };
                let style = if is_selected {
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                popup_lines.push(Line::from(vec![
                    Span::raw(marker),
                    Span::styled(format!("📁 {}", suggestion.display()), style),
                ]));
            }

            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Open in New Window | Esc: Cancel | Tab: Complete]",
                Style::default().fg(Color::DarkGray),
            )));

            let popup_block = Block::default()
                .borders(Borders::ALL)
                .title(" Open Folder (New Window) ")
                .border_style(Style::default().fg(Color::Cyan))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
        }

        // 6b. Render Open File Popup if visible
        if self.open_file_popup.is_visible {
            let popup_rect = centered_rect(70, 16, size);
            let mut popup_lines = vec![
                Line::from(vec![
                    Span::styled(
                        " Enter file path to open in editor: ",
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::raw(" > "),
                    Span::styled(
                        &self.open_file_popup.input,
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(Color::Gray)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    " Suggestions (Up/Down to navigate, Tab to select):",
                    Style::default().fg(Color::Cyan),
                )),
            ];

            let filtered_suggestions: Vec<&std::path::PathBuf> = if self.open_file_popup.input.trim().is_empty() {
                self.open_file_popup.suggestions.iter().collect()
            } else {
                let query = self.open_file_popup.input.trim().to_lowercase();
                self.open_file_popup
                    .suggestions
                    .iter()
                    .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
                    .collect()
            };

            for (idx, suggestion) in filtered_suggestions.iter().take(8).enumerate() {
                let is_selected = idx == self.open_file_popup.selected_index;
                let marker = if is_selected { "> " } else { "  " };
                let style = if is_selected {
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                popup_lines.push(Line::from(vec![
                    Span::raw(marker),
                    Span::styled(format!("📄 {}", suggestion.display()), style),
                ]));
            }

            popup_lines.push(Line::from(""));
            popup_lines.push(Line::from(Span::styled(
                " [Enter: Open in Editor | Esc: Cancel | Tab: Complete]",
                Style::default().fg(Color::DarkGray),
            )));

            let popup_block = Block::default()
                .borders(Borders::ALL)
                .title(" Open File ")
                .border_style(Style::default().fg(Color::Green))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
        }

        // 7. Render Rename Popup if visible
        if self.rename_popup.is_visible {
            let popup_rect = centered_rect(65, 10, size);
            let title = if self.rename_popup.is_dir {
                " Rename Folder "
            } else {
                " Rename File "
            };
            let popup_lines = vec![
                Line::from(vec![
                    Span::styled(
                        format!(" Current path: {}", self.rename_popup.target_path.display()),
                        Style::default().fg(Color::Cyan),
                    ),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled(
                        " Enter new name: ",
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::raw(" > "),
                    Span::styled(
                        &self.rename_popup.input,
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("_", Style::default().fg(Color::Gray)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    " [Enter: Rename | Esc: Cancel]",
                    Style::default().fg(Color::DarkGray),
                )),
            ];

            let popup_block = Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(Color::Yellow))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            let popup_p = Paragraph::new(popup_lines).block(popup_block);
            f.render_widget(Clear, popup_rect);
            f.render_widget(popup_p, popup_rect);
        }

        // 8. Render Accessibility & WCAG Help Popup if visible
        if self.accessibility_help_popup.is_visible {
            let help_rect = centered_rect(76, 22, size);
            let lines = self.build_accessibility_help_lines();
            let total_lines = lines.len();
            let visible_height = help_rect.height.saturating_sub(2) as usize;
            let offset = self.accessibility_help_popup.scroll_offset;

            let display_lines: Vec<Line> = lines
                .iter()
                .skip(offset)
                .take(visible_height)
                .map(|l| {
                    let style = if l.starts_with("===") || l.starts_with("KEYBOARD") {
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("1. ") || l.starts_with("2. ") || l.starts_with("3. ") || l.starts_with("4. ") {
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("Status:") {
                        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
                    } else if l.starts_with("Press Esc") {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::White)
                    };
                    Line::from(Span::styled(l.clone(), style))
                })
                .collect();

            let border_color = if self.config.accessibility.high_contrast {
                Color::Yellow
            } else {
                Color::Cyan
            };

            let scroll_info = if total_lines > visible_height {
                format!(" [{}-{}/{}] ", offset + 1, (offset + visible_height).min(total_lines), total_lines)
            } else {
                String::new()
            };

            let mut block = Block::default()
                .borders(Borders::ALL)
                .title(" Accessibility & WCAG Help (F1 / Esc) ")
                .border_style(Style::default().fg(border_color).add_modifier(Modifier::BOLD))
                .style(Style::default().bg(Color::Black).fg(Color::White));

            if !scroll_info.is_empty() {
                block = block.title_top(
                    Line::from(Span::styled(scroll_info, Style::default().fg(Color::Yellow)))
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

