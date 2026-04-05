macro_rules! app_rendering {
    () => {
    fn vt100_color_to_ratatui(color: vt100::Color) -> Option<Color> {
        match color {
            vt100::Color::Default => None,
            vt100::Color::Idx(index) => Some(match index {
                0 => Color::Black,
                1 => Color::Red,
                2 => Color::Green,
                3 => Color::Yellow,
                4 => Color::Blue,
                5 => Color::Magenta,
                6 => Color::Cyan,
                7 => Color::Gray,
                8 => Color::DarkGray,
                9 => Color::LightRed,
                10 => Color::LightGreen,
                11 => Color::LightYellow,
                12 => Color::LightBlue,
                13 => Color::LightMagenta,
                14 => Color::LightCyan,
                15 => Color::White,
                value => Color::Indexed(value),
            }),
            vt100::Color::Rgb(red, green, blue) => Some(Color::Rgb(red, green, blue)),
        }
    }

    fn vt100_cell_style(cell: &vt100::Cell) -> Style {
        let mut style = Style::default();
        let mut foreground = Self::vt100_color_to_ratatui(cell.fgcolor());
        let mut background = Self::vt100_color_to_ratatui(cell.bgcolor());

        if cell.inverse() {
            std::mem::swap(&mut foreground, &mut background);
        }

        if let Some(color) = foreground {
            style = style.fg(color);
        }
        if let Some(color) = background {
            style = style.bg(color);
        }
        if cell.bold() {
            style = style.add_modifier(Modifier::BOLD);
        }
        if cell.italic() {
            style = style.add_modifier(Modifier::ITALIC);
        }
        if cell.underline() {
            style = style.add_modifier(Modifier::UNDERLINED);
        }

        style
    }

    fn terminal_rows_styled_from_screen(screen: &vt100::Screen) -> Vec<Line<'static>> {
        let (rows, cols) = screen.size();
        let mut styled_rows = Vec::with_capacity(rows as usize);

        for row in 0..rows {
            let mut spans = Vec::new();
            let mut current_text = String::new();
            let mut current_style = Style::default();
            let mut has_style = false;

            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }

                let contents = if cell.has_contents() {
                    cell.contents()
                } else {
                    " ".to_string()
                };
                let style = Self::vt100_cell_style(cell);

                if !has_style {
                    current_style = style;
                    has_style = true;
                }

                if style == current_style {
                    current_text.push_str(&contents);
                } else {
                    spans.push(Span::styled(std::mem::take(&mut current_text), current_style));
                    current_text.push_str(&contents);
                    current_style = style;
                }
            }

            if !current_text.is_empty() || spans.is_empty() {
                spans.push(Span::styled(current_text, current_style));
            }

            styled_rows.push(Line::from(spans));
        }

        styled_rows
    }

    fn terminal_rows_styled(session: &PaneSession) -> Vec<Line<'static>> {
        Self::terminal_rows_styled_from_screen(session.terminal.screen())
    }

    fn render(&self, frame: &mut Frame<'_>) {
        let content = content_area(frame.area());
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);

        for (pane_id, rect) in rects {
            if pane_id == OUTPUT_PANE_ID {
                let focused = pane_id == self.state.focused;
                let border_style = if focused {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default().fg(Color::Gray)
                };

                let mut pane_title = format!("[ W{} ] ", pane_id);
                if let Some(tab_group) = crate::layout::get_tab_group(&self.layout, pane_id) {
                    for (i, &t_id) in tab_group.iter().enumerate() {
                        let display_index = i + 1;
                        let is_active = t_id == pane_id;
                        let active_marker = if is_active { "*" } else { "" };
                        let preview_source = if self.is_nav_panel_mode(t_id) {
                            self.sidebar.nav_command_label()
                        } else if t_id == SIDEBAR_PANE_ID {
                            self.sidebar.active_command_label()
                        } else if let Some(s) = self.panes.get(&t_id) {
                            s.last_command.clone()
                        } else {
                            "idle".to_string()
                        };
                        pane_title.push_str(&format!(
                            "[ T{}{}{} ] ",
                            display_index,
                            active_marker,
                            command_preview(&preview_source)
                        ));
                    }
                }
                let pane_title = format!(
                    "{} | cmd:{}",
                    pane_title.trim_end(),
                    self.output_sidebar.command_label()
                );

                let block = Block::default()
                    .title(pane_title)
                    .borders(Borders::ALL)
                    .border_style(border_style);
                let inner = block.inner(rect);
                frame.render_widget(block, rect);

                let all_lines = self.output_sidebar.list_lines();
                let total = all_lines.len() + 1;
                let height = inner.height.saturating_sub(0) as usize;
                let visible = height.max(1);
                let start = if let Some(session) = self.panes.get(&pane_id) {
                    session.scroll.min(total.saturating_sub(visible))
                } else {
                    0usize
                };
                let end = (start + visible).min(total);
                let slice = all_lines
                    .into_iter()
                    .chain(std::iter::once("".to_string()))
                    .skip(start)
                    .take(end - start)
                    .collect::<Vec<_>>();
                let body = Paragraph::new(slice.join("\n")).wrap(Wrap { trim: false });
                frame.render_widget(body, inner);
                continue;
            }

            if let Some(session) = self.panes.get(&pane_id) {
                self.render_pane(frame, rect, pane_id, session);
            }
        }

        self.render_status(frame);
        self.render_shortcuts_help(frame);
        self.file_search_popup.render(frame);
        self.render_pane_error(frame);
    }

    fn render_pane(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        pane_id: PaneId,
        session: &PaneSession,
    ) {
        let focused = pane_id == self.state.focused;
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        };

        fn contains(node: &LayoutNode, target: PaneId) -> bool {
            match node {
                LayoutNode::TabGroup { panes, .. } => panes.contains(&target),
                LayoutNode::Split { first, second, .. } => {
                    contains(first, target) || contains(second, target)
                }
            }
        }

        fn representative(node: &LayoutNode, target: PaneId) -> Option<PaneId> {
            match node {
                LayoutNode::TabGroup { panes, .. } => {
                    if panes.contains(&target) {
                        Some(panes[0])
                    } else {
                        None
                    }
                }
                LayoutNode::Split { first, second, .. } => {
                    let in_first = contains(first, target);
                    let in_second = contains(second, target);
                    if in_first && in_second {
                        let mut ids = Vec::new();
                        crate::layout::collect_leaf_ids(node, &mut ids);
                        ids.into_iter().next()
                    } else if in_first {
                        representative(first, target)
                    } else if in_second {
                        representative(second, target)
                    } else {
                        None
                    }
                }
            }
        }

        let window_rep = representative(&self.layout, pane_id).unwrap_or(pane_id);
        let mut pane_title = format!("[ W{} ] ", window_rep);
        if let Some(tab_group) = crate::layout::get_tab_group(&self.layout, pane_id) {
            for (i, &t_id) in tab_group.iter().enumerate() {
                let display_index = i + 1;
                let is_active = t_id == pane_id;
                let active_marker = if is_active { "*" } else { "" };
                let preview_source = if self.is_nav_panel_mode(t_id) {
                    self.sidebar.nav_command_label()
                } else if t_id == SIDEBAR_PANE_ID {
                    self.sidebar.active_command_label()
                } else if let Some(s) = self.panes.get(&t_id) {
                    s.last_command.clone()
                } else {
                    "idle".to_string()
                };
                pane_title.push_str(&format!(
                    "[ T{}{}{} ] ",
                    display_index,
                    active_marker,
                    command_preview(&preview_source)
                ));
            }
        }
        let pane_command = if self.is_nav_panel_mode(pane_id) {
            self.sidebar.nav_command_label()
        } else if pane_id == SIDEBAR_PANE_ID {
            self.sidebar.active_command_label()
        } else {
            session.last_command.clone()
        };

        let mut title_spans = vec![];
        if session.last_command.starts_with("buffer-log:") {
            let clear_hint = self
                .config
                .shortcuts
                .log_clear
                .0
                .first()
                .map(|s| s.replace(" ", ""))
                .unwrap_or_else(|| "ggdG".to_string());
            title_spans.push(Span::styled(
                format!(" [Clear ({})] ", clear_hint),
                Style::default().fg(Color::Yellow).bg(Color::DarkGray),
            ));
            title_spans.push(Span::raw(" "));
        }
        title_spans.push(Span::raw(format!(
            "{} | cmd:{}",
            pane_title.trim_end(),
            pane_command
        )));

        let block = Block::default()
            .title(Line::from(title_spans))
            .borders(Borders::ALL)
            .border_style(border_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        if self.is_nav_panel_mode(pane_id) {
            let body =
                Paragraph::new(self.sidebar.nav_lines().join("\n")).wrap(Wrap { trim: false });
            frame.render_widget(body, inner);
        } else if pane_id == SIDEBAR_PANE_ID {
            let all_lines = self.sidebar.active_lines(inner.width);
            let scroll = self.sidebar.active_scroll();
            let height = inner.height as usize;
            let visible: Vec<ratatui::text::Line<'static>> =
                all_lines.into_iter().skip(scroll).take(height).collect();
            let body = Paragraph::new(visible);
            frame.render_widget(body, inner);
        } else if session.last_command.starts_with("buffer-log:") {
            let all_rows_styled = if let Some((_, rows)) = &session.log_cache {
                rows
            } else {
                return;
            };

            let total = all_rows_styled.len();
            let height = inner.height as usize;
            let visible = height.max(1);

            let start_idx = if total <= visible {
                0usize
            } else {
                let max_scroll = total.saturating_sub(visible);
                let scroll = session.scroll.min(max_scroll);
                total.saturating_sub(visible).saturating_sub(scroll)
            };
            let end_idx = (start_idx + visible).min(total);

            let rows_to_show = all_rows_styled
                .iter()
                .skip(start_idx)
                .take(end_idx - start_idx)
                .cloned()
                .collect::<Vec<_>>();

            let body = Paragraph::new(rows_to_show).scroll((0, session.horizontal_scroll as u16));
            frame.render_widget(body, inner);
        } else {
            let body = Paragraph::new(Self::terminal_rows_styled(session)).wrap(Wrap { trim: false });
            frame.render_widget(body, inner);
        }

        if focused {
            if let Some(position) = self.pane_cursor_position(pane_id, inner, session) {
                frame.set_cursor_position(position);
            }
        }
    }

    fn pane_cursor_position(
        &self,
        pane_id: PaneId,
        inner: Rect,
        session: &PaneSession,
    ) -> Option<Position> {
        if inner.width == 0 || inner.height == 0 || self.show_shortcuts_help {
            return None;
        }
        if self
            .pane_error
            .as_ref()
            .is_some_and(|pane_error| pane_error.pane_id == pane_id)
        {
            return None;
        }
        if self.is_nav_panel_mode(pane_id) {
            return None;
        }
        if session.last_command.starts_with("buffer-log:") {
            let mut total_rows = 0;
            for l in session.lines.iter() {
                total_rows += wrap_text_to_lines(l, inner.width as usize).len();
            }
            total_rows += 3;

            let height = inner.height as usize;
            let visible = height.max(1);

            let start_idx = if total_rows <= visible {
                0usize
            } else {
                let max_scroll = total_rows.saturating_sub(visible);
                let scroll = session.scroll.min(max_scroll);
                total_rows.saturating_sub(visible).saturating_sub(scroll)
            };

            let last_line_idx = total_rows.saturating_sub(3);
            let row_offset = (last_line_idx as i64) - (start_idx as i64);
            let _visible_row = row_offset.clamp(0, (visible as i64) - 1) as u16;

            let cx = (session.cursor_x as u16)
                .saturating_sub(session.horizontal_scroll as u16)
                .min(inner.width.saturating_sub(1));
            let cy = (inner.height.saturating_sub(1))
                .saturating_sub(session.cursor_y.saturating_sub(session.scroll) as u16)
                .min(inner.height.saturating_sub(1));
            return Some(Position::new(inner.x + cx, inner.y + cy));
        }
        if pane_id == SIDEBAR_PANE_ID {
            return None;
        }
        self.terminal_cursor_position(inner, session)
    }

    fn terminal_cursor_position(&self, inner: Rect, session: &PaneSession) -> Option<Position> {
        let screen = session.terminal.screen();
        if screen.hide_cursor() {
            return None;
        }
        let (row, column) = screen.cursor_position();
        cursor_position_in_area(inner, column as usize, row as usize, 0)
    }

    fn pane_inner_area(&self, pane_id: PaneId) -> Option<Rect> {
        let content = content_area(self.last_area);
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        rects
            .into_iter()
            .find(|(current_id, _)| *current_id == pane_id)
            .map(|(_, rect)| Block::default().borders(Borders::ALL).inner(rect))
    }

    fn focused_command_label(&self) -> String {
        if self.is_nav_panel_mode(self.state.focused) {
            self.sidebar.nav_command_label()
        } else if self.state.focused == SIDEBAR_PANE_ID {
            self.sidebar.active_command_label()
        } else {
            self.panes
                .get(&self.state.focused)
                .map(|session| session.last_command.clone())
                .unwrap_or_default()
        }
    }

    fn render_status(&self, frame: &mut Frame<'_>) {
        let area = frame.area();
        let status = Rect::new(
            area.x,
            area.y + area.height.saturating_sub(STATUS_HEIGHT),
            area.width,
            STATUS_HEIGHT,
        );
        let shortcuts = &self.config.shortcuts;
        let bfmt = |s: &crate::config::ShortcutBindings| s.to_string().replace(&shortcuts.base_shortcut, "base");
        let controls = format!(
            "base={} | {} split-v | {} split-h | {} wider | {} narrower | {} taller | {} shorter | {} focus-next | {} focus-prev | {} close | {} reset | {} help | {} quit",
            &shortcuts.base_shortcut,
            bfmt(&shortcuts.split_vertical),
            bfmt(&shortcuts.split_horizontal),
            bfmt(&shortcuts.resize_width_increase),
            bfmt(&shortcuts.resize_width_decrease),
            bfmt(&shortcuts.resize_height_increase),
            bfmt(&shortcuts.resize_height_decrease),
            bfmt(&shortcuts.focus_next),
            bfmt(&shortcuts.focus_previous),
            bfmt(&shortcuts.close_pane),
            bfmt(&shortcuts.reset_layout),
            bfmt(&shortcuts.help),
            bfmt(&shortcuts.quit)
        );
        let focused_pane = self.state.focused;
        let focused_cmd = self
            .panes
            .get(&focused_pane)
            .map(|s| s.last_command.clone())
            .unwrap_or_else(|| "<none>".to_string());
        let text = format!(
            "{} | sidebar:{} | focused:W{} {} | Cmd: {} | {}",
            controls,
            self.sidebar.active_label(),
            focused_pane,
            self.focused_command_label(),
            focused_cmd,
            self.status_message
        );
        let widget = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::White));
        frame.render_widget(widget, status);
    }

    fn render_shortcuts_help(&self, frame: &mut Frame<'_>) {
        if !self.show_shortcuts_help {
            return;
        }
        let area = centered_rect(HELP_POPUP_WIDTH, HELP_POPUP_HEIGHT, frame.area());
        let block = Block::default()
            .title("Shortcuts")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        
        frame.render_widget(Clear, area);
        
        let lines = self.get_shortcuts_help_lines();
        let list_items: Vec<ListItem> = lines
            .into_iter()
            .map(|l| ListItem::new(Line::from(l)))
            .collect();
            
        let list = List::new(list_items)
            .block(block)
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
            .highlight_symbol(">> ");
            
        let mut list_state = ListState::default();
        list_state.select(Some(self.shortcuts_help_selected));
        
        frame.render_stateful_widget(list, area, &mut list_state);
    }

    fn render_pane_error(&self, frame: &mut Frame<'_>) {
        let Some(pane_error) = &self.pane_error else {
            return;
        };
        let content = content_area(frame.area());
        let mut rects = Vec::new();
        compute_layout_rects(&self.layout, content, &mut rects);
        let Some((_, pane_area)) = rects
            .into_iter()
            .find(|(pane_id, _)| *pane_id == pane_error.pane_id)
        else {
            return;
        };

        let popup = centered_rect_within(ERROR_POPUP_WIDTH, ERROR_POPUP_HEIGHT, pane_area);
        let block = Block::default()
            .title(format!("Error P{}", pane_error.pane_id))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red));
        let inner = block.inner(popup);

        frame.render_widget(Clear, popup);
        frame.render_widget(block, popup);
        frame.render_widget(
            Paragraph::new(format!("{}\nEsc: close", pane_error.message))
                .style(Style::default().fg(Color::Red)),
            inner,
        );
    }

    };
}
