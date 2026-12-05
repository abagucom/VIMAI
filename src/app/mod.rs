pub mod commands;
pub mod editor;
pub mod key_events;
pub mod labels;
pub mod panes;
pub mod popups;
pub mod render;
pub mod types;


use anyhow::Result;
use std::{
    collections::HashMap,
    path::Path,
};

use crate::config::ConfigManager;
use crate::layout::{LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO};
use crate::plugins::SidebarHost;
use crate::session::SessionManager;
use crate::state::load_state;

use std::io::Write;
pub use panes::TabClickAction;
pub use types::{
    AccessibilityHelpPopup, LivePoliteness, OpenFilePopup, OpenFolderPopup, RenamePopup,
    VimaiApp, ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID,
};

impl VimaiApp {
    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let config = ConfigManager::load(&config_path);
        let persisted = load_state(cwd).unwrap_or_default();

        let initial_sidebar_view = Self::resolve_initial_sidebar_view(
            &config.commands.pane1_left,
            &config.commands.sidebar_default,
            persisted.active_view.as_deref(),
        );

        let mut sidebar_host = SidebarHost::new(cwd, &config);
        let initial_view_cmds = sidebar_host.activate_view(&initial_sidebar_view);

        let layout = persisted.layout.unwrap_or_else(|| LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: DEFAULT_SPLIT_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![PRIMARY_PANE_ID],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![SECONDARY_PANE_ID],
            }),
        });

        let focused_id = persisted
            .focused
            .map(|id| id.to_string())
            .unwrap_or_else(|| "sidebar".to_string());

        let mut app = Self {
            cwd: cwd.to_path_buf(),
            config,
            layout,
            panes: HashMap::new(),
            focused: focused_id,
            sidebar_host,
            session_manager: SessionManager::new(),
            help_visible: false,
            help_scroll_offset: 0,
            help_visible_height: std::cell::Cell::new(20),
            accessibility_help_visible_height: std::cell::Cell::new(15),
            status_message: None,
            should_quit: false,
            next_pane_id: 4,
            workspace_roots: if persisted.workspace_roots.is_empty() {
                vec![cwd.to_path_buf()]
            } else {
                persisted.workspace_roots
            },
            workspace_name: persisted.workspace_name.clone(),
            open_folder_popup: OpenFolderPopup::default(),
            open_file_popup: OpenFilePopup::default(),
            rename_popup: RenamePopup::default(),
            accessibility_help_popup: AccessibilityHelpPopup::default(),
            pending_chord: None,
            active_file: None,
            comparing_files: Vec::new(),
            file_watcher: crate::watcher::FileWatcher::new(),
            pending_editor_reload: false,
            editing_file_override: None,
            terminal_editing_file: false,
            terminal_editing_override: None,
            sidebar_scroll_offset: 0,
            sidebar_scrollbar_dragging: false,
            sidebar_width_percent: persisted.sidebar_width_percent.unwrap_or(20),
            maximized_pane: None,
            sidebar_collapsed: false,
            flow_canvas_active: false,
            flow_canvas_mode: crate::app::types::FlowCanvasMode::DefaultDag,
            flow_terminal_collapsed: false,
            flow_canvas: crate::flow_canvas::AgentFlowCanvas::default(),
            custom_flow_canvas: crate::flow_canvas::AgentFlowCanvas::new_empty(),
            announcement_log: std::cell::RefCell::new(Vec::new()),
        };

        // Restore saved workspace name into the explorer header
        if let Some(ref name) = persisted.workspace_name {
            app.sidebar_host.notify_workspace_name(Some(name.clone()));
        }

        let has_saved_flows = app
            .sidebar_host
            .get_plugin("aicoder")
            .and_then(|p| p.custom_flow_canvas())
            .is_some_and(|c| !c.cards.is_empty());
        if initial_sidebar_view == "aicoder" && has_saved_flows {
            for cmd in initial_view_cmds {
                app.apply_sidebar_command(cmd);
            }
        }

        app.spawn_initial_panes(&persisted.panes)?;
        Ok(app)
    }

    pub fn current_git_branch(&self) -> String {
        self.sidebar_host
            .current_branch()
            .unwrap_or_else(|| crate::plugins::git::query_current_branch(&self.cwd))
    }

    pub fn window_title(&self) -> String {
        let branch = self.current_git_branch();
        if branch.is_empty() {
            "VIMAI".to_string()
        } else {
            format!("VIMAI - {}", branch)
        }
    }

    pub fn toggle_accessibility_mode(&mut self) {
        self.config.accessibility.enabled = !self.config.accessibility.enabled;
        let status = if self.config.accessibility.enabled { "Enabled" } else { "Disabled" };
        let msg = format!("Accessibility Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_high_contrast(&mut self) {
        self.config.accessibility.high_contrast = !self.config.accessibility.high_contrast;
        let status = if self.config.accessibility.high_contrast { "Enabled (WCAG AAA >= 7:1)" } else { "Disabled" };
        let msg = format!("High-Contrast Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_screen_reader(&mut self) {
        self.config.accessibility.screen_reader_mode = !self.config.accessibility.screen_reader_mode;
        let status = if self.config.accessibility.screen_reader_mode { "Enabled (Plain text headers)" } else { "Disabled" };
        let msg = format!("Screen-Reader Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.config.accessibility.reduced_motion = !self.config.accessibility.reduced_motion;
        let status = if self.config.accessibility.reduced_motion {
            "Enabled (Animations paused)"
        } else {
            "Disabled"
        };
        let msg = format!("Reduced-Motion Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    /// Cycles major ARIA-style landmarks (Sidebar -> Main Pane -> Terminal) to bypass blocks (WCAG 2.4.1).
    pub fn skip_to_main_content(&mut self) {
        let mut leaf_ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut leaf_ids);
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            leaf_ids.retain(|&id| id == PRIMARY_PANE_ID);
        }
        let target = match self.focused.as_str() {
            "sidebarNav" | "0" | "sidebar" | "1" => PRIMARY_PANE_ID.to_string(),
            other => {
                if other.parse::<u32>() == Ok(PRIMARY_PANE_ID)
                    && leaf_ids.contains(&SECONDARY_PANE_ID)
                {
                    SECONDARY_PANE_ID.to_string()
                } else {
                    "sidebar".to_string()
                }
            }
        };
        self.focused = target;
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
            if id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let canvas = self.active_flow_canvas_mut();
                if canvas.selected_card_id.is_none() {
                    canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
                }
            }
        }
        let label = self.focused_pane_accessible_label();
        let msg = format!("Landmark: {}", label);
        self.status_message = Some(msg.clone());
        self.announce_with_politeness(LivePoliteness::Polite, &msg);
    }

    pub fn announce(&self, message: &str) {
        self.announce_with_politeness(LivePoliteness::Assertive, message);
    }

    pub fn announce_polite(&self, message: &str) {
        self.announce_with_politeness(LivePoliteness::Polite, message);
    }

    pub fn announce_error(&self, message: &str) {
        let formatted = if message.starts_with("Error:") || message.starts_with("Failed") {
            message.to_string()
        } else {
            format!("Error: {}", message)
        };
        self.announce_with_politeness(LivePoliteness::Assertive, &formatted);
    }

    pub fn announce_with_politeness(&self, politeness: LivePoliteness, message: &str) {
        let tag = match politeness {
            LivePoliteness::Polite => "[POLITE]",
            LivePoliteness::Assertive => "[ASSERTIVE]",
        };
        if let Ok(mut log) = self.announcement_log.try_borrow_mut() {
            log.push(format!("{} {}", tag, message));
            if log.len() > 50 {
                let excess = log.len() - 50;
                log.drain(0..excess);
            }
        }
        if politeness == LivePoliteness::Assertive && self.config.accessibility.audio_alerts {
            print!("\x07");
        }
        if self.config.accessibility.status_announcements {
            let safe_msg = crate::ui::sanitize_osc_text(message);
            if !safe_msg.is_empty() {
                print!("\x1b]9;VIMAI: {}\x07", safe_msg);
                print!("\x1b]777;notify;VIMAI;{}\x07", safe_msg);
            }
        }
        let _ = std::io::stdout().flush();
    }

    pub fn is_live_region_visible(&self, total_height: u16) -> bool {
        let main_height = Self::layout_height(total_height);
        self.status_message.is_some() && main_height >= 8
    }

    pub fn effective_body_height(&self, total_height: u16) -> u16 {
        let main_height = Self::layout_height(total_height);
        if self.is_live_region_visible(total_height) {
            main_height.saturating_sub(1)
        } else {
            main_height
        }
    }

    pub fn recent_announcements(&self) -> Vec<String> {
        self.announcement_log.borrow().clone()
    }

    pub fn focused_pane_accessible_label(&self) -> String {
        match self.focused.as_str() {
            "sidebarNav" | "0" => "Navigation (Icon Bar)".to_string(),
            "sidebar" | "1" => format!("Sidebar ({})", self.sidebar_host.get_active_view_id()),
            other => {
                if let Ok(id) = other.parse::<u32>() {
                    format!("Editor/Terminal Pane {}", id)
                } else {
                    format!("Pane {}", other)
                }
            }
        }
    }

    pub fn compute_current_body_layout(
        &self,
        body_area: ratatui::layout::Rect,
    ) -> (ratatui::layout::Rect, ratatui::layout::Rect, ratatui::layout::Rect) {
        if self.sidebar_collapsed {
            (
                ratatui::layout::Rect::new(body_area.x, body_area.y, 0, 0),
                ratatui::layout::Rect::new(body_area.x, body_area.y, 0, 0),
                body_area,
            )
        } else {
            Self::compute_body_layout_with_width(body_area, self.sidebar_width_percent)
        }
    }

    pub fn toggle_pane_expand(&mut self) {
        match self.focused.as_str() {
            "sidebarNav" | "0" | "sidebar" | "1" => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
                let msg = if self.sidebar_collapsed {
                    "Sidebar Collapsed"
                } else {
                    "Sidebar Expanded"
                };
                self.status_message = Some(msg.to_string());
                self.announce(msg);
            }
            other => {
                if let Ok(id) = other.parse::<u32>() {
                    if self.flow_canvas_active && id == PRIMARY_PANE_ID {
                        let toggled_loop = {
                            let canvas = self.active_flow_canvas_mut();
                            if !canvas.is_renaming()
                                && !canvas.is_renaming_flow()
                                && !canvas.is_editing()
                                && !canvas.is_linking()
                            {
                                canvas.toggle_selected_loop_collapse().map(|(loop_id, collapsed)| {
                                    let title = canvas
                                        .get_card(&loop_id)
                                        .map(|c| c.title.clone())
                                        .unwrap_or_else(|| "Loop".to_string());
                                    (title, collapsed)
                                })
                            } else {
                                None
                            }
                        };
                        if let Some((title, collapsed)) = toggled_loop {
                            if self.flow_canvas_mode == crate::app::types::FlowCanvasMode::Custom {
                                if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                                    plugin.autosave_custom_flow();
                                }
                            }
                            let msg = if collapsed {
                                format!("Collapsed Loop [{}]", title)
                            } else {
                                format!("Expanded Loop [{}]", title)
                            };
                            self.status_message = Some(msg.clone());
                            self.announce(&msg);
                            return;
                        }
                    }
                    if self.flow_canvas_active
                        && (id == PRIMARY_PANE_ID || self.flow_terminal_collapsed)
                    {
                        let next_collapsed = if id == PRIMARY_PANE_ID {
                            !self.flow_terminal_collapsed
                        } else {
                            false
                        };
                        self.set_flow_terminal_collapsed(next_collapsed);
                        let msg = if next_collapsed {
                            "Expanded Flow Canvas (Terminal Hidden)"
                        } else {
                            "Restored Terminal in Flow Mode"
                        };
                        self.status_message = Some(msg.to_string());
                        self.announce(msg);
                        return;
                    }
                    if self.maximized_pane == Some(id) {
                        self.maximized_pane = None;
                        let label = self.focused_pane_accessible_label();
                        let msg = format!("Restored Split Layout ({})", label);
                        self.status_message = Some(msg.clone());
                        self.announce(&msg);
                    } else {
                        self.maximized_pane = Some(id);
                        let label = self.focused_pane_accessible_label();
                        let msg = format!("Expanded {} (Maximized)", label);
                        self.status_message = Some(msg.clone());
                        self.announce(&msg);
                    }
                }
            }
        }
    }

    /// Updates whether the terminal pane is hidden in flow mode and keeps focus/maximize consistent.
    fn set_flow_terminal_collapsed(&mut self, collapsed: bool) {
        self.flow_terminal_collapsed = collapsed;
        self.maximized_pane = None;
        if collapsed
            && self
                .focused
                .parse::<u32>()
                .ok()
                .is_some_and(|id| id != PRIMARY_PANE_ID)
        {
            self.focused = PRIMARY_PANE_ID.to_string();
        }
    }

    fn activate_flow_canvas(
        &mut self,
        mode: Option<crate::app::types::FlowCanvasMode>,
        focus_primary: bool,
    ) {
        let was_active = self.flow_canvas_active;
        if let Some(m) = mode {
            self.flow_canvas_mode = m;
        }
        self.flow_canvas_active = true;
        if !was_active {
            self.set_flow_terminal_collapsed(true);
        }
        if focus_primary {
            self.focused = PRIMARY_PANE_ID.to_string();
        } else if self.flow_terminal_collapsed {
            self.set_flow_terminal_collapsed(true);
        }
        self.active_flow_canvas_mut().rearrange_cards();
    }

    pub fn open_flow_canvas(&mut self) {
        self.activate_flow_canvas(None, true);
    }

    pub fn open_custom_flow_canvas(&mut self) {
        self.activate_flow_canvas(Some(crate::app::types::FlowCanvasMode::Custom), false);
    }

    pub fn open_default_flow_canvas(&mut self) {
        self.activate_flow_canvas(Some(crate::app::types::FlowCanvasMode::DefaultDag), true);
    }

    pub fn close_flow_canvas(&mut self) {
        self.flow_canvas_active = false;
        self.flow_terminal_collapsed = false;
    }

    pub fn toggle_flow_canvas(&mut self) {
        if self.flow_canvas_active {
            self.close_flow_canvas();
        } else {
            self.activate_flow_canvas(None, true);
        }
    }

    pub fn toggle_flow_terminal(&mut self) {
        self.set_flow_terminal_collapsed(!self.flow_terminal_collapsed);
    }

    pub fn is_flow_canvas_active(&self) -> bool {
        self.flow_canvas_active
    }

    pub fn active_flow_canvas(&self) -> &crate::flow_canvas::AgentFlowCanvas {
        if self.flow_canvas_mode == crate::app::types::FlowCanvasMode::Custom {
            if let Some(canvas) = self.sidebar_host.get_plugin("aicoder").and_then(|p| p.custom_flow_canvas()) {
                return canvas;
            }
            &self.custom_flow_canvas
        } else {
            &self.flow_canvas
        }
    }

    pub fn active_flow_canvas_mut(&mut self) -> &mut crate::flow_canvas::AgentFlowCanvas {
        if self.flow_canvas_mode == crate::app::types::FlowCanvasMode::Custom {
            if let Some(canvas) = self.sidebar_host.get_plugin_mut("aicoder").and_then(|p| p.custom_flow_canvas_mut()) {
                return canvas;
            }
            &mut self.custom_flow_canvas
        } else {
            &mut self.flow_canvas
        }
    }

    /// Persists custom flow JSON when a canvas link operation completes.
    pub fn autosave_flow_if_linked(&mut self, msg: &str) {
        if msg.starts_with("Linked [")
            && self.flow_canvas_mode == crate::app::types::FlowCanvasMode::Custom
        {
            if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                plugin.autosave_custom_flow();
            }
        }
    }
}

