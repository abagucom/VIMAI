use std::{fs, path::Path, process::Command};

/// Terminates any stale `vimai` process recorded in `temp/vimai.pid` and writes the current PID.
pub fn kill_existing_vimai_instances(cwd: &Path) {
    let pid_file = cwd.join("temp").join("vimai.pid");
    if pid_file.exists() {
        if let Ok(content) = fs::read_to_string(&pid_file) {
            if let Ok(old_pid) = content.trim().parse::<i32>() {
                let current_pid = std::process::id() as i32;
                if old_pid != current_pid && Path::new(&format!("/proc/{}", old_pid)).exists() {
                    let _ = Command::new("kill")
                        .args(["-9", &old_pid.to_string()])
                        .output();
                }
            }
        }
    }

    let _ = fs::create_dir_all(cwd.join("temp"));
    let _ = fs::write(&pid_file, std::process::id().to_string());
}

/// Deletes `temp/vimai.pid` on clean exit if it exists.
pub fn remove_pid_file(cwd: &Path) {
    let pid_file = cwd.join("temp").join("vimai.pid");
    if pid_file.exists() {
        let _ = fs::remove_file(pid_file);
    }
}
