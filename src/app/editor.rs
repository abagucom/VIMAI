use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::layout::collect_leaf_ids;
use crate::swap_file::process_swap_files;
use super::types::{PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub fn open_file_in_editor(&mut self, path: &Path, _line: Option<usize>) {
        process_swap_files(path, &self.config.explorer.swap_file_action, &self.cwd);
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        let target_pane = Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id());

        if let Some(session) = self.panes.get_mut(&target_pane) {
            let cmd = format!(":e {}\r", path.display());
            let _ = session.write_bytes(cmd.as_bytes());
        }
        self.active_file = Some(path.to_path_buf());
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();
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

