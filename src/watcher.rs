use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug)]
pub struct FileWatcher {
    #[cfg(target_os = "linux")]
    inotify_fd: Option<libc::c_int>,
    #[cfg(target_os = "linux")]
    file_wd: Option<libc::c_int>,
    #[cfg(target_os = "linux")]
    dir_wd: Option<libc::c_int>,

    pub watched_file: Option<PathBuf>,
    pub last_mtime: Option<SystemTime>,
    pub last_size: u64,
}

impl Default for FileWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FileWatcher {
    pub fn new() -> Self {
        #[cfg(target_os = "linux")]
        let inotify_fd = {
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            if fd >= 0 {
                Some(fd)
            } else {
                None
            }
        };

        Self {
            #[cfg(target_os = "linux")]
            inotify_fd,
            #[cfg(target_os = "linux")]
            file_wd: None,
            #[cfg(target_os = "linux")]
            dir_wd: None,

            watched_file: None,
            last_mtime: None,
            last_size: 0,
        }
    }

    pub fn watch_file(&mut self, path: &Path) {
        let abs_path = if path.is_absolute() {
            path.to_path_buf()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(path)
        } else {
            path.to_path_buf()
        };

        // If already watching this exact path, keep watches intact but refresh metadata
        if self.watched_file.as_deref() == Some(&abs_path) {
            self.refresh_metadata();
            return;
        }

        self.unwatch();

        self.watched_file = Some(abs_path.clone());
        self.refresh_metadata();

        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd {
            if abs_path.exists() {
                if let Some(c_path) = Self::path_to_cstring(&abs_path) {
                    let mask = libc::IN_MODIFY
                        | libc::IN_CLOSE_WRITE
                        | libc::IN_ATTRIB
                        | libc::IN_MOVE_SELF
                        | libc::IN_DELETE_SELF;
                    let wd = unsafe { libc::inotify_add_watch(fd, c_path.as_ptr(), mask) };
                    if wd >= 0 {
                        self.file_wd = Some(wd);
                    }
                }
            }

            if let Some(parent) = abs_path.parent() {
                if let Some(c_parent) = Self::path_to_cstring(parent) {
                    let mask = libc::IN_MODIFY
                        | libc::IN_CLOSE_WRITE
                        | libc::IN_MOVED_TO
                        | libc::IN_CREATE
                        | libc::IN_ATTRIB;
                    let wd = unsafe { libc::inotify_add_watch(fd, c_parent.as_ptr(), mask) };
                    if wd >= 0 {
                        self.dir_wd = Some(wd);
                    }
                }
            }
        }
    }

    pub fn unwatch(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd {
            if let Some(wd) = self.file_wd.take() {
                unsafe {
                    libc::inotify_rm_watch(fd, wd);
                }
            }
            if let Some(wd) = self.dir_wd.take() {
                unsafe {
                    libc::inotify_rm_watch(fd, wd);
                }
            }
        }
        self.watched_file = None;
        self.last_mtime = None;
        self.last_size = 0;
    }

    pub fn refresh_metadata(&mut self) {
        if let Some(ref path) = self.watched_file {
            self.last_mtime = fs::metadata(path).and_then(|m| m.modified()).ok();
            self.last_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        }
    }

    /// Check if metadata on disk has changed compared to last known mtime/size.
    /// If changed, updates last_mtime/last_size and returns true.
    pub fn check_and_update(&mut self) -> bool {
        let path = match &self.watched_file {
            Some(p) => p.clone(),
            None => return false,
        };

        let cur_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let cur_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

        if cur_mtime != self.last_mtime || cur_size != self.last_size {
            self.last_mtime = cur_mtime;
            self.last_size = cur_size;
            true
        } else {
            false
        }
    }

    /// Polls for filesystem events. Non-blocking.
    /// Returns true if an event occurred that modified the watched file.
    pub fn poll_file_changed(&mut self) -> bool {
        let watched_file = match &self.watched_file {
            Some(p) => p.clone(),
            None => return false,
        };

        #[cfg(target_os = "linux")]
        {
            if let Some(fd) = self.inotify_fd {
                let mut buf = [0u8; 4096];
                let n = unsafe {
                    libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len())
                };

                if n > 0 {
                    // Drain any remaining events in queue
                    while unsafe {
                        libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len())
                    } > 0 {}

                    // Re-arm file watch if needed (e.g. after atomic move/replace)
                    if self.file_wd.is_none() || watched_file.exists() {
                        if let Some(c_path) = Self::path_to_cstring(&watched_file) {
                            let mask = libc::IN_MODIFY
                                | libc::IN_CLOSE_WRITE
                                | libc::IN_ATTRIB
                                | libc::IN_MOVE_SELF
                                | libc::IN_DELETE_SELF;
                            let wd = unsafe { libc::inotify_add_watch(fd, c_path.as_ptr(), mask) };
                            if wd >= 0 {
                                self.file_wd = Some(wd);
                            }
                        }
                    }

                    return self.check_and_update();
                }

                return false;
            }
        }

        // Fallback for non-Linux platforms
        self.check_and_update()
    }

    fn path_to_cstring(path: &Path) -> Option<CString> {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            CString::new(path.as_os_str().as_bytes()).ok()
        }
        #[cfg(not(unix))]
        {
            CString::new(path.to_str()?).ok()
        }
    }
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        self.unwatch();
        #[cfg(target_os = "linux")]
        if let Some(fd) = self.inotify_fd.take() {
            unsafe {
                libc::close(fd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn file_watcher_detects_in_place_write() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.txt");
        fs::write(&file_path, "version 1").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);

        assert!(!watcher.poll_file_changed());

        // Modify file
        fs::write(&file_path, "version 2 with more content").unwrap();

        // Inotify should report changed
        assert!(watcher.poll_file_changed());

        // Subsequent poll with no writes should return false
        assert!(!watcher.poll_file_changed());
    }

    #[test]
    fn file_watcher_detects_atomic_rename() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("atomic.txt");
        let tmp_path = dir.path().join("atomic.txt.tmp");
        fs::write(&file_path, "initial").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);

        assert!(!watcher.poll_file_changed());

        // Atomic write via temp file rename
        fs::write(&tmp_path, "updated content through rename").unwrap();
        fs::rename(&tmp_path, &file_path).unwrap();

        assert!(watcher.poll_file_changed());
        assert!(!watcher.poll_file_changed());
    }

    #[test]
    fn file_watcher_unwatch_stops_notifications() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("unwatch.txt");
        fs::write(&file_path, "initial").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);
        watcher.unwatch();

        fs::write(&file_path, "updated").unwrap();
        assert!(!watcher.poll_file_changed());
    }
}
