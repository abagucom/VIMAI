use crate::session::PaneSession;

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};

fn screen_row_text(screen: &vt100::Screen, row: u16, cols: usize) -> String {
    let mut line = String::new();
    for c in 0..cols {
        if let Some(cell) = screen.cell(row, c as u16) {
            line.push_str(&cell.contents());
        }
    }
    line
}

impl VimaiApp {
    pub fn is_session_editor(session: &PaneSession) -> bool {
        if !session.is_alive_ref() {
            return false;
        }

        #[cfg(target_os = "linux")]
        if let Some(pid) = session.child.process_id() {
            if Self::has_child_editor_process(pid) {
                return true;
            }
        }

        let cmd = session.launch_command.to_lowercase();
        if cmd.starts_with("vim") || cmd.starts_with("vi") || cmd.starts_with("nvim") {
            return true;
        }

        let contents = session.terminal.screen().contents();
        contents.contains("VIM - Vi IMproved")
            || contents.contains("NVIM v")
            || contents.contains("Nvim is open source")
    }

    pub fn is_editor_insert_mode(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 {
            return false;
        }

        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(2);
        (check_start..rows)
            .any(|r| screen_row_text(screen, r as u16, cols).to_uppercase().contains("-- INSERT"))
    }

    pub fn desired_cursor_style(&self) -> Option<crossterm::cursor::SetCursorStyle> {
        if self.focused == PRIMARY_PANE_ID.to_string() {
            if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
                return Some(if Self::is_editor_insert_mode(session) {
                    crossterm::cursor::SetCursorStyle::BlinkingBar
                } else {
                    crossterm::cursor::SetCursorStyle::SteadyBlock
                });
            }
        }
        if self.focused.parse::<u32>().is_ok() {
            return Some(crossterm::cursor::SetCursorStyle::SteadyBlock);
        }
        None
    }

    pub fn is_editor_normal_mode(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 || session.cursor_y >= rows.saturating_sub(1) {
            return false;
        }

        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(2);
        for r in check_start..rows {
            let upper = screen_row_text(screen, r as u16, cols).to_uppercase();
            if upper.contains("-- INSERT")
                || upper.contains("-- VISUAL")
                || upper.contains("-- REPLACE")
                || upper.contains("-- SELECT")
                || upper.contains("-- TERMINAL")
                || upper.contains("RECORDING @")
                || upper.contains("PRESS ENTER")
            {
                return false;
            }
        }
        true
    }

    pub fn is_editor_on_last_line(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows < 2 || cols == 0 {
            return false;
        }

        let cursor_y = session.cursor_y;
        let screen = session.terminal.screen();

        if cursor_y + 1 < rows
            && screen_row_text(screen, (cursor_y + 1) as u16, cols)
                .trim_start()
                .starts_with('~')
        {
            return true;
        }

        let is_bot_line = |line: &str| -> bool {
            let t = line.trim();
            t.ends_with("Bot")
                || t.ends_with("All")
                || t.ends_with("100%")
                || line.contains(" Bot ")
                || line.contains(" All ")
                || line.contains(" 100% ")
                || line.contains("Bot")
                || line.contains("All")
        };

        let last_row = screen_row_text(screen, (rows - 1) as u16, cols);
        let second_last_row = screen_row_text(screen, (rows - 2) as u16, cols);
        if cursor_y >= rows.saturating_sub(3)
            && (is_bot_line(&last_row) || is_bot_line(&second_last_row))
        {
            return true;
        }

        cursor_y + 1 < rows && is_bot_line(&screen_row_text(screen, (cursor_y + 1) as u16, cols))
    }

    pub fn is_editor_at_line_start(session: &PaneSession) -> bool {
        if session.cursor_x == 0 {
            return true;
        }
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        let cy = session.cursor_y;
        if cy >= rows || cols == 0 {
            return false;
        }

        let screen = session.terminal.screen();
        for c in 0..session.cursor_x {
            if let Some(cell) = screen.cell(cy as u16, c as u16) {
                for ch in cell.contents().chars() {
                    if !ch.is_whitespace() && !ch.is_ascii_digit() {
                        return false;
                    }
                }
            }
        }
        true
    }
}
