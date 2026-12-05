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

    pub fn vimdiff_command_name() -> &'static str {
        if Self::command_exists("vimdiff") {
            "vimdiff"
        } else if Self::command_exists("nvim") {
            "nvim -d"
        } else if Self::command_exists("vim") {
            "vim -d"
        } else {
            "vimdiff"
        }
    }

    fn relative_or_full_path(&self, path: &Path) -> String {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        if rel_path.as_os_str().is_empty() {
            path.to_string_lossy().to_string()
        } else {
            rel_path.to_string_lossy().to_string()
        }
    }

    fn format_vim_path(&self, path: &Path) -> String {
        self.relative_or_full_path(path).replace(' ', "\\ ")
    }

    fn format_shell_path(&self, path: &Path) -> String {
        shell_words::quote(&self.relative_or_full_path(path)).into_owned()
    }

    fn build_vimdiff_compare_launch_command(&self, paths: &[PathBuf]) -> String {
        let vimdiff_bin = Self::vimdiff_command_name();
        let args: Vec<String> = paths.iter().map(|p| self.format_shell_path(p)).collect();
        format!("{} {}", vimdiff_bin, args.join(" "))
    }

    fn build_vimdiff_compare_ex_command(&self, paths: &[PathBuf]) -> String {
        let mut cmd = format!(
            "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r",
            self.format_vim_path(&paths[0])
        );
        for p in &paths[1..] {
            cmd.push_str(&format!(
                ":rightbelow vert diffsplit {}\r",
                self.format_vim_path(p)
            ));
        }
        cmd.push_str(":wincmd t\r");
        cmd
    }

    /// Checks if a file exists in git HEAD and has modifications compared to HEAD.
    pub fn is_file_changed(&self, path: &Path) -> bool {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        let rel_str = rel_path.to_string_lossy();
        if rel_str.is_empty() {
            return false;
        }

        // Fast check: verify file exists in git HEAD
        let in_head = std::process::Command::new("git")
            .args(["cat-file", "-e", &format!("HEAD:{}", rel_str)])
            .current_dir(&self.cwd)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if !in_head {
            return false;
        }

        // Check if working tree has differences against HEAD
        let diff_exit = std::process::Command::new("git")
            .args(["diff", "--quiet", "HEAD", "--"])
            .arg(rel_path)
            .current_dir(&self.cwd)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.code())
            .unwrap_or(None);

        diff_exit == Some(1)
    }

    /// Extracts the original unmodified version of the file from git HEAD,
    /// writes it to a temporary file, and returns the path to that temporary file.
    pub fn get_original_file_for_diff(&self, path: &Path) -> Option<PathBuf> {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        let rel_str = rel_path.to_string_lossy();
        let show_spec = format!("HEAD:{}", rel_str);

        let output = std::process::Command::new("git")
            .args(["show", &show_spec])
            .current_dir(&self.cwd)
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let temp_filename = if ext.is_empty() {
            format!("HEAD_{}", file_stem)
        } else {
            format!("HEAD_{}.{}", file_stem, ext)
        };

        let temp_dir = std::env::temp_dir().join("vimai_diff");
        let _ = std::fs::create_dir_all(&temp_dir);
        let temp_path = temp_dir.join(temp_filename);

        if std::fs::write(&temp_path, &output.stdout).is_ok() {
            Some(temp_path)
        } else {
            None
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

        let is_changed = if let Some(ref p) = self.active_file {
            self.is_file_changed(p)
        } else {
            false
        };
        let orig_diff_file = if is_changed {
            self.active_file.as_deref().and_then(|p| self.get_original_file_for_diff(p))
        } else {
            None
        };

        let restart_cmd = if self.comparing_files.len() >= 2 {
            self.build_vimdiff_compare_launch_command(&self.comparing_files)
        } else if let Some(ref path) = self.active_file {
            let escaped_path = self.format_vim_path(path);
            if let Some(ref orig_path) = orig_diff_file {
                let orig_escaped = orig_path.to_string_lossy().replace(' ', "\\ ");
                let vimdiff_bin = Self::vimdiff_command_name();
                format!(
                    "{} -c \"wincmd h | setlocal readonly buftype=nowrite | wincmd l\" {} {}",
                    vimdiff_bin, orig_escaped, escaped_path
                )
            } else {
                format!("{} {}", Self::editor_command_name(), escaped_path)
            }
        } else {
            Self::editor_command_name().to_string()
        };

        if !is_alive {
            let env_map = crate::config::ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            let (rows, cols) = if let Some(old_session) = self.panes.get(&target_pane) {
                (old_session.current_rows, old_session.current_cols)
            } else {
                (crate::session::DEFAULT_ROWS, crate::session::DEFAULT_COLS)
            };
            if let Ok(mut new_session) = crate::session::PaneSession::new(
                target_pane,
                &restart_cmd,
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
                let cmd = format!("\x03\x15{}\r", restart_cmd);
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
        let active_path = match self.active_file {
            Some(ref p) => p.clone(),
            None => {
                self.pending_editor_reload = false;
                return false;
            }
        };

        let is_changed = self.is_file_changed(&active_path);
        let orig_diff_file = if is_changed {
            self.get_original_file_for_diff(&active_path)
        } else {
            None
        };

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

            // When comparing multiple files, reload via checktime without collapsing diff splits
            if !self.comparing_files.is_empty() {
                let _ = session.write_bytes(b"\x1b:silent! checktime\r");
                self.pending_editor_reload = false;
                return true;
            }

            // If file is changed compared to git HEAD, update or switch to vimdiff side by side
            if let Some(ref orig_path) = orig_diff_file {
                let rel_path = active_path.strip_prefix(&self.cwd).unwrap_or(&active_path);
                let escaped_path = rel_path.to_string_lossy().replace(' ', "\\ ");
                let orig_escaped = orig_path.to_string_lossy().replace(' ', "\\ ");
                let cmd = format!(
                    "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r:vert diffsplit {}\r:wincmd h\r:setlocal readonly buftype=nowrite\r:wincmd l\r",
                    escaped_path, orig_escaped
                );
                let _ = session.write_bytes(cmd.as_bytes());
                self.pending_editor_reload = false;
                return true;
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
                        let _ = self.try_reload_active_file();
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

        let is_changed = self.is_file_changed(path);
        let orig_diff_file = if is_changed {
            self.get_original_file_for_diff(path)
        } else {
            None
        };

        if !is_alive {
            let env_map = crate::config::ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            let editor_cmd = Self::editor_command_name();
            let cmd = if let Some(ref orig_path) = orig_diff_file {
                let orig_escaped = orig_path.to_string_lossy().replace(' ', "\\ ");
                let vimdiff_bin = Self::vimdiff_command_name();
                format!(
                    "{} -c \"wincmd h | setlocal readonly buftype=nowrite | wincmd l\" {} {}",
                    vimdiff_bin, orig_escaped, escaped_path
                )
            } else if focus {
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
                    let cmd = if let Some(ref orig_path) = orig_diff_file {
                        let orig_escaped = orig_path.to_string_lossy().replace(' ', "\\ ");
                        format!(
                            "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r:vert diffsplit {}\r:wincmd h\r:setlocal readonly buftype=nowrite\r:wincmd l\r",
                            escaped_path, orig_escaped
                        )
                    } else if focus {
                        format!("\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r", escaped_path)
                    } else {
                        format!("\x1b:set autoread\r:silent! only\r:diffoff!\r:noswapfile edit! {}\r", escaped_path)
                    };
                    let _ = session.write_bytes(cmd.as_bytes());
                }
            } else {
                let editor_cmd = if let Some(ref orig_path) = orig_diff_file {
                    let orig_escaped = orig_path.to_string_lossy().replace(' ', "\\ ");
                    let vimdiff_bin = Self::vimdiff_command_name();
                    format!(
                        "{} -c \"wincmd h | setlocal readonly buftype=nowrite | wincmd l\" {} {}",
                        vimdiff_bin, orig_escaped, escaped_path
                    )
                } else {
                    let ed = Self::editor_command_name();
                    format!("{} {}", ed, escaped_path)
                };
                let cmd = format!("\x03\x15{}\r", editor_cmd);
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

        self.comparing_files.clear();
        self.active_file = Some(path.to_path_buf());
        self.sidebar_host.notify_active_file(Some(path));
        self.file_watcher.watch_file(path);
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        if focus {
            self.focused = target_pane.to_string();
        }
    }

    /// Opens two or more selected files side-by-side in `vimdiff` (or `nvim -d` / `vim -d`) in the primary editor pane.
    pub fn compare_files_in_editor(&mut self, paths: &[PathBuf]) {
        if paths.len() < 2 {
            let msg = "Select at least 2 files to compare (Space to select)".to_string();
            self.announce_polite(&msg);
            self.status_message = Some(msg);
            return;
        }

        self.close_flow_canvas();
        for p in paths {
            process_swap_files(p, &self.config.explorer.swap_file_action, &self.cwd);
        }

        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        let is_alive = if let Some(session) = self.panes.get_mut(&target_pane) {
            session.is_alive()
        } else {
            false
        };

        let launch_cmd = self.build_vimdiff_compare_launch_command(paths);
        let ex_cmd = self.build_vimdiff_compare_ex_command(paths);
        if !is_alive {
            let env_map = crate::config::ConfigManager::load_env_bindings(&self.cwd);
            let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
            let (rows, cols) = if let Some(old_session) = self.panes.get(&target_pane) {
                (old_session.current_rows, old_session.current_cols)
            } else {
                (crate::session::DEFAULT_ROWS, crate::session::DEFAULT_COLS)
            };
            if let Ok(mut new_session) = crate::session::PaneSession::new(
                target_pane,
                &launch_cmd,
                &self.cwd,
                &env_vec,
                self.session_manager.output_tx.clone(),
            ) {
                let _ = new_session.resize(rows, cols);
                self.panes.insert(target_pane, new_session);
            }
        } else if let Some(session) = self.panes.get_mut(&target_pane) {
            if Self::is_session_editor(session) {
                let _ = session.write_bytes(ex_cmd.as_bytes());
            } else {
                let cmd = format!("\x03\x15{}\r", launch_cmd);
                let _ = session.write_bytes(cmd.as_bytes());
            }
        }

        self.comparing_files = paths.to_vec();
        self.active_file = Some(paths[0].clone());
        self.sidebar_host.notify_active_file(Some(&paths[0]));
        self.file_watcher.watch_file(&paths[0]);
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();

        let names: Vec<String> = paths
            .iter()
            .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
            .collect();
        let msg = format!(
            "Comparing with {}: {}",
            Self::vimdiff_command_name(),
            names.join(" <-> ")
        );
        self.announce_polite(&msg);
        self.status_message = Some(msg);
    }

    pub fn new_file_in_editor(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = "\x1b:tabnew\r";
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.comparing_files.clear();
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
        self.comparing_files.clear();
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
            self.comparing_files.clear();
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
                            | "vimdiff"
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

