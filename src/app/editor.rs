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

    pub fn ensure_editor_running(&mut self) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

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

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let is_editor = Self::is_session_editor(session);

            if is_editor {
                if !already_active || focus {
                    let cmd = format!("\x1b:set hidden\r\x1b:e! {}\r", escaped_path);
                    let _ = session.write_bytes(cmd.as_bytes());
                }
            } else {
                let editor_cmd = Self::editor_command_name();
                let cmd = format!("\x03\x15{} {}\r", editor_cmd, escaped_path);
                let _ = session.write_bytes(cmd.as_bytes());
            }
        }

        self.active_file = Some(path.to_path_buf());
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
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
    }

    pub fn is_editing_file(&self) -> bool {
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
            }
        } else {
            self.active_file = None;
        }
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

