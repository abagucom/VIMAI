use anyhow::Result;
use crossterm::{
    cursor::{Hide, SetCursorStyle, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, MouseButton, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    env, fs,
    io::{self, stdout},
    path::Path,
    process::Command,
    time::Duration,
};

use vimai::app::{PRIMARY_PANE_ID, VimaiApp};
use vimai::layout::compute_layout_rects;
use vimai::ui::contains_point;

fn kill_existing_vimai_instances(cwd: &Path) {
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

fn remove_pid_file(cwd: &Path) {
    let pid_file = cwd.join("temp").join("vimai.pid");
    if pid_file.exists() {
        let _ = fs::remove_file(pid_file);
    }
}

fn main() -> Result<()> {
    let cwd = env::current_dir()?;

    // Arguments check
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("VIMAI v1.0.0 (Rust)");
        return Ok(());
    }

    kill_existing_vimai_instances(&cwd);

    // Setup git diff.tool
    let _ = Command::new("git")
        .args(["config", "--global", "diff.tool", "vimdiff"])
        .output();

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture, Hide)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let app_res = run_app(&mut terminal, &cwd);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        SetCursorStyle::DefaultUserShape,
        Show
    )?;
    terminal.show_cursor()?;

    remove_pid_file(&cwd);

    if let Err(err) = app_res {
        eprintln!("VIMAI terminated with error: {:?}", err);
    }

    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, cwd: &Path) -> Result<()> {
    let mut app = VimaiApp::new(cwd)?;
    let mut needs_redraw = true;
    let mut last_cursor_style = None;

    loop {
        if app.poll_sessions() {
            needs_redraw = true;
        }

        if needs_redraw {
            terminal.draw(|f| {
                app.render(f);
            })?;
            if let Some(style) = app.desired_cursor_style() {
                if last_cursor_style != Some(style) {
                    let mut out = io::stdout();
                    let _ = execute!(out, style);
                    last_cursor_style = Some(style);
                }
            }
            needs_redraw = false;
        }

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(20))? {
            needs_redraw = true;
            match event::read()? {
                Event::Key(key) => {
                    app.handle_key_event(key.code, key.modifiers);
                }
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let term_size = terminal.size()?;
                        let body_height = VimaiApp::layout_height(term_size.height);
                        let body_area = ratatui::layout::Rect::new(0, 0, term_size.width, body_height);
                        let (icons_area, nav_area, panes_area) = VimaiApp::compute_body_layout(body_area);

                        if contains_point(icons_area, mouse.column, mouse.row) {
                            app.focused = "sidebarNav".to_string();
                            let plugin_idx = (mouse.row.saturating_sub(1) as usize).min(5);
                            let ids = app.sidebar_host.get_all_plugin_ids();
                            if let Some(id) = ids.get(plugin_idx) {
                                app.sidebar_host.activate_view(id);
                            }
                        } else if contains_point(nav_area, mouse.column, mouse.row) {
                            app.focused = "sidebar".to_string();
                            let row_idx = (mouse.row.saturating_sub(1) as usize) + app.sidebar_scroll_offset;
                            let col_idx = mouse.column.saturating_sub(nav_area.x) as usize;
                            if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
                                let cmds = plugin.handle_click_at(row_idx, col_idx, &app.config);
                                for cmd in cmds {
                                    app.apply_sidebar_command(cmd);
                                }
                            }
                        } else if contains_point(panes_area, mouse.column, mouse.row) {
                            let mut pane_rects = Vec::new();
                            compute_layout_rects(
                                &app.layout,
                                panes_area,
                                &mut pane_rects,
                            );
                            for (id, rect) in pane_rects {
                                if contains_point(rect, mouse.column, mouse.row) {
                                    let was_already_focused = app.focused == id.to_string();
                                    app.focused = id.to_string();
                                    if !was_already_focused && id == PRIMARY_PANE_ID {
                                        app.ensure_editor_running();
                                        if let Some(session) = app.panes.get_mut(&PRIMARY_PANE_ID) {
                                            if VimaiApp::is_session_editor(session) {
                                                let _ = session.write_bytes(b"\x1b:setlocal swapfile\r");
                                            }
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    MouseEventKind::ScrollDown if app.focused == "sidebar" => {
                        if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
                            let cmds = plugin.handle_key(
                                KeyCode::Down,
                                event::KeyModifiers::empty(),
                                &app.config,
                            );
                            for cmd in cmds {
                                app.apply_sidebar_command(cmd);
                            }
                        }
                    }
                    MouseEventKind::ScrollUp if app.focused == "sidebar" => {
                        if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
                            let cmds = plugin.handle_key(
                                KeyCode::Up,
                                event::KeyModifiers::empty(),
                                &app.config,
                            );
                            for cmd in cmds {
                                app.apply_sidebar_command(cmd);
                            }
                        }
                    }
                    _ => {}
                },
                Event::Resize(cols, rows) => {
                    let _ = terminal.resize(ratatui::layout::Rect::new(0, 0, cols, rows));
                }
                _ => {}
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    // ──── kill_existing_vimai_instances ──────────────────────────────────────

    #[test]
    fn kill_existing_vimai_instances_creates_pid_file_when_missing() {
        let dir = tempdir().unwrap();
        let pid_file = dir.path().join("temp").join("vimai.pid");

        assert!(!pid_file.exists());
        kill_existing_vimai_instances(dir.path());

        assert!(pid_file.exists(), "pid file should be created");
        let content = fs::read_to_string(&pid_file).unwrap();
        let written_pid: u32 = content.trim().parse().unwrap();
        assert_eq!(written_pid, std::process::id());
    }

    #[test]
    fn kill_existing_vimai_instances_overwrites_existing_pid_file() {
        let dir = tempdir().unwrap();
        let temp_dir = dir.path().join("temp");
        fs::create_dir_all(&temp_dir).unwrap();
        let pid_file = temp_dir.join("vimai.pid");
        // Write a harmless, non-existent PID so kill_existing won't find the proc.
        fs::write(&pid_file, "99999999").unwrap();

        kill_existing_vimai_instances(dir.path());

        // File should now contain the current process PID.
        let content = fs::read_to_string(&pid_file).unwrap();
        let written_pid: u32 = content.trim().parse().unwrap();
        assert_eq!(written_pid, std::process::id());
    }

    #[test]
    fn kill_existing_vimai_instances_called_twice_is_idempotent() {
        let dir = tempdir().unwrap();
        kill_existing_vimai_instances(dir.path());
        kill_existing_vimai_instances(dir.path()); // must not panic
        let pid_file = dir.path().join("temp").join("vimai.pid");
        assert!(pid_file.exists());
    }

    // ──── remove_pid_file ────────────────────────────────────────────────────

    #[test]
    fn remove_pid_file_deletes_existing_file() {
        let dir = tempdir().unwrap();
        let temp_dir = dir.path().join("temp");
        fs::create_dir_all(&temp_dir).unwrap();
        let pid_file = temp_dir.join("vimai.pid");
        fs::write(&pid_file, "12345").unwrap();
        assert!(pid_file.exists());

        remove_pid_file(dir.path());

        assert!(!pid_file.exists(), "pid file should be deleted");
    }

    #[test]
    fn remove_pid_file_does_not_panic_when_file_missing() {
        let dir = tempdir().unwrap();
        // No temp/ dir or pid file – should silently succeed.
        remove_pid_file(dir.path());
    }

    #[test]
    fn kill_then_remove_pid_file_leaves_no_file() {
        let dir = tempdir().unwrap();
        kill_existing_vimai_instances(dir.path());
        remove_pid_file(dir.path());
        let pid_file = dir.path().join("temp").join("vimai.pid");
        assert!(!pid_file.exists());
    }
}
