use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::layout::collect_leaf_ids;
use crate::swap_file::process_swap_files;
use super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub fn command_exists(cmd: &str) -> bool {
        if cmd.is_empty() {
            return false;
        }
        if cmd.contains('/') {
            return Path::new(cmd).is_file();
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in path_var.split(':') {
                let p = Path::new(dir).join(cmd);
                if p.is_file() {
                    return true;
                }
            }
        }
        false
    }

    pub fn editor_command_name() -> &'static str {
        if Self::command_exists("vim") {
            "vim"
        } else if Self::command_exists("vi") {
            "vi"
        } else if Self::command_exists("nvim") {
            "nvim"
        } else {
            "vi"
        }
    }

    pub fn is_session_editor(session: &crate::session::PaneSession) -> bool {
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
        if contents.contains("VIM - Vi IMproved")
            || contents.contains("NVIM v")
            || contents.contains("Nvim is open source")
        {
            return true;
        }

        false
    }

    pub fn is_editor_insert_mode(session: &crate::session::PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 {
            return false;
        }

        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(2);
        for r in check_start..rows {
            let mut line = String::new();
            for c in 0..cols {
                if let Some(cell) = screen.cell(r as u16, c as u16) {
                    line.push_str(&cell.contents());
                }
            }
            if line.to_uppercase().contains("-- INSERT") {
                return true;
            }
        }

        false
    }

    pub fn desired_cursor_style(&self) -> Option<crossterm::cursor::SetCursorStyle> {
        if self.focused == PRIMARY_PANE_ID.to_string() {
            if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
                if Self::is_editor_insert_mode(session) {
                    return Some(crossterm::cursor::SetCursorStyle::BlinkingBar);
                } else {
                    return Some(crossterm::cursor::SetCursorStyle::SteadyBlock);
                }
            }
        }
        if self.focused.parse::<u32>().is_ok() {
            return Some(crossterm::cursor::SetCursorStyle::SteadyBlock);
        }
        None
    }

    pub fn is_editor_normal_mode(session: &crate::session::PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 {
            return false;
        }

        // If cursor is on the bottom command/message line, we might be in command mode
        if session.cursor_y >= rows.saturating_sub(1) {
            return false;
        }

        let screen = session.terminal.screen();

        // Check the bottom 2 rows for mode indicators
        let check_start = rows.saturating_sub(2);
        for r in check_start..rows {
            let mut line = String::new();
            for c in 0..cols {
                if let Some(cell) = screen.cell(r as u16, c as u16) {
                    line.push_str(&cell.contents());
                }
            }
            let upper = line.to_uppercase();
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

    pub fn is_editor_on_last_line(session: &crate::session::PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows < 2 || cols == 0 {
            return false;
        }

        let cursor_y = session.cursor_y;
        let screen = session.terminal.screen();

        let get_row = |r: usize| -> String {
            let mut s = String::new();
            for c in 0..cols {
                if let Some(cell) = screen.cell(r as u16, c as u16) {
                    s.push_str(&cell.contents());
                }
            }
            s
        };

        // 1. If row directly below cursor starts with '~', cursor is on the last line of buffer.
        if cursor_y + 1 < rows {
            let next_line = get_row(cursor_y + 1);
            if next_line.trim_start().starts_with('~') {
                return true;
            }
        }

        // Helper to check for bottom-of-file indicators in status lines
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

        let last_row = get_row(rows - 1);
        let second_last_row = if rows >= 2 { get_row(rows - 2) } else { String::new() };

        // 2. If cursor is at the bottom-most text rows (rows - 2 or rows - 3) and statusline indicates Bot or All
        if cursor_y >= rows.saturating_sub(3) && (is_bot_line(&last_row) || is_bot_line(&second_last_row)) {
            return true;
        }

        // 3. If line directly below cursor is the statusline/ruler containing Bot/All
        if cursor_y + 1 < rows && is_bot_line(&get_row(cursor_y + 1)) {
            return true;
        }

        false
    }

    pub fn is_editor_at_line_start(session: &crate::session::PaneSession) -> bool {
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
                let ch_str = cell.contents();
                for ch in ch_str.chars() {
                    if !ch.is_whitespace() && !ch.is_ascii_digit() {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub fn ensure_editor_running(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        let is_alive = if let Some(session) = self.panes.get_mut(&target_pane) {
            session.is_alive()
        } else {
            false
        };

        if !is_alive {
            let env_map = crate::config::ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            let editor_cmd = Self::editor_command_name();
            let cmd = if let Some(ref path) = self.active_file {
                let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
                let path_str = if rel_path.as_os_str().is_empty() {
                    path.to_string_lossy().to_string()
                } else {
                    rel_path.to_string_lossy().to_string()
                };
                format!("{} {}", editor_cmd, path_str.replace(' ', "\\ "))
            } else {
                editor_cmd.to_string()
            };
            let (rows, cols) = if let Some(old_session) = self.panes.get(&target_pane) {
                (old_session.current_rows, old_session.current_cols)
            } else {
                (crate::session::DEFAULT_ROWS, crate::session::DEFAULT_COLS)
            };
            if let Ok(mut new_session) = crate::session::PaneSession::new(
                target_pane,
                &cmd,
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                let _ = new_session.resize(rows, cols);
                self.panes.insert(target_pane, new_session);
            }
            self.editing_file_override = Some(true);
            return;
        }

        if let Some(session) = self.panes.get_mut(&target_pane) {
            if !Self::is_session_editor(session) {
                let editor_cmd = Self::editor_command_name();
                let cmd = if let Some(ref path) = self.active_file {
                    let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
                    let path_str = if rel_path.as_os_str().is_empty() {
                        path.to_string_lossy().to_string()
                    } else {
                        rel_path.to_string_lossy().to_string()
                    };
                    format!("\x03\x15{} {}\r", editor_cmd, path_str.replace(' ', "\\ "))
                } else {
                    format!("\x03\x15{}\r", editor_cmd)
                };
                let _ = session.write_bytes(cmd.as_bytes());
                self.editing_file_override = Some(true);
            }
        }
    }

    pub fn is_session_buffer_modified(session: &crate::session::PaneSession) -> bool {
        let (rows, cols) = session.terminal.screen().size();
        let screen = session.terminal.screen();
        // Check statusline and message rows for [+] or [Modified]
        let check_start = rows.saturating_sub(3);
        for r in check_start..rows {
            let mut line = String::new();
            for c in 0..cols {
                if let Some(cell) = screen.cell(r, c) {
                    line.push_str(&cell.contents());
                }
            }
            if line.contains("[+]") || line.contains("[Modified]") {
                return true;
            }
        }
        false
    }

    pub fn is_active_file_modified(&self) -> bool {
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            Self::is_session_buffer_modified(session)
        } else {
            false
        }
    }

    pub fn try_reload_active_file(&mut self) -> bool {
        if self.active_file.is_none() {
            self.pending_editor_reload = false;
            return false;
        }

        if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
            if !session.is_alive() || !Self::is_session_editor(session) {
                return false;
            }

            // If the buffer has unsaved changes inside Vim, protect user work
            if Self::is_session_buffer_modified(session) {
                self.pending_editor_reload = false;
                return false;
            }

            // If user is currently in insert mode or on the bottom command line, defer
            if !Self::is_editor_normal_mode(session) {
                self.pending_editor_reload = true;
                return false;
            }

            // Vim is in normal mode and buffer is unmodified: reload silently from disk
            let _ = session.write_bytes(b"\x1b:silent! checktime\r");
            self.pending_editor_reload = false;
            return true;
        }

        false
    }

    pub fn on_focus_editor(&mut self) {
        self.ensure_editor_running();
        let file_changed = self.pending_editor_reload || self.file_watcher.check_and_update();
        if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
            if Self::is_session_editor(session) {
                let _ = session.write_bytes(b"\x1b:setlocal swapfile\r");
                if Self::is_editor_normal_mode(session) && !Self::is_session_buffer_modified(session) {
                    if file_changed {
                        let _ = session.write_bytes(b"\x1b:silent! checktime\r");
                    }
                }
            }
        }
        if file_changed {
            self.pending_editor_reload = false;
        }
    }

    pub fn open_file_in_editor(&mut self, path: &Path, line: Option<usize>) {
        self.open_file_in_editor_with_focus(path, line, true);
    }

    pub fn open_file_in_editor_with_focus(
        &mut self,
        path: &Path,
        _line: Option<usize>,
        focus: bool,
    ) {
        process_swap_files(path, &self.config.explorer.swap_file_action, &self.cwd);
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        let path_str = if rel_path.as_os_str().is_empty() {
            path.to_string_lossy().to_string()
        } else {
            rel_path.to_string_lossy().to_string()
        };
        let escaped_path = path_str.replace(' ', "\\ ");

        let already_active = self.active_file.as_deref() == Some(path);
        let prev_file_modified = self.is_active_file_modified();
        let prev_file = self.active_file.clone();

        let is_alive = if let Some(session) = self.panes.get_mut(&target_pane) {
            session.is_alive()
        } else {
            false
        };

        if !is_alive {
            let env_map = crate::config::ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            let editor_cmd = Self::editor_command_name();
            let cmd = if focus {
                format!("{} {}", editor_cmd, escaped_path)
            } else {
                format!("{} -n {}", editor_cmd, escaped_path)
            };
            let (rows, cols) = if let Some(old_session) = self.panes.get(&target_pane) {
                (old_session.current_rows, old_session.current_cols)
            } else {
                (crate::session::DEFAULT_ROWS, crate::session::DEFAULT_COLS)
            };
            if let Ok(mut new_session) = crate::session::PaneSession::new(
                target_pane,
                &cmd,
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                let _ = new_session.resize(rows, cols);
                self.panes.insert(target_pane, new_session);
            }
        } else if let Some(session) = self.panes.get_mut(&target_pane) {
            let is_editor = Self::is_session_editor(session);

            if is_editor {
                if !already_active || focus {
                    let cmd = if focus {
                        format!("\x1b:set autoread\r:edit! {}\r", escaped_path)
                    } else {
                        format!("\x1b:set autoread\r:noswapfile edit! {}\r", escaped_path)
                    };
                    let _ = session.write_bytes(cmd.as_bytes());
                }
            } else {
                let editor_cmd = Self::editor_command_name();
                let cmd = format!("\x03\x15{} {}\r", editor_cmd, escaped_path);
                let _ = session.write_bytes(cmd.as_bytes());
            }
        }

        // If the previously active file had no unsaved changes, clean up any swap files left behind for it
        if let Some(ref prev) = prev_file {
            if prev != path && !prev_file_modified {
                process_swap_files(prev, &self.config.explorer.swap_file_action, &self.cwd);
            }
        }

        // Clean up any blank/stale swap files in directory and cwd
        if let Some(parent) = path.parent() {
            crate::swap_file::clean_blank_swap_files(parent, self.active_file.as_deref(), self.is_active_file_modified());
        }
        crate::swap_file::clean_blank_swap_files(&self.cwd, self.active_file.as_deref(), self.is_active_file_modified());

        self.active_file = Some(path.to_path_buf());
        self.sidebar_host.notify_active_file(Some(path));
        self.file_watcher.watch_file(path);
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        if focus {
            self.focused = target_pane.to_string();
        }
    }

    pub fn new_file_in_editor(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = "\x1b:tabnew\r";
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.active_file = Some(PathBuf::from("Untitled"));
        self.sidebar_host.notify_active_file(self.active_file.as_deref());
        self.file_watcher.unwatch();
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn save_file_in_editor(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = "\x1b:w ";
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.focused = target_pane.to_string();
    }

    pub fn save_file_as_in_editor(&mut self, path: &Path) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = format!("\x1b:w {}\r", path.display());
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.active_file = Some(path.to_path_buf());
        self.sidebar_host.notify_active_file(Some(path));
        self.file_watcher.watch_file(path);
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn is_editing_file(&self) -> bool {
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            if !session.is_alive_ref() {
                return false;
            }
        }
        if let Some(override_val) = self.editing_file_override {
            return override_val;
        }
        if self.active_file.is_some() {
            return true;
        }
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            let contents = session.terminal.screen().contents();
            let trimmed = contents.trim();
            if trimmed.is_empty() {
                return false;
            }
            let is_welcome_screen = (contents.contains("VIM - Vi IMproved")
                && contents.contains("Bram Moolenaar"))
                || contents.contains("NVIM v")
                || contents.contains("Nvim is open source")
                || contents.lines().all(|l| {
                    let s = l.trim();
                    s.is_empty() || s == "~"
                });
            if !is_welcome_screen {
                return true;
            }
        }
        false
    }

    pub fn is_pane_editing_file(&self, pane_id: u32) -> bool {
        if let Some(session) = self.panes.get(&pane_id) {
            if !session.is_alive_ref() {
                return false;
            }
        }
        if pane_id == PRIMARY_PANE_ID {
            self.is_editing_file()
        } else if pane_id == SECONDARY_PANE_ID {
            self.is_terminal_editing_file()
        } else if let Some(session) = self.panes.get(&pane_id) {
            if let Some(pid) = session.child.process_id() {
                Self::has_child_editor_process(pid)
            } else {
                false
            }
        } else {
            false
        }
    }

    pub fn set_editing_file(&mut self, is_editing: bool) {
        self.editing_file_override = Some(is_editing);
        if is_editing {
            if self.active_file.is_none() {
                self.active_file = Some(PathBuf::from("Untitled"));
                self.file_watcher.unwatch();
                self.pending_editor_reload = false;
            }
        } else {
            self.active_file = None;
            self.file_watcher.unwatch();
            self.pending_editor_reload = false;
        }
        self.sidebar_host.notify_active_file(self.active_file.as_deref());
    }

    pub fn is_terminal_editing_file(&self) -> bool {
        if let Some(override_val) = self.terminal_editing_override {
            return override_val;
        }
        if self.terminal_editing_file {
            return true;
        }
        if let Some(session) = self.panes.get(&SECONDARY_PANE_ID) {
            if let Some(pid) = session.child.process_id() {
                if Self::has_child_editor_process(pid) {
                    return true;
                }
            }
        }
        false
    }

    pub fn set_terminal_editing_file(&mut self, is_editing: bool) {
        self.terminal_editing_override = Some(is_editing);
        self.terminal_editing_file = is_editing;
    }

    #[cfg(target_os = "linux")]
    fn has_child_editor_process(pid: u32) -> bool {
        let children_path = format!("/proc/{}/task/{}/children", pid, pid);
        if let Ok(content) = fs::read_to_string(&children_path) {
            let child_pids: Vec<u32> = content
                .split_whitespace()
                .filter_map(|s| s.parse::<u32>().ok())
                .collect();
            for cpid in child_pids {
                let comm_path = format!("/proc/{}/comm", cpid);
                if let Ok(comm) = fs::read_to_string(&comm_path) {
                    let comm_clean = comm.trim().to_lowercase();
                    if matches!(
                        comm_clean.as_str(),
                        "vim"
                            | "vi"
                            | "nvim"
                            | "nano"
                            | "pico"
                            | "emacs"
                            | "helix"
                            | "hx"
                            | "micro"
                            | "ed"
                            | "less"
                            | "more"
                    ) {
                        return true;
                    }
                }
                if Self::has_child_editor_process(cpid) {
                    return true;
                }
            }
        }
        false
    }

    #[cfg(not(target_os = "linux"))]
    fn has_child_editor_process(_pid: u32) -> bool {
        false
    }
}

