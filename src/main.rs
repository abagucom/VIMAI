use anyhow::Result;
use crossterm::{
    cursor::{Hide, SetCursorStyle, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, MouseButton, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen, SetTitle},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    env, fs,
    io::{self, stdout},
    path::Path,
    process::Command,
    time::Duration,
};

use vimai::app::VimaiApp;
use vimai::flow_canvas::CanvasAction;
use vimai::layout::compute_layout_rects;
use vimai::ui::contains_point;
use vimai::PRIMARY_PANE_ID;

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

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "VIMAI v1.0.0 - AI-Enhanced Terminal Multiplexer & Editor\n\n\
             FLAGS:\n  \
             --accessible, --a11y           Enable accessibility roles & live status region\n  \
             --high-contrast, --hc          Enable WCAG AAA (>= 7:1) high-contrast palette\n  \
             --screen-reader, --sr          Enable screen-reader plain headers & landmarks\n  \
             --reduced-motion, --rm         Pause animated flow pulses\n  \
             --help-accessibility, --a11y-help  Print full accessibility & WCAG guide\n  \
             -v, --version                  Print version\n  \
             -h, --help                     Print this help"
        );
        return Ok(());
    }

    if args.iter().any(|a| a == "--help-accessibility" || a == "--a11y-help") {
        let app = VimaiApp::new(&cwd)?;
        for line in app.build_accessibility_help_lines() {
            println!("{}", line);
        }
        return Ok(());
    }

    kill_existing_vimai_instances(&cwd);

    // Setup git safe.directory
    let _ = Command::new("git")
        .args(["config", "--global", "--add", "safe.directory", "*"])
        .output();

    // Setup git diff.tool
    let _ = Command::new("git")
        .args(["config", "--global", "diff.tool", "vimdiff"])
        .output();

    let initial_branch = vimai::plugins::git::query_current_branch(&cwd);
    let initial_title = if initial_branch.is_empty() {
        "VIMAI".to_string()
    } else {
        format!("VIMAI - {}", initial_branch)
    };

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableMouseCapture,
        Hide,
        SetTitle(&initial_title)
    )?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let app_res = run_app(&mut terminal, &cwd, &args);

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

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    cwd: &Path,
    args: &[String],
) -> Result<()> {
    let mut app = VimaiApp::new(cwd)?;
    if args.iter().any(|a| a == "--accessible" || a == "--a11y") {
        app.config.accessibility.enabled = true;
    }
    if args.iter().any(|a| a == "--high-contrast" || a == "--hc") {
        app.config.accessibility.high_contrast = true;
    }
    if args.iter().any(|a| a == "--screen-reader" || a == "--sr") {
        app.config.accessibility.screen_reader_mode = true;
    }
    if args.iter().any(|a| a == "--reduced-motion" || a == "--rm") {
        app.config.accessibility.reduced_motion = true;
    }
    let mut needs_redraw = true;
    let mut last_cursor_style = None;
    let mut last_title = app.window_title();

    let mut out = io::stdout();
    let _ = execute!(out, SetTitle(&last_title));

    loop {
        if app.poll_sessions() {
            needs_redraw = true;
        }

        let current_title = app.window_title();
        if current_title != last_title {
            let mut out = io::stdout();
            let _ = execute!(out, SetTitle(&current_title));
            last_title = current_title;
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
                Event::Mouse(mouse) => {
                    let modal_open = app.help_visible
                        || app.open_folder_popup.is_visible
                        || app.open_file_popup.is_visible
                        || app.rename_popup.is_visible
                        || app.accessibility_help_popup.is_visible;
                    if modal_open {
                        match mouse.kind {
                            MouseEventKind::ScrollDown => {
                                if app.accessibility_help_popup.is_visible {
                                    app.scroll_accessibility_help(2);
                                } else if app.help_visible {
                                    app.scroll_shortcut_help(2);
                                }
                            }
                            MouseEventKind::ScrollUp => {
                                if app.accessibility_help_popup.is_visible {
                                    app.scroll_accessibility_help(-2);
                                } else if app.help_visible {
                                    app.scroll_shortcut_help(-2);
                                }
                            }
                            _ => {}
                        }
                        continue;
                    }

                    let term_size = terminal.size()?;
                    let body_height = app.effective_body_height(term_size.height);
                    let body_area = ratatui::layout::Rect::new(0, 0, term_size.width, body_height);
                    let (icons_area, nav_area, panes_area) =
                        app.compute_current_body_layout(body_area);

                    let content_width = nav_area.width.saturating_sub(2);
                    let inner_height = nav_area.height.saturating_sub(2) as usize;
                    let max_scroll = app.get_sidebar_max_scroll(content_width, inner_height);
                    let a11y_borders = vimai::ui::UiTheme::from_config(&app.config.accessibility).borders();

                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            if contains_point(icons_area, mouse.column, mouse.row) {
                                let was_icons_focused = app.focused == "sidebarNav" || app.focused == "0";
                                app.focused = "sidebarNav".to_string();
                                let ids = app.sidebar_host.get_all_plugin_ids();
                                let active_id = app.sidebar_host.get_active_view_id().to_string();
                                let col_offset = mouse.column.saturating_sub(icons_area.x + 1) as usize;
                                if let Some(plugin_idx) = VimaiApp::sidebar_nav_hit_index(
                                    &ids,
                                    &active_id,
                                    icons_area.width,
                                    was_icons_focused,
                                    &app.config.accessibility,
                                    col_offset,
                                ) {
                                    if let Some(id) = ids.get(plugin_idx) {
                                        let cmds = app.sidebar_host.activate_view(id);
                                        for c in cmds {
                                            app.apply_sidebar_command(c);
                                        }
                                        if app.config.accessibility.screen_reader_mode
                                            || app.config.accessibility.enabled
                                        {
                                            app.announce_polite(&format!(
                                                "View {} of {}: {}",
                                                plugin_idx + 1,
                                                ids.len(),
                                                id
                                            ));
                                        }
                                    }
                                }
                            } else if contains_point(nav_area, mouse.column, mouse.row) {
                                app.focused = "sidebar".to_string();
                                let is_scrollbar_col = mouse.column >= nav_area.right().saturating_sub(1);
                                let is_top_badge = mouse.row == nav_area.y && mouse.column >= nav_area.right().saturating_sub(10);

                                if max_scroll > 0 && (is_scrollbar_col || is_top_badge) {
                                    app.sidebar_scrollbar_dragging = true;
                                    if mouse.row <= nav_area.y {
                                        if is_top_badge && !is_scrollbar_col {
                                            app.set_sidebar_scroll(0, max_scroll);
                                        } else {
                                            app.scroll_sidebar(-3, max_scroll);
                                        }
                                    } else if mouse.row >= nav_area.bottom().saturating_sub(1) {
                                        app.scroll_sidebar(3, max_scroll);
                                    } else {
                                        let track_top = nav_area.y + 1;
                                        let track_bot = nav_area.bottom().saturating_sub(2);
                                        if track_bot >= track_top {
                                            let track_len = (track_bot - track_top).max(1) as f64;
                                            let click_pos = (mouse.row.saturating_sub(track_top) as f64).clamp(0.0, track_len);
                                            let target_offset = ((click_pos / track_len) * max_scroll as f64).round() as usize;
                                            app.set_sidebar_scroll(target_offset, max_scroll);
                                        }
                                    }
                                } else {
                                    let row_idx = (mouse.row.saturating_sub(nav_area.y + 1) as usize) + app.sidebar_scroll_offset;
                                    let col_idx = mouse.column.saturating_sub(nav_area.x) as usize;
                                    if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
                                        let cmds = if plugin.id() == "explorer"
                                            && mouse.modifiers.intersects(
                                                crossterm::event::KeyModifiers::CONTROL
                                                    | crossterm::event::KeyModifiers::SHIFT,
                                            )
                                        {
                                            plugin.toggle_selection_at(row_idx)
                                        } else {
                                            plugin.handle_click_at(row_idx, col_idx, &app.config)
                                        };
                                        for cmd in cmds {
                                            app.apply_sidebar_command(cmd);
                                        }
                                    }
                                }
                            } else if contains_point(panes_area, mouse.column, mouse.row) {
                                if app.flow_canvas_active {
                                    let mut pane_rects = Vec::new();
                                    if app.flow_terminal_collapsed {
                                        pane_rects.push((PRIMARY_PANE_ID, panes_area));
                                    } else if let Some(max_id) = app.maximized_pane {
                                        pane_rects.push((max_id, panes_area));
                                    } else {
                                        compute_layout_rects(&app.layout, panes_area, &mut pane_rects);
                                    }
                                    if let Some((_, p1_rect)) = pane_rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
                                        if mouse.row == p1_rect.y {
                                            app.handle_panes_click(panes_area, mouse.column, mouse.row);
                                        } else if contains_point(*p1_rect, mouse.column, mouse.row) {
                                            app.focused = PRIMARY_PANE_ID.to_string();
                                            let inner = ratatui::widgets::Block::default()
                                                .borders(a11y_borders)
                                                .inner(*p1_rect);
                                            let action = app.active_flow_canvas_mut().handle_mouse_down(mouse.column, mouse.row, inner);
                                            match action {
                                                CanvasAction::Close => {
                                                    app.close_flow_canvas();
                                                }
                                                CanvasAction::StatusMessage(msg) => {
                                                    app.autosave_flow_if_linked(&msg);
                                                    app.status_message = Some(msg);
                                                }
                                                CanvasAction::NewFlow => {
                                                    if let Some(plugin) = app.sidebar_host.get_plugin_mut("aicoder") {
                                                        let cmds = plugin.handle_key(crossterm::event::KeyCode::Char('N'), crossterm::event::KeyModifiers::empty(), &app.config);
                                                        for cmd in cmds {
                                                            app.apply_sidebar_command(cmd);
                                                        }
                                                    }
                                                }
                                                CanvasAction::SwitchFlow => {
                                                    if let Some(plugin) = app.sidebar_host.get_plugin_mut("aicoder") {
                                                        let cmds = plugin.handle_key(crossterm::event::KeyCode::Char('F'), crossterm::event::KeyModifiers::empty(), &app.config);
                                                        for cmd in cmds {
                                                            app.apply_sidebar_command(cmd);
                                                        }
                                                    }
                                                }
                                                _ => {}
                                            }
                                        } else {
                                            app.handle_panes_click(panes_area, mouse.column, mouse.row);
                                        }
                                    } else {
                                        app.handle_panes_click(panes_area, mouse.column, mouse.row);
                                    }
                                } else {
                                    app.handle_panes_click(panes_area, mouse.column, mouse.row);
                                }
                            }
                        }
                        MouseEventKind::Drag(MouseButton::Left) => {
                            if app.flow_canvas_active {
                                let mut pane_rects = Vec::new();
                                if app.flow_terminal_collapsed {
                                    pane_rects.push((PRIMARY_PANE_ID, panes_area));
                                } else if let Some(max_id) = app.maximized_pane {
                                    pane_rects.push((max_id, panes_area));
                                } else {
                                    compute_layout_rects(&app.layout, panes_area, &mut pane_rects);
                                }
                                if let Some((_, p1_rect)) = pane_rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
                                    let inner = ratatui::widgets::Block::default()
                                        .borders(a11y_borders)
                                        .inner(*p1_rect);
                                    app.active_flow_canvas_mut().handle_mouse_drag(mouse.column, mouse.row, inner);
                                }
                            }
                            if max_scroll > 0 {
                                let is_scrollbar_col = mouse.column >= nav_area.right().saturating_sub(1);
                                if app.sidebar_scrollbar_dragging || (contains_point(nav_area, mouse.column, mouse.row) && is_scrollbar_col) {
                                    app.sidebar_scrollbar_dragging = true;
                                    let track_top = nav_area.y + 1;
                                    let track_bot = nav_area.bottom().saturating_sub(2);
                                    if mouse.row <= track_top {
                                        app.set_sidebar_scroll(0, max_scroll);
                                    } else if mouse.row >= track_bot {
                                        app.set_sidebar_scroll(max_scroll, max_scroll);
                                    } else {
                                        let track_len = (track_bot - track_top).max(1) as f64;
                                        let click_pos = (mouse.row.saturating_sub(track_top) as f64).clamp(0.0, track_len);
                                        let target_offset = ((click_pos / track_len) * max_scroll as f64).round() as usize;
                                        app.set_sidebar_scroll(target_offset, max_scroll);
                                    }
                                }
                            }
                        }
                        MouseEventKind::Up(MouseButton::Left) => {
                            app.sidebar_scrollbar_dragging = false;
                            if app.flow_canvas_active {
                                let mut pane_rects = Vec::new();
                                if app.flow_terminal_collapsed {
                                    pane_rects.push((PRIMARY_PANE_ID, panes_area));
                                } else if let Some(max_id) = app.maximized_pane {
                                    pane_rects.push((max_id, panes_area));
                                } else {
                                    compute_layout_rects(&app.layout, panes_area, &mut pane_rects);
                                }
                                if let Some((_, p1_rect)) = pane_rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
                                    let inner = ratatui::widgets::Block::default()
                                        .borders(a11y_borders)
                                        .inner(*p1_rect);
                                    let action = app.active_flow_canvas_mut().handle_mouse_up(mouse.column, mouse.row, inner);
                                    if let CanvasAction::StatusMessage(msg) = action {
                                        app.autosave_flow_if_linked(&msg);
                                        app.status_message = Some(msg);
                                    }
                                }
                            }
                        }
                        MouseEventKind::ScrollDown => {
                            if app.flow_canvas_active {
                                let mut pane_rects = Vec::new();
                                if app.flow_terminal_collapsed {
                                    pane_rects.push((PRIMARY_PANE_ID, panes_area));
                                } else if let Some(max_id) = app.maximized_pane {
                                    pane_rects.push((max_id, panes_area));
                                } else {
                                    compute_layout_rects(&app.layout, panes_area, &mut pane_rects);
                                }
                                if let Some((_, p1_rect)) = pane_rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
                                    if contains_point(*p1_rect, mouse.column, mouse.row) {
                                        let action = app.active_flow_canvas_mut().zoom_out();
                                        if let CanvasAction::StatusMessage(msg) = action {
                                            app.status_message = Some(msg);
                                        }
                                        continue;
                                    }
                                }
                            }
                            if contains_point(nav_area, mouse.column, mouse.row)
                                || (app.focused == "sidebar" && !contains_point(panes_area, mouse.column, mouse.row))
                            {
                                app.focused = "sidebar".to_string();
                                app.scroll_sidebar(3, max_scroll);
                            }
                        }
                        MouseEventKind::ScrollUp => {
                            if app.flow_canvas_active {
                                let mut pane_rects = Vec::new();
                                if app.flow_terminal_collapsed {
                                    pane_rects.push((PRIMARY_PANE_ID, panes_area));
                                } else if let Some(max_id) = app.maximized_pane {
                                    pane_rects.push((max_id, panes_area));
                                } else {
                                    compute_layout_rects(&app.layout, panes_area, &mut pane_rects);
                                }
                                if let Some((_, p1_rect)) = pane_rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
                                    if contains_point(*p1_rect, mouse.column, mouse.row) {
                                        let action = app.active_flow_canvas_mut().zoom_in();
                                        if let CanvasAction::StatusMessage(msg) = action {
                                            app.status_message = Some(msg);
                                        }
                                        continue;
                                    }
                                }
                            }
                            if contains_point(nav_area, mouse.column, mouse.row)
                                || (app.focused == "sidebar" && !contains_point(panes_area, mouse.column, mouse.row))
                            {
                                app.focused = "sidebar".to_string();
                                app.scroll_sidebar(-3, max_scroll);
                            }
                        }
                        _ => {}
                    }
                }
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
