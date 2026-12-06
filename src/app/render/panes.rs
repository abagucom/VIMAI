use ratatui::{
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

use crate::ui::{cursor_position_in_area, render_screen_lines, UiTheme};

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};

impl VimaiApp {
    pub(super) fn render_workspace_panes(
        &mut self,
        f: &mut Frame,
        panes_area: Rect,
        theme: &UiTheme,
    ) -> Option<Position> {
        let pane_rects = self.compute_visible_pane_rects(panes_area, true);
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
                let role_tag = if pane_id == PRIMARY_PANE_ID {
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

            let pane_block: Block<'static> =
                theme.panel_block(label, is_focused, theme.fg_focus_pane);
            let inner = pane_block.inner(area);

            if pane_id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let a11y_cfg = self.config.accessibility.clone();
                let canvas = self.active_flow_canvas_mut();
                canvas.tick_with_reduced_motion(a11y_cfg.reduces_motion());
                let canvas_lines =
                    crate::flow_canvas::render_canvas_with_a11y(canvas, inner, &a11y_cfg);
                f.render_widget(Paragraph::new(canvas_lines).block(pane_block), area);
                continue;
            }

            if pane_id == PRIMARY_PANE_ID
                && self.is_explorer_toolbar_visible()
                && inner.height >= 4
                && inner.width >= 10
            {
                let (bar_lines, bar_height) =
                    self.build_explorer_toolbar_lines(inner.width, inner.height);
                let toolbar_rect = Rect::new(inner.x, inner.y, inner.width, bar_height);
                let editor_rect = Rect::new(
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
                        focused_cursor =
                            cursor_position_in_area(editor_rect, col as usize, row as usize, 0);
                    }
                } else {
                    f.render_widget(Paragraph::new("Initializing terminal..."), editor_rect);
                }
                continue;
            }

            if let Some(session) = self.panes.get_mut(&pane_id) {
                let _ = session.resize(inner.height, inner.width);
                let lines = render_screen_lines(session.terminal.screen());
                f.render_widget(Paragraph::new(lines).block(pane_block), area);
                if is_focused && !popups_active && !session.terminal.screen().hide_cursor() {
                    let (row, col) = session.terminal.screen().cursor_position();
                    focused_cursor = cursor_position_in_area(inner, col as usize, row as usize, 0);
                }
            } else {
                f.render_widget(
                    Paragraph::new("Initializing terminal...").block(pane_block),
                    area,
                );
            }
        }

        focused_cursor
    }
}
