use std::cell::Cell;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use super::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind, FlowCard};
use super::edge::{FlowEdge, LinkSessionMode};
use super::loop_container::{
    auto_update_execution_kinds_in, card_exists_recursive, clamp_inner_card_to_loop,
    collect_all_cards_flat, collect_visible_cards_flat, find_card, find_card_mut,
    find_parent_loop_id, has_directed_path_in, layout_graph_with_fit, sanitize_edges_recursive,
    scale_cards_in, topological_order_for, translate_card_recursive,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragState {
    None,
    Card {
        card_id: String,
        offset_x: u16,
        offset_y: u16,
    },
    Connecting {
        from_id: String,
        start: (u16, u16),
        current: (u16, u16),
    },
    VScrollbar,
    HScrollbar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLevel {
    pub percent: u16,
}

impl Default for ZoomLevel {
    fn default() -> Self {
        Self::Normal
    }
}

#[allow(non_upper_case_globals)]
impl ZoomLevel {
    pub const MIN_PERCENT: u16 = 10;
    pub const MAX_PERCENT: u16 = 200;
    pub const STEP: u16 = 10;

    pub const Compact: Self = Self { percent: 70 };
    pub const Normal: Self = Self { percent: 100 };
    pub const Detailed: Self = Self { percent: 130 };

    pub const fn new(percent: u16) -> Self {
        let clamped = if percent < Self::MIN_PERCENT {
            Self::MIN_PERCENT
        } else if percent > Self::MAX_PERCENT {
            Self::MAX_PERCENT
        } else {
            percent
        };
        Self { percent: clamped }
    }

    pub fn label(&self) -> String {
        format!("{}%", self.percent)
    }

    pub fn dimensions(&self) -> (u16, u16) {
        let width = ((30u32 * self.percent as u32) / 100).clamp(8, 60) as u16;
        let height = ((6u32 * self.percent as u32) / 100).clamp(3, 14) as u16;
        (width, height)
    }

    pub fn scale(&self) -> (f32, f32) {
        let s = self.percent as f32 / 100.0;
        (s, s)
    }

    pub fn zoom_in(&self) -> Self {
        let next = (self.percent + Self::STEP).min(Self::MAX_PERCENT);
        Self { percent: next }
    }

    pub fn zoom_out(&self) -> Self {
        let prev = self.percent.saturating_sub(Self::STEP).max(Self::MIN_PERCENT);
        Self { percent: prev }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCandidate {
    pub number: usize,
    pub card_id: String,
    pub title: String,
}

pub fn link_popup_geometry(
    max_w: usize,
    max_h: usize,
    num_candidates: usize,
) -> (usize, usize, usize, usize, usize) {
    let pw = 58.min(max_w.saturating_sub(4)).max(24);
    let visible = num_candidates.clamp(1, 8);
    let ph = (visible + 6).min(max_h.saturating_sub(2)).max(8);
    let px = (max_w.saturating_sub(pw)) / 2;
    let py = (max_h.saturating_sub(ph)) / 2;
    let list_start_y = py + 4;
    (px, py, pw, ph, list_start_y)
}

pub fn link_popup_scroll_offset(selected_idx: usize, max_visible: usize) -> usize {
    if max_visible > 0 && selected_idx >= max_visible {
        selected_idx + 1 - max_visible
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasAction {
    None,
    Close,
    StatusMessage(String),
    NewFlow,
    SwitchFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasScrollMetrics {
    pub content_top: u16,
    pub hbar_y: u16,
    pub vbar_x: u16,
    pub view_w: u16,
    pub view_bot: u16,
    pub view_h: u16,
    pub content_max_x: u16,
    pub content_max_y: u16,
    pub max_scroll_x: u16,
    pub max_scroll_y: u16,
}

#[derive(Debug, Clone)]
pub struct AgentFlowCanvas {
    pub cards: Vec<FlowCard>,
    pub edges: Vec<FlowEdge>,
    pub selected_card_id: Option<String>,
    pub drag_state: DragState,
    pub is_running: bool,
    pub execution_step: usize,
    pub step_progress: u8,
    pub anim_tick: usize,
    pub next_card_counter: usize,
    pub zoom_level: ZoomLevel,
    pub pipeline_schedule: Option<String>,
    pub pipeline_scheduled: bool,
    pub viewport_width: Cell<u16>,
    pub viewport_height: Cell<u16>,
    pub scroll_x: u16,
    pub scroll_y: u16,
    pub renaming_card_id: Option<String>,
    pub rename_input: String,
    pub flow_name: String,
    pub renaming_flow: bool,
    pub flow_rename_input: String,
    pub editing_card_id: Option<String>,
    pub edit_input: String,
    pub linking_from_card_id: Option<String>,
    pub linking_target_card_id: Option<String>,
    pub link_input: String,
    pub link_selected_index: usize,
    pub link_session_index: usize,
    pub link_candidates: Vec<LinkCandidate>,
    pub last_clicked_card_id: Option<String>,
    pub last_click_time: Option<std::time::Instant>,
}

impl Default for AgentFlowCanvas {
    fn default() -> Self {
        Self::new_default_dag()
    }
}

impl AgentFlowCanvas {
    /// Creates a blank canvas with no cards or edges
    pub fn new_empty() -> Self {
        Self {
            cards: Vec::new(),
            edges: Vec::new(),
            selected_card_id: None,
            drag_state: DragState::None,
            is_running: false,
            execution_step: 0,
            step_progress: 0,
            anim_tick: 0,
            next_card_counter: 0,
            zoom_level: ZoomLevel::Normal,
            pipeline_schedule: None,
            pipeline_scheduled: false,
            viewport_width: Cell::new(140),
            viewport_height: Cell::new(40),
            scroll_x: 0,
            scroll_y: 0,
            renaming_card_id: None,
            rename_input: String::new(),
            flow_name: "Agent Workflow".to_string(),
            renaming_flow: false,
            flow_rename_input: String::new(),
            editing_card_id: None,
            edit_input: String::new(),
            linking_from_card_id: None,
            linking_target_card_id: None,
            link_input: String::new(),
            link_selected_index: 0,
            link_session_index: 0,
            link_candidates: Vec::new(),
            last_clicked_card_id: None,
            last_click_time: None,
        }
    }

    /// Creates a new custom flow pre-populated with the 3 default tasks:
    /// 1) Print hello -> 2) Add unit tests for it only if needed -> 3) Run unit tests only if needed.
    pub fn new_with_default_tasks() -> Self {
        let mut canvas = Self::new_empty();
        let t1 = canvas.add_custom_card_with_details("Print hello", ExecutionKind::Parallel);
        let t2 = canvas.add_custom_card_with_details(
            "Add unit tests for it only if needed",
            ExecutionKind::Sequential,
        );
        let t3 = canvas.add_custom_card_with_details(
            "Run unit tests only if needed",
            ExecutionKind::Sequential,
        );
        canvas.connect(&t1, &t2);
        canvas.connect(&t2, &t3);
        canvas.selected_card_id = Some(t1);
        canvas.ensure_selected_visible();
        canvas
    }

    /// Creates the default Agent Workflow DAG:
    /// Sequential Root (Spec) ──► 3 Parallel Workers (Impl, Tests, Security) ──► Sequential Gate (Completeness) ──► Final Report (Mock Audit)
    pub fn new_default_dag() -> Self {
        let cards = vec![
            FlowCard::new(
                "spec",
                "Feature Specification",
                "Root Specification",
                "🎯",
                ExecutionKind::Sequential,
                "Decompose prompt & architecture",
                "",
                3,
                10,
            ),
            FlowCard::new(
                "code_impl",
                "Code Implementation",
                "Worker A",
                "📦",
                ExecutionKind::Parallel,
                "Partition logic into modules",
                "",
                36,
                2,
            ),
            FlowCard::new(
                "unit_tests",
                "Unit Test Generator",
                "Worker B",
                "🧪",
                ExecutionKind::Parallel,
                "Method & state tests",
                "",
                36,
                10,
            ),
            FlowCard::new(
                "sec_audit",
                "Security Audit",
                "Worker C",
                "🛡️",
                ExecutionKind::Parallel,
                "Zero panic & memory safety",
                "",
                36,
                18,
            ),
            FlowCard::new(
                "completeness",
                "Completeness Gate",
                "Join Barrier",
                "🔍",
                ExecutionKind::Sequential,
                "Standard verification & merge",
                "",
                70,
                10,
            ),
            FlowCard::new(
                "mock_audit",
                "Coverage Reporter",
                "Final Verification",
                "📊",
                ExecutionKind::Sequential,
                "Branch coverage & release audit",
                "",
                104,
                10,
            ),
        ];

        let edges = vec![
            // Fan-out: Spec to 3 Parallel Workers
            FlowEdge::new("e1", "spec", "code_impl"),
            FlowEdge::new("e2", "spec", "unit_tests"),
            FlowEdge::new("e3", "spec", "sec_audit"),
            // Fan-in: 3 Parallel Workers into Completeness Gate
            FlowEdge::new("e4", "code_impl", "completeness"),
            FlowEdge::new("e5", "unit_tests", "completeness"),
            FlowEdge::new("e6", "sec_audit", "completeness"),
            // Sequential Final: Gate to Report
            FlowEdge::new("e7", "completeness", "mock_audit"),
        ];

        Self {
            cards,
            edges,
            selected_card_id: Some("spec".to_string()),
            drag_state: DragState::None,
            is_running: false,
            execution_step: 0,
            step_progress: 0,
            anim_tick: 0,
            next_card_counter: 1,
            zoom_level: ZoomLevel::Normal,
            pipeline_schedule: None,
            pipeline_scheduled: false,
            viewport_width: Cell::new(140),
            viewport_height: Cell::new(40),
            scroll_x: 0,
            scroll_y: 0,
            renaming_card_id: None,
            rename_input: String::new(),
            flow_name: "Agent Workflow".to_string(),
            renaming_flow: false,
            flow_rename_input: String::new(),
            editing_card_id: None,
            edit_input: String::new(),
            linking_from_card_id: None,
            linking_target_card_id: None,
            link_input: String::new(),
            link_selected_index: 0,
            link_session_index: 0,
            link_candidates: Vec::new(),
            last_clicked_card_id: None,
            last_click_time: None,
        }
    }

    pub fn set_viewport(&self, width: u16, height: u16) {
        self.viewport_width.set(width);
        self.viewport_height.set(height);
    }

    pub fn set_zoom(&mut self, level: ZoomLevel) {
        self.zoom_level = level;
        let vp_w = self.viewport_width.get().max(60);
        let (sx, _) = level.scale();
        let avail_w = ((vp_w as f32 / sx).round() as u16).max(60).saturating_sub(6);
        scale_cards_in(&mut self.cards, level, avail_w);
        self.ensure_selected_visible();
    }

    pub fn zoom_in(&mut self) -> CanvasAction {
        let prev = self.zoom_level;
        let next = prev.zoom_in();
        if next != prev {
            self.set_zoom(next);
            CanvasAction::StatusMessage(format!("Canvas Zoomed In: {}", next.label()))
        } else {
            CanvasAction::StatusMessage(format!("Canvas at maximum zoom ({}%)", ZoomLevel::MAX_PERCENT))
        }
    }

    pub fn zoom_out(&mut self) -> CanvasAction {
        let prev = self.zoom_level;
        let next = prev.zoom_out();
        if next != prev {
            self.set_zoom(next);
            CanvasAction::StatusMessage(format!("Canvas Zoomed Out: {}", next.label()))
        } else {
            CanvasAction::StatusMessage(format!("Canvas at minimum zoom ({}%)", ZoomLevel::MIN_PERCENT))
        }
    }

    pub fn reset_zoom(&mut self) -> CanvasAction {
        self.set_zoom(ZoomLevel::Normal);
        CanvasAction::StatusMessage("Canvas Zoom Reset to 100%".to_string())
    }

    pub fn toggle_selected_payload_kind(&mut self) -> Option<CardPayloadKind> {
        let sel_id = self.selected_card_id.clone();
        if let Some(id) = sel_id {
            if let Some(card) = self.get_card_mut(&id) {
                let new_payload = card.toggle_payload_kind();
                return Some(new_payload);
            }
        }
        None
    }

    pub fn toggle_selected_schedule(&mut self) -> Option<Option<String>> {
        let sel_id = self.selected_card_id.clone();
        if let Some(id) = sel_id {
            if let Some(card) = self.get_card_mut(&id) {
                if card.schedule_enabled {
                    card.schedule_enabled = false;
                    card.schedule = None;
                    return Some(None);
                } else {
                    card.schedule_enabled = true;
                    card.schedule = Some("*/5 * * * *".to_string());
                    return Some(card.schedule.clone());
                }
            }
        }
        None
    }

    pub fn set_selected_schedule(&mut self, cron: impl Into<String>) {
        let sel_id = self.selected_card_id.clone();
        if let Some(id) = sel_id {
            if let Some(card) = self.get_card_mut(&id) {
                card.schedule = Some(cron.into());
                card.schedule_enabled = true;
            }
        }
    }

    pub fn toggle_pipeline_schedule(&mut self) -> CanvasAction {
        if self.pipeline_scheduled {
            self.pipeline_scheduled = false;
            self.pipeline_schedule = None;
            CanvasAction::StatusMessage("Pipeline cron schedule disabled".to_string())
        } else {
            self.pipeline_scheduled = true;
            self.pipeline_schedule = Some("*/5 * * * *".to_string());
            CanvasAction::StatusMessage("Pipeline scheduled as cron job: */5 * * * *".to_string())
        }
    }

    /// Returns card IDs in topological execution order along with their DAG layer depth.
    /// Cycles are broken deterministically in card creation order so traversal always terminates.
    pub fn topological_order_with_layers(&self) -> (Vec<String>, std::collections::HashMap<String, usize>) {
        topological_order_for(&self.cards, &self.edges)
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        if self.cards.is_empty() {
            return CanvasAction::StatusMessage("Canvas is blank. No cards to rearrange.".to_string());
        }

        let (sx, sy) = self.zoom_level.scale();
        let vp_w = self.viewport_width.get().max(60);
        let base_vp_w = ((vp_w as f32 / sx).round() as u16).max(60);
        let effective_width = base_vp_w.saturating_sub(6);
        let start_x = ((4.0 * sx).round() as u16).max(1);
        let start_y = ((4.0 * sy).round() as u16).max(2);
        let vp_h = self.viewport_height.get();
        let available_height = (vp_h > 0).then(|| vp_h.saturating_sub(start_y + 3).max(6));

        layout_graph_with_fit(
            &mut self.cards,
            &self.edges,
            start_x,
            start_y,
            effective_width,
            available_height,
            self.zoom_level,
            false,
        );
        self.ensure_selected_visible();

        if self.edges.is_empty() {
            CanvasAction::StatusMessage("Rearranged cards cleanly in grid".to_string())
        } else {
            CanvasAction::StatusMessage("Rearranged cards cleanly in topological order".to_string())
        }
    }

    pub fn get_card(&self, id: &str) -> Option<&FlowCard> {
        find_card(&self.cards, id)
    }

    pub fn get_card_mut(&mut self, id: &str) -> Option<&mut FlowCard> {
        find_card_mut(&mut self.cards, id)
    }

    pub fn selected_card(&self) -> Option<&FlowCard> {
        self.selected_card_id.as_deref().and_then(|id| self.get_card(id))
    }

    pub fn parent_loop_id_of(&self, id: &str) -> Option<String> {
        find_parent_loop_id(&self.cards, id)
    }

    pub fn selected_loop_target_id(&self) -> Option<String> {
        let sel_id = self.selected_card_id.as_deref()?;
        if self.get_card(sel_id).is_some_and(|c| c.card_kind == CardKind::Loop) {
            return Some(sel_id.to_string());
        }
        self.parent_loop_id_of(sel_id)
    }

    fn all_cards_flat(&self) -> Vec<&FlowCard> {
        let mut out = Vec::new();
        collect_all_cards_flat(&self.cards, &mut out);
        out
    }

    /// Returns a screen-reader-friendly summary of the selected card, including position and state.
    pub fn selected_card_accessible_description(&self) -> Option<String> {
        let sel_id = self.selected_card_id.as_deref()?;
        let visible = self.visible_cards_flat();
        let total = visible.len();
        let pos = visible.iter().position(|c| c.id == sel_id).unwrap_or(0);
        let card = self.get_card(sel_id)?;
        let (badge, _) = card.badge();
        let status_desc = if badge.is_empty() {
            "Pending"
        } else {
            badge.trim_matches(|c| c == '[' || c == ']')
        };
        let loop_desc = if card.card_kind == CardKind::Loop {
            if card.is_collapsed {
                format!(", Collapsed ({} inner)", card.inner_cards.len())
            } else {
                format!(", Expanded ({} inner)", card.inner_cards.len())
            }
        } else if let Some(pid) = self.parent_loop_id_of(&card.id) {
            let ptitle = self
                .get_card(&pid)
                .map(|c| c.title.as_str())
                .unwrap_or(pid.as_str());
            format!(", Inside Loop {}", ptitle)
        } else {
            String::new()
        };
        Some(format!(
            "Card {} of {}: {}, {}, {}{}",
            pos + 1,
            total.max(1),
            card.title,
            card.card_kind.label(),
            status_desc,
            loop_desc
        ))
    }

    pub fn visible_cards_flat(&self) -> Vec<&FlowCard> {
        let mut out = Vec::new();
        collect_visible_cards_flat(&self.cards, &mut out);
        out
    }

    /// Computes word-wrapped Flow Bar button coordinates `(x, y, label, action_idx)` and separator row.
    pub fn toolbar_button_layout(&self, max_w: u16, max_h: u16) -> (Vec<(u16, u16, String, usize)>, u16) {
        let max_toolbar_rows = (max_h as usize).saturating_sub(4).max(1);
        let run_btn = if self.is_running {
            "[Running Flow...]"
        } else {
            "[Run Flow (r)]"
        };
        let zoom_btn = format!("[{} (0)]", self.zoom_level.label());
        let delete_flow_btn = if self.cards.is_empty() {
            "[Delete Flow]".to_string()
        } else {
            "[Delete Flow (disabled)]".to_string()
        };
        let actions = [
            run_btn.to_string(),
            "[New Card (n)]".to_string(),
            "[If (i)]".to_string(),
            "[Loop (f)]".to_string(),
            "[Zoom+ (+)]".to_string(),
            "[Zoom- (-)]".to_string(),
            zoom_btn,
            "[Rearrange (a)]".to_string(),
            delete_flow_btn,
        ];

        let flow_prefix_w = unicode_width::UnicodeWidthStr::width("Flow Bar: ") as u16;
        let mut cur_y = 0u16;
        let mut cur_x = 2u16 + flow_prefix_w;
        let mut buttons = Vec::with_capacity(actions.len());

        for (idx, text) in actions.into_iter().enumerate() {
            let btn_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
            if (cur_x as usize) + (btn_w as usize) + 1 >= (max_w as usize) && cur_x > 2 {
                if (cur_y as usize) + 1 < max_toolbar_rows {
                    cur_y += 1;
                    cur_x = 2;
                } else {
                    break;
                }
            }
            buttons.push((cur_x, cur_y, text, idx));
            cur_x += btn_w + 2;
        }

        (buttons, cur_y + 1)
    }

    /// Returns world bounding extent `(max_x, max_y)` including small visual padding around all cards.
    pub fn world_content_bounds(&self) -> (u16, u16) {
        let mut max_x = 0u16;
        let mut max_y = 0u16;
        for card in self.visible_cards_flat() {
            max_x = max_x.max(card.x + card.width + 2);
            max_y = max_y.max(card.y + card.height + 1);
        }
        (max_x, max_y)
    }

    /// Computes viewport drawable bounds, content bounds, and maximum horizontal/vertical scroll offsets.
    pub fn scroll_metrics_for(&self, width: u16, height: u16) -> CanvasScrollMetrics {
        let (_, sep_y) = self.toolbar_button_layout(width, height);
        // Protect all button rows (`0..sep_y`), allowing `y = 2` cards when only 1-2 toolbar rows exist.
        let content_top = sep_y.max(2);
        let bottom_top = height.saturating_sub(3);
        let hbar_y = bottom_top.saturating_sub(1).max(content_top + 1);
        let vbar_x = width.saturating_sub(1);
        let view_w = vbar_x;
        let view_bot = hbar_y;
        let view_h = view_bot.saturating_sub(content_top).max(1);
        let (content_max_x, content_max_y) = self.world_content_bounds();
        let max_scroll_x = content_max_x.saturating_sub(view_w);
        let max_scroll_y = content_max_y.saturating_sub(view_bot);

        CanvasScrollMetrics {
            content_top,
            hbar_y,
            vbar_x,
            view_w,
            view_bot,
            view_h,
            content_max_x,
            content_max_y,
            max_scroll_x,
            max_scroll_y,
        }
    }

    /// Adjusts `scroll_x` / `scroll_y` so the currently selected card is visible inside the viewport.
    pub fn ensure_selected_visible(&mut self) {
        let w = self.viewport_width.get().max(12);
        let h = self.viewport_height.get().max(8);
        let m = self.scroll_metrics_for(w, h);

        let Some(card) = self.selected_card().cloned() else {
            self.scroll_x = self.scroll_x.min(m.max_scroll_x);
            self.scroll_y = self.scroll_y.min(m.max_scroll_y);
            return;
        };

        let left_margin = card.x.saturating_sub(2);
        let right_edge = card.x + card.width + 2;
        if card.width + 4 > m.view_w {
            self.scroll_x = card.x.saturating_sub(1);
        } else if left_margin < self.scroll_x {
            self.scroll_x = if card.x <= 4 { 0 } else { left_margin };
        } else if right_edge > self.scroll_x + m.view_w {
            self.scroll_x = right_edge.saturating_sub(m.view_w);
        }

        let top_need = card.y.saturating_sub(1);
        let bot_edge = card.y + card.height + 1;
        if card.height + 2 > m.view_h {
            self.scroll_y = card.y.saturating_sub(m.content_top);
        } else if card.y < self.scroll_y + m.content_top {
            let target = top_need.saturating_sub(m.content_top);
            self.scroll_y = if card.y <= m.content_top + 2 { 0 } else { target };
        } else if bot_edge > self.scroll_y + m.view_bot {
            self.scroll_y = bot_edge.saturating_sub(m.view_bot);
        }

        self.scroll_x = self.scroll_x.min(m.max_scroll_x);
        self.scroll_y = self.scroll_y.min(m.max_scroll_y);
    }

    pub fn select_next_card(&mut self) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            return;
        }
        let next_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| flat.iter().position(|c| &c.id == id))
        {
            Some(cur_idx) => (cur_idx + 1) % flat.len(),
            None => 0,
        };
        self.selected_card_id = Some(flat[next_idx].id.clone());
        self.ensure_selected_visible();
    }

    pub fn select_prev_card(&mut self) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            return;
        }
        let prev_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| flat.iter().position(|c| &c.id == id))
        {
            Some(0) | None => flat.len() - 1,
            Some(cur_idx) => cur_idx - 1,
        };
        self.selected_card_id = Some(flat[prev_idx].id.clone());
        self.ensure_selected_visible();
    }

    fn select_card_in_direction_inner(&mut self, code: KeyCode) {
        let flat = self.visible_cards_flat();
        if flat.is_empty() {
            self.selected_card_id = None;
            return;
        }
        let Some(cur_id) = self.selected_card_id.clone() else {
            self.selected_card_id = match code {
                KeyCode::Left | KeyCode::Up => flat.last().map(|c| c.id.clone()),
                _ => flat.first().map(|c| c.id.clone()),
            };
            return;
        };
        let Some(cur) = self.get_card(&cur_id) else {
            self.selected_card_id = flat.first().map(|c| c.id.clone());
            return;
        };

        // Pressing Down on an expanded Loop container enters its first inner card.
        if code == KeyCode::Down && cur.is_expanded_loop() {
            if let Some(first_inner) = cur.inner_cards.first() {
                self.selected_card_id = Some(first_inner.id.clone());
                return;
            }
        }

        let Some((scope_cards, _)) = self.scope_cards_and_edges(&cur_id) else {
            return;
        };

        let anchor = |card: &FlowCard| -> (i32, i32) {
            (
                card.x as i32 + (card.width as i32) / 2,
                card.y as i32 + (card.height as i32) / 2,
            )
        };

        let (cur_cx, cur_cy) = anchor(cur);

        let best = scope_cards
            .iter()
            .filter(|c| c.id != cur_id)
            .filter_map(|c| {
                let (cx, cy) = anchor(c);
                let dx = (cx - cur_cx).abs();
                let dy = (cy - cur_cy).abs();
                let score = match code {
                    KeyCode::Right if cx > cur_cx => (dy * 4 + dx, dx, dy),
                    KeyCode::Left if cx < cur_cx => (dy * 4 + dx, dx, dy),
                    KeyCode::Down if cy > cur_cy => (dx + dy * 2, dy, dx),
                    KeyCode::Up if cy < cur_cy => (dx + dy * 2, dy, dx),
                    _ => return None,
                };
                Some((score, c.id.clone()))
            })
            .min_by_key(|(score, _)| *score);

        if let Some((_, target_id)) = best {
            self.selected_card_id = Some(target_id);
        } else if code == KeyCode::Up {
            if let Some(parent_id) = self.parent_loop_id_of(&cur_id) {
                self.selected_card_id = Some(parent_id);
                return;
            }
            if let Some(idx) = scope_cards.iter().position(|c| c.id == cur_id) {
                let prev = if idx == 0 { scope_cards.len() - 1 } else { idx - 1 };
                self.selected_card_id = Some(scope_cards[prev].id.clone());
            }
        } else if let Some(idx) = scope_cards.iter().position(|c| c.id == cur_id) {
            let next = match code {
                KeyCode::Right | KeyCode::Down => (idx + 1) % scope_cards.len(),
                KeyCode::Left => if idx == 0 { scope_cards.len() - 1 } else { idx - 1 },
                _ => idx,
            };
            self.selected_card_id = Some(scope_cards[next].id.clone());
        }
    }

    pub fn select_card_in_direction(&mut self, code: KeyCode) {
        self.select_card_in_direction_inner(code);
        self.ensure_selected_visible();
    }

    pub fn start_pipeline(&mut self) {
        fn reset_cards(cards: &mut [FlowCard], edges: &mut [FlowEdge]) {
            for card in cards.iter_mut() {
                card.status = CardStatus::Pending;
                reset_cards(&mut card.inner_cards, &mut card.inner_edges);
            }
            for edge in edges.iter_mut() {
                edge.active = false;
            }
        }
        reset_cards(&mut self.cards, &mut self.edges);
        self.is_running = true;
        self.execution_step = 0;
        self.step_progress = 0;
    }

    pub fn run_selected_card(&mut self) -> CanvasAction {
        if let Some(ref sel_id) = self.selected_card_id.clone() {
            if let Some(card) = self.get_card_mut(sel_id) {
                let title = card.title.clone();
                card.status = CardStatus::Running { progress: 50 };
                for inner in &mut card.inner_cards {
                    inner.status = CardStatus::Running { progress: 50 };
                }
                return CanvasAction::StatusMessage(format!("Card [{}] run started!", title));
            }
        }
        CanvasAction::StatusMessage("No card selected. Select a card to run.".to_string())
    }

    pub fn delete_flow(&mut self) -> CanvasAction {
        if self.cards.is_empty() {
            let prev_name = self.flow_name.clone();
            self.cards.clear();
            self.edges.clear();
            self.selected_card_id = None;
            self.flow_name = "New Flow".to_string();
            self.is_running = false;
            CanvasAction::StatusMessage(format!("Flow [{}] deleted", prev_name))
        } else {
            CanvasAction::StatusMessage("Delete Flow disabled: flow contains cards. Delete all cards first.".to_string())
        }
    }

    fn tick_idle_cards(cards: &mut [FlowCard]) {
        for card in cards.iter_mut() {
            if let CardStatus::Running { progress } = card.status {
                if progress >= 100 {
                    card.status = CardStatus::Complete;
                } else {
                    card.status = CardStatus::Running {
                        progress: progress.saturating_add(50),
                    };
                }
            }
            Self::tick_idle_cards(&mut card.inner_cards);
        }
    }

    fn tick_custom_dag(
        cards: &mut [FlowCard],
        edges: &mut [FlowEdge],
        step_progress: &mut u8,
    ) -> bool {
        let running_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Running { .. }))
            .map(|c| c.id.clone())
            .collect();

        if !running_ids.is_empty() {
            let next_prog = step_progress.saturating_add(25);
            *step_progress = next_prog;

            for id in &running_ids {
                if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                    if c.is_loop_container() {
                        let mut inner_prog = next_prog.min(75);
                        if Self::tick_custom_dag(
                            &mut c.inner_cards,
                            &mut c.inner_edges,
                            &mut inner_prog,
                        ) {
                            let done = c
                                .inner_cards
                                .iter()
                                .filter(|ic| matches!(ic.status, CardStatus::Complete))
                                .count();
                            let total = c.inner_cards.len().max(1);
                            let pct = ((done * 100) / total).clamp(25, 95) as u8;
                            c.status = CardStatus::Running { progress: pct };
                            continue;
                        }
                    }
                    c.status = CardStatus::Running { progress: next_prog };
                }
            }

            if *step_progress >= 100 {
                for id in &running_ids {
                    let mut finished = false;
                    if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                        if !c.is_loop_container()
                            || c.inner_cards
                                .iter()
                                .all(|ic| matches!(ic.status, CardStatus::Complete))
                        {
                            c.status = CardStatus::Complete;
                            finished = true;
                        }
                    }
                    if finished {
                        for e in edges.iter_mut() {
                            if &e.from_id == id {
                                e.active = true;
                            }
                        }
                    }
                }
                *step_progress = 0;
            }
            return true;
        }

        let completed_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Complete))
            .map(|c| c.id.clone())
            .collect();

        let ready_ids: Vec<String> = cards
            .iter()
            .filter(|c| matches!(c.status, CardStatus::Pending))
            .filter(|c| {
                let incoming: Vec<&FlowEdge> =
                    edges.iter().filter(|e| e.to_id == c.id).collect();
                incoming.is_empty()
                    || incoming.iter().all(|e| completed_ids.contains(&e.from_id))
            })
            .map(|c| c.id.clone())
            .collect();

        if ready_ids.is_empty() {
            return false;
        }

        let has_parallel = ready_ids.iter().any(|id| {
            cards
                .iter()
                .find(|c| &c.id == id)
                .is_some_and(|c| c.execution_kind == ExecutionKind::Parallel)
        });

        let to_run: Vec<String> = if has_parallel {
            ready_ids
                .into_iter()
                .filter(|id| {
                    cards
                        .iter()
                        .find(|c| &c.id == id)
                        .is_some_and(|c| c.execution_kind == ExecutionKind::Parallel)
                })
                .collect()
        } else {
            vec![ready_ids[0].clone()]
        };

        *step_progress = 25;
        for id in &to_run {
            if let Some(c) = cards.iter_mut().find(|c| &c.id == id) {
                c.status = CardStatus::Running { progress: 25 };
                if c.is_loop_container() {
                    for ic in &mut c.inner_cards {
                        ic.status = CardStatus::Pending;
                    }
                    for ie in &mut c.inner_edges {
                        ie.active = false;
                    }
                }
            }
        }
        true
    }

    pub fn tick(&mut self) {
        self.tick_with_reduced_motion(false);
    }

    /// Advances active pipeline logic, pausing visual pulse animations when `reduced_motion` is true (WCAG 2.2.2/2.3.3).
    pub fn tick_with_reduced_motion(&mut self, reduced_motion: bool) {
        if !reduced_motion {
            self.anim_tick = self.anim_tick.wrapping_add(1);
        }

        if !self.is_running {
            Self::tick_idle_cards(&mut self.cards);
            return;
        }

        if self.cards.iter().any(|c| c.id == "spec") {
            self.step_progress = self.step_progress.saturating_add(25);
            let progress = self.step_progress;

            match self.execution_step {
                0 => {
                    // Step 0: Root Spec Execution
                    if let Some(spec) = self.get_card_mut("spec") {
                        spec.status = CardStatus::Running { progress };
                    }
                    for e in &mut self.edges {
                        if e.from_id == "spec" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        if let Some(spec) = self.get_card_mut("spec") {
                            spec.status = CardStatus::Complete;
                        }
                        self.step_progress = 0;
                        self.execution_step = 1;
                    }
                }
                1 => {
                    // Step 1: 3 Parallel Workers execute concurrently!
                    for id in &["code_impl", "unit_tests", "sec_audit"] {
                        if let Some(c) = self.get_card_mut(id) {
                            c.status = CardStatus::Running { progress };
                        }
                    }
                    for e in &mut self.edges {
                        if e.to_id == "completeness" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        for id in &["code_impl", "unit_tests", "sec_audit"] {
                            if let Some(c) = self.get_card_mut(id) {
                                c.status = CardStatus::Complete;
                            }
                        }
                        self.step_progress = 0;
                        self.execution_step = 2;
                    }
                }
                2 => {
                    // Step 2: Sequential Join Barrier Gate
                    if let Some(gate) = self.get_card_mut("completeness") {
                        gate.status = CardStatus::Running { progress };
                    }
                    for e in &mut self.edges {
                        if e.from_id == "completeness" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        if let Some(gate) = self.get_card_mut("completeness") {
                            gate.status = CardStatus::Complete;
                        }
                        self.step_progress = 0;
                        self.execution_step = 3;
                    }
                }
                3 => {
                    // Step 3: Final Verification Report
                    if let Some(report) = self.get_card_mut("mock_audit") {
                        report.status = CardStatus::Running { progress };
                    }
                    if self.step_progress >= 100 {
                        if let Some(report) = self.get_card_mut("mock_audit") {
                            report.status = CardStatus::Complete;
                        }
                        self.is_running = false;
                        self.execution_step = 4;
                    }
                }
                _ => {
                    // Any newly added cards run in a general sweep
                    for c in &mut self.cards {
                        c.status = CardStatus::Complete;
                    }
                    self.is_running = false;
                }
            }
        } else {
            // General DAG execution for custom cards (including Loop sub-DAGs)
            if !Self::tick_custom_dag(&mut self.cards, &mut self.edges, &mut self.step_progress) {
                self.is_running = false;
            }
        }
    }

    fn next_custom_card(&mut self) -> (usize, String) {
        loop {
            self.next_card_counter += 1;
            let id = format!("custom_{}", self.next_card_counter);
            if !card_exists_recursive(&self.cards, &id) {
                return (self.next_card_counter, id);
            }
        }
    }

    /// Guarantees every Loop card contains at least one inner card.
    pub fn ensure_loop_containers(&mut self) {
        let mut loop_ids = Vec::new();
        for card in self.all_cards_flat() {
            if card.card_kind == CardKind::Loop && card.inner_cards.is_empty() {
                loop_ids.push(card.id.clone());
            }
        }
        for loop_id in loop_ids {
            let (num, inner_id) = self.next_custom_card();
            let inner = FlowCard::new(
                inner_id,
                format!("Task {}", num),
                CardKind::Task.badge(),
                "🧩",
                ExecutionKind::Parallel,
                "",
                "",
                0,
                0,
            );
            if let Some(loop_card) = self.get_card_mut(&loop_id) {
                loop_card.inner_cards.push(inner);
            }
        }
    }

    pub fn add_inner_card_to_loop(&mut self, loop_id: &str) -> Option<String> {
        let (num, inner_id) = self.next_custom_card();
        let inner = FlowCard::new(
            inner_id.clone(),
            format!("Task {}", num),
            CardKind::Task.badge(),
            "🧩",
            ExecutionKind::Parallel,
            "",
            "",
            0,
            0,
        );
        let loop_card = self.get_card_mut(loop_id)?;
        if loop_card.card_kind != CardKind::Loop {
            return None;
        }
        loop_card.is_collapsed = false;
        loop_card.inner_cards.push(inner);
        self.selected_card_id = Some(inner_id.clone());
        self.finalize_graph_change();
        Some(inner_id)
    }

    /// Toggles collapsed/expanded state for `loop_id`, keeping selection valid on the Loop when collapsed.
    pub fn toggle_loop_collapse(&mut self, loop_id: &str) -> Option<bool> {
        let next_collapsed = {
            let card = self.get_card_mut(loop_id)?;
            if card.card_kind != CardKind::Loop {
                return None;
            }
            card.is_collapsed = !card.is_collapsed;
            card.is_collapsed
        };
        if next_collapsed {
            let sel_inside = self.selected_card_id.as_deref().is_some_and(|sid| {
                sid == loop_id
                    || self
                        .get_card(loop_id)
                        .is_some_and(|lc| find_card(&lc.inner_cards, sid).is_some())
            });
            if sel_inside {
                self.selected_card_id = Some(loop_id.to_string());
            }
            if matches!(
                self.drag_state,
                DragState::Card { .. } | DragState::Connecting { .. }
            ) {
                self.drag_state = DragState::None;
            }
        } else {
            self.selected_card_id = Some(loop_id.to_string());
        }
        self.finalize_graph_change();
        Some(next_collapsed)
    }

    pub fn toggle_selected_loop_collapse(&mut self) -> Option<(String, bool)> {
        let loop_id = self.selected_loop_target_id()?;
        let collapsed = self.toggle_loop_collapse(&loop_id)?;
        Some((loop_id, collapsed))
    }

    pub fn add_inner_card_for_selection(&mut self) -> Option<(String, String)> {
        let loop_id = self.selected_loop_target_id()?;
        let new_id = self.add_inner_card_to_loop(&loop_id)?;
        Some((loop_id, new_id))
    }

    pub fn add_custom_card_for_context(&mut self) -> (String, bool) {
        if let Some(loop_id) = self.selected_loop_target_id() {
            if let Some(new_id) = self.add_inner_card_to_loop(&loop_id) {
                return (new_id, true);
            }
        }
        (self.add_custom_card(), false)
    }

    pub fn add_custom_card_with_details(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
    ) -> String {
        let (num, id) = self.next_custom_card();
        let title = format!("Task {}", num);
        let count = self.cards.len() as u16;
        let x = (8 + (count % 3) * 34).min(110);
        let y = (4 + (count / 3) * 8).min(30);

        let mut card = FlowCard::new(
            id.clone(),
            title,
            CardKind::Task.badge(),
            "🧩",
            execution_kind,
            prompt.to_string(),
            "",
            x,
            y,
        );
        card.prompt = prompt.to_string();

        self.cards.push(card);
        self.selected_card_id = Some(id.clone());
        self.finalize_graph_change();
        id
    }

    pub fn finalize_graph_change(&mut self) {
        self.ensure_loop_containers();
        sanitize_edges_recursive(&mut self.cards, &mut self.edges);
        self.auto_update_execution_kinds();
        self.rearrange_cards();
    }

    pub fn auto_update_execution_kinds(&mut self) {
        auto_update_execution_kinds_in(&mut self.cards, &mut self.edges);
    }

    fn scope_cards_and_edges(&self, member_id: &str) -> Option<(&[FlowCard], &[FlowEdge])> {
        if self.cards.iter().any(|c| c.id == member_id) {
            return Some((&self.cards, &self.edges));
        }
        let parent_id = self.parent_loop_id_of(member_id)?;
        let parent = self.get_card(&parent_id)?;
        Some((&parent.inner_cards, &parent.inner_edges))
    }

    fn scope_cards_and_edges_mut(
        &mut self,
        member_id: &str,
    ) -> Option<(&mut Vec<FlowCard>, &mut Vec<FlowEdge>)> {
        if self.cards.iter().any(|c| c.id == member_id) {
            return Some((&mut self.cards, &mut self.edges));
        }
        let parent_id = self.parent_loop_id_of(member_id)?;
        let parent = self.get_card_mut(&parent_id)?;
        Some((&mut parent.inner_cards, &mut parent.inner_edges))
    }

    pub fn has_directed_path(&self, start_id: &str, target_id: &str) -> bool {
        if let Some((_, edges)) = self.scope_cards_and_edges(start_id) {
            has_directed_path_in(edges, start_id, target_id)
        } else {
            false
        }
    }

    pub fn would_create_cycle(&self, from_id: &str, to_id: &str) -> bool {
        if from_id == to_id {
            return true;
        }
        let Some((cards, edges)) = self.scope_cards_and_edges(from_id) else {
            return true;
        };
        if !cards.iter().any(|c| c.id == to_id) {
            return true;
        }
        has_directed_path_in(edges, to_id, from_id)
    }

    pub fn card_display_numbers(&self) -> std::collections::HashMap<String, usize> {
        use std::collections::{HashMap, HashSet};

        let flat = self.all_cards_flat();
        let mut numbers = HashMap::with_capacity(flat.len());
        let mut used = HashSet::with_capacity(flat.len());

        for card in &flat {
            if let Some(n) = card
                .id
                .strip_prefix("custom_")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&n| n > 0 && !used.contains(&n))
            {
                numbers.insert(card.id.clone(), n);
                used.insert(n);
            }
        }

        let mut next_fallback = 1usize;
        for card in &flat {
            if !numbers.contains_key(&card.id) {
                while used.contains(&next_fallback) {
                    next_fallback += 1;
                }
                numbers.insert(card.id.clone(), next_fallback);
                used.insert(next_fallback);
                next_fallback += 1;
            }
        }

        numbers
    }

    pub fn valid_link_candidates(&self, from_id: &str) -> Vec<LinkCandidate> {
        let numbers = self.card_display_numbers();
        let Some((cards, edges)) = self.scope_cards_and_edges(from_id) else {
            return Vec::new();
        };
        cards
            .iter()
            .filter(|c| {
                c.id != from_id
                    && !has_directed_path_in(edges, &c.id, from_id)
                    && !edges
                        .iter()
                        .any(|e| e.from_id == from_id && e.to_id == c.id)
            })
            .map(|c| LinkCandidate {
                number: numbers.get(&c.id).copied().unwrap_or(0),
                card_id: c.id.clone(),
                title: c.title.clone(),
            })
            .collect()
    }

    pub fn is_card_shared_session(&self, card_id: &str) -> bool {
        self.scope_cards_and_edges(card_id).is_some_and(|(_, edges)| {
            edges
                .iter()
                .any(|e| e.to_id == card_id && e.session_mode == LinkSessionMode::Continue)
        })
    }

    pub fn incoming_link_session_summary(&self, card_id: &str) -> Option<&'static str> {
        let (_, edges) = self.scope_cards_and_edges(card_id)?;
        let mut has_new = false;
        let mut has_continue = false;
        for edge in edges {
            if edge.to_id == card_id {
                match edge.session_mode {
                    LinkSessionMode::New => has_new = true,
                    LinkSessionMode::Continue => has_continue = true,
                }
            }
        }
        match (has_new, has_continue) {
            (true, false) => Some("New Session"),
            (false, true) => Some("Continue Session"),
            (true, true) => Some("New + Continue Session"),
            (false, false) => None,
        }
    }

    pub fn is_linking(&self) -> bool {
        self.linking_from_card_id.is_some()
    }

    pub fn is_selecting_link_session(&self) -> bool {
        self.linking_from_card_id.is_some() && self.linking_target_card_id.is_some()
    }

    pub fn cancel_linking(&mut self) {
        self.linking_from_card_id = None;
        self.linking_target_card_id = None;
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        self.link_candidates.clear();
    }

    fn open_link_session_prompt(
        &mut self,
        from_id: &str,
        target_id: &str,
        target_title: &str,
    ) -> CanvasAction {
        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.linking_from_card_id = Some(from_id.to_string());
        self.linking_target_card_id = Some(target_id.to_string());
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        let from_title = self
            .get_card(from_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| from_id.to_string());
        CanvasAction::StatusMessage(format!(
            "Link [{}] ──► [{}]: Continue Session or New Session (Esc to cancel)",
            from_title, target_title
        ))
    }

    fn prompt_link_session_or_error(
        &mut self,
        from_id: &str,
        to_id: &str,
        target_label: &str,
    ) -> CanvasAction {
        if self.would_create_cycle(from_id, to_id) {
            return self.link_rejected_action(from_id, to_id, target_label);
        }
        self.link_candidates.clear();
        self.open_link_session_prompt(from_id, to_id, target_label)
    }

    pub fn start_linking_or_auto_link(&mut self) -> CanvasAction {
        let Some(from_id) = self.selected_card_id.clone() else {
            return CanvasAction::StatusMessage("Select a card to link.".to_string());
        };
        let from_title = self
            .get_card(&from_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| from_id.clone());

        let candidates = self.valid_link_candidates(&from_id);
        if candidates.is_empty() {
            let scope_len = self
                .scope_cards_and_edges(&from_id)
                .map(|(cards, _)| cards.len())
                .unwrap_or(0);
            let has_cycle_blocked = self
                .scope_cards_and_edges(&from_id)
                .map(|(cards, _)| {
                    cards
                        .iter()
                        .any(|c| c.id != from_id && self.would_create_cycle(&from_id, &c.id))
                })
                .unwrap_or(false);
            if scope_len < 2 {
                let msg = if self.parent_loop_id_of(&from_id).is_some() {
                    "Need at least 2 cards inside Loop to link."
                } else {
                    "Need at least 2 cards to link."
                };
                return CanvasAction::StatusMessage(msg.to_string());
            } else if has_cycle_blocked {
                return CanvasAction::StatusMessage(format!(
                    "Cannot link [{}]: remaining cards are already linked or cycles are not allowed (DAG only)",
                    from_title
                ));
            }
            return CanvasAction::StatusMessage(format!(
                "Card [{}] is already linked to all valid cards.",
                from_title
            ));
        }

        if candidates.len() == 1 {
            let target_id = candidates[0].card_id.clone();
            let target_title = candidates[0].title.clone();
            self.link_candidates = candidates;
            return self.open_link_session_prompt(&from_id, &target_id, &target_title);
        }

        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.linking_from_card_id = Some(from_id);
        self.linking_target_card_id = None;
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_session_index = 0;
        self.link_candidates = candidates;
        CanvasAction::StatusMessage(format!(
            "Select target card number to link [{}] (Esc to cancel)",
            from_title
        ))
    }

    fn sync_link_selection_from_input(&mut self) {
        let trimmed = self.link_input.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Ok(num) = trimmed.parse::<usize>() {
            if let Some(exact) = self.link_candidates.iter().position(|c| c.number == num) {
                self.link_selected_index = exact;
                return;
            }
        }
        if let Some(prefix_idx) = self
            .link_candidates
            .iter()
            .position(|c| c.number.to_string().starts_with(trimmed))
        {
            self.link_selected_index = prefix_idx;
        }
    }

    pub fn confirm_link_selection(&mut self) -> CanvasAction {
        let Some(from_id) = self.linking_from_card_id.clone() else {
            return CanvasAction::None;
        };

        let trimmed = self.link_input.trim().to_string();
        let chosen = if !trimmed.is_empty() {
            let Ok(num) = trimmed.parse::<usize>() else {
                self.link_input.clear();
                return CanvasAction::StatusMessage(format!(
                    "Invalid card number [{}]. Pick one of the listed card numbers.",
                    trimmed
                ));
            };

            if let Some(cand) = self.link_candidates.iter().find(|c| c.number == num).cloned() {
                cand
            } else {
                let numbers = self.card_display_numbers();
                let matching_id = numbers
                    .into_iter()
                    .find(|(_, card_num)| *card_num == num)
                    .map(|(cid, _)| cid);
                self.link_input.clear();
                if let Some(cid) = matching_id {
                    let same_scope = self
                        .scope_cards_and_edges(&from_id)
                        .map(|(cards, _)| cards.iter().any(|c| c.id == cid))
                        .unwrap_or(false);
                    if !same_scope {
                        return CanvasAction::StatusMessage(format!(
                            "Cannot link to Card #{}: cards across Loop boundaries cannot be linked.",
                            num
                        ));
                    }
                    if self.would_create_cycle(&from_id, &cid) {
                        return CanvasAction::StatusMessage(format!(
                            "Cannot link to Card #{}: cycles are not allowed (DAG only)",
                            num
                        ));
                    }
                    return CanvasAction::StatusMessage(format!(
                        "Card #{} is already directly linked.",
                        num
                    ));
                }
                return CanvasAction::StatusMessage(format!(
                    "Card #{} is not a valid target.",
                    num
                ));
            }
        } else if let Some(cand) = self.link_candidates.get(self.link_selected_index).cloned() {
            cand
        } else {
            return CanvasAction::None;
        };

        self.link_candidates.clear();
        self.open_link_session_prompt(&from_id, &chosen.card_id, &chosen.title)
    }

    pub fn confirm_link_session(&mut self) -> CanvasAction {
        let Some(from_id) = self.linking_from_card_id.clone() else {
            return CanvasAction::None;
        };
        let Some(to_id) = self.linking_target_card_id.clone() else {
            return CanvasAction::None;
        };
        let target_label = self
            .get_card(&to_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| to_id.clone());
        let session_mode = if self.link_session_index == 0 {
            LinkSessionMode::Continue
        } else {
            LinkSessionMode::New
        };
        self.cancel_linking();
        self.try_link_action_with_session(&from_id, &to_id, &target_label, session_mode)
    }

    pub fn handle_link_popup_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> CanvasAction {
        if !self.is_linking() {
            return CanvasAction::None;
        }
        if self.is_selecting_link_session() {
            return match code {
                KeyCode::Esc => {
                    self.cancel_linking();
                    CanvasAction::StatusMessage("Link cancelled".to_string())
                }
                KeyCode::Enter => self.confirm_link_session(),
                KeyCode::Up | KeyCode::Left => {
                    self.link_session_index = 0;
                    CanvasAction::None
                }
                KeyCode::Down | KeyCode::Right => {
                    self.link_session_index = 1;
                    CanvasAction::None
                }
                KeyCode::Char('1') | KeyCode::Char('c') | KeyCode::Char('C')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.link_session_index = 0;
                    CanvasAction::None
                }
                KeyCode::Char('2') | KeyCode::Char('n') | KeyCode::Char('N')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.link_session_index = 1;
                    CanvasAction::None
                }
                _ => CanvasAction::None,
            };
        }
        match code {
            KeyCode::Esc => {
                self.cancel_linking();
                CanvasAction::StatusMessage("Link cancelled".to_string())
            }
            KeyCode::Enter => self.confirm_link_selection(),
            KeyCode::Up => {
                self.link_input.clear();
                self.link_selected_index = self.link_selected_index.saturating_sub(1);
                CanvasAction::None
            }
            KeyCode::Down => {
                self.link_input.clear();
                if self.link_selected_index + 1 < self.link_candidates.len() {
                    self.link_selected_index += 1;
                }
                CanvasAction::None
            }
            KeyCode::Backspace => {
                self.link_input.pop();
                self.sync_link_selection_from_input();
                CanvasAction::None
            }
            KeyCode::Char(c) if c.is_ascii_digit() && modifiers.is_empty() => {
                self.link_input.push(c);
                self.sync_link_selection_from_input();
                CanvasAction::None
            }
            _ => CanvasAction::None,
        }
    }

    fn link_rejected_action(&self, from_id: &str, to_id: &str, target_label: &str) -> CanvasAction {
        let same_scope = self
            .scope_cards_and_edges(from_id)
            .map(|(cards, _)| cards.iter().any(|c| c.id == to_id))
            .unwrap_or(false);
        if !same_scope && from_id != to_id {
            CanvasAction::StatusMessage(format!(
                "Cannot link [{}] ──► [{}]: cannot link across Loop boundary",
                from_id, target_label
            ))
        } else {
            CanvasAction::StatusMessage(format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, target_label
            ))
        }
    }

    fn try_link_action_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        target_label: &str,
        session_mode: LinkSessionMode,
    ) -> CanvasAction {
        if self
            .connect_with_session(from_id, to_id, session_mode)
            .is_some()
        {
            CanvasAction::StatusMessage(format!(
                "Linked [{}] ──► [{}] ({})",
                from_id,
                target_label,
                session_mode.label()
            ))
        } else {
            self.link_rejected_action(from_id, to_id, target_label)
        }
    }

    pub fn connect_with_session(
        &mut self,
        from_id: &str,
        to_id: &str,
        session_mode: LinkSessionMode,
    ) -> Option<String> {
        if self.would_create_cycle(from_id, to_id) {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        {
            let (_, edges) = self.scope_cards_and_edges_mut(from_id)?;
            if let Some(existing) = edges
                .iter_mut()
                .find(|e| e.from_id == from_id && e.to_id == to_id)
            {
                existing.session_mode = session_mode;
            } else {
                edges.push(FlowEdge::new_with_session(
                    eid.clone(),
                    from_id,
                    to_id,
                    session_mode,
                ));
            }
        }
        self.finalize_graph_change();
        Some(eid)
    }

    pub fn connect(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        if self.would_create_cycle(from_id, to_id) {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        {
            let (_, edges) = self.scope_cards_and_edges_mut(from_id)?;
            if !edges.iter().any(|e| e.from_id == from_id && e.to_id == to_id) {
                edges.push(FlowEdge::new(eid.clone(), from_id, to_id));
            }
        }
        self.finalize_graph_change();
        Some(eid)
    }

    pub fn link(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        self.connect(from_id, to_id)
    }

    pub fn toggle_selected_card_kind(&mut self) -> Option<CardKind> {
        let sel_id = self.selected_card_id.clone()?;
        let new_kind = {
            let card = self.get_card_mut(&sel_id)?;
            card.toggle_card_kind()
        };
        self.finalize_graph_change();
        Some(new_kind)
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let sel_id = self.selected_card_id.clone()?;
        let new_kind = {
            let card = self.get_card_mut(&sel_id)?;
            card.set_card_kind(kind)
        };
        self.finalize_graph_change();
        Some(new_kind)
    }

    pub fn add_if_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_custom_card_with_kind(prompt, CardKind::Condition, payload_kind)
    }

    pub fn add_condition_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_if_card(prompt, payload_kind)
    }

    pub fn add_loop_card(&mut self, prompt: &str, payload_kind: CardPayloadKind) -> String {
        self.add_custom_card_with_kind(prompt, CardKind::Loop, payload_kind)
    }

    pub fn add_custom_card_with_kind(
        &mut self,
        prompt: &str,
        card_kind: CardKind,
        payload_kind: CardPayloadKind,
    ) -> String {
        let (num, id) = self.next_custom_card();
        let title = match card_kind {
            CardKind::Task => format!("Task {}", num),
            CardKind::Condition => format!("If {}", num),
            CardKind::Loop => format!("Loop {}", num),
        };
        let count = self.cards.len() as u16;
        let x = (8 + (count % 3) * 34).min(110);
        let y = (4 + (count / 3) * 8).min(30);

        let execution_kind = ExecutionKind::Parallel;

        let mut card = FlowCard::new(
            id.clone(),
            title,
            card_kind.badge(),
            card_kind.default_icon(),
            execution_kind,
            prompt.to_string(),
            "",
            x,
            y,
        )
        .with_card_kind(card_kind)
        .with_payload_kind(payload_kind);

        card.prompt = prompt.to_string();

        self.cards.push(card);
        self.selected_card_id = Some(id.clone());
        self.finalize_graph_change();
        id
    }

    pub fn add_custom_card(&mut self) -> String {
        self.add_custom_card_with_details("", ExecutionKind::Parallel)
    }

    pub fn disconnect_outgoing(&mut self, card_id: &str) -> bool {
        let removed = {
            let Some((_, edges)) = self.scope_cards_and_edges_mut(card_id) else {
                return false;
            };
            let before_count = edges.len();
            // Disconnect/unlink only on right-side cards (outgoing edges from this card)
            edges.retain(|e| e.from_id != card_id);
            edges.len() < before_count
        };

        if removed {
            self.finalize_graph_change();
        }
        removed
    }

    pub fn unlink_outgoing(&mut self, card_id: &str) -> bool {
        self.disconnect_outgoing(card_id)
    }

    pub fn disconnect_card(&mut self, card_id: &str) -> bool {
        self.disconnect_outgoing(card_id)
    }

    pub fn disconnect_all(&mut self) {
        if !self.edges.is_empty() {
            self.edges.clear();
            self.finalize_graph_change();
        }
    }

    pub fn unlink_all(&mut self) {
        self.disconnect_all();
    }

    pub fn disconnect_selected(&mut self) -> Option<(String, bool)> {
        // Disconnect/unlink only works on currently selected card, on its right-side cards only
        if let Some(sel_id) = self.selected_card_id.clone() {
            let title = self.get_card(&sel_id).map(|c| c.title.clone()).unwrap_or_else(|| sel_id.clone());
            let removed = self.disconnect_outgoing(&sel_id);
            Some((title, removed))
        } else {
            None
        }
    }

    pub fn unlink_selected(&mut self) -> Option<(String, bool)> {
        self.disconnect_selected()
    }

    pub fn start_renaming_selected(&mut self) -> bool {
        let Some(sel_id) = self.selected_card_id.clone() else {
            return false;
        };
        if let Some(title) = self.get_card(&sel_id).map(|c| c.title.clone()) {
            self.cancel_linking();
            self.ensure_selected_visible();
            self.rename_input = title;
            self.renaming_card_id = Some(sel_id);
            return true;
        }
        false
    }

    pub fn confirm_rename(&mut self) -> Option<String> {
        if let Some(ref card_id) = self.renaming_card_id.clone() {
            let new_title = self.rename_input.trim().to_string();
            if !new_title.is_empty() {
                if let Some(card) = self.get_card_mut(card_id) {
                    card.title = new_title.clone();
                }
            }
            self.renaming_card_id = None;
            self.rename_input.clear();
            return Some(new_title);
        }
        None
    }

    pub fn cancel_rename(&mut self) {
        self.renaming_card_id = None;
        self.rename_input.clear();
    }

    pub fn is_renaming(&self) -> bool {
        self.renaming_card_id.is_some()
    }

    pub fn start_renaming_flow(&mut self) -> bool {
        self.cancel_linking();
        self.renaming_flow = true;
        self.flow_rename_input = self.flow_name.clone();
        true
    }

    pub fn confirm_rename_flow(&mut self) -> Option<String> {
        if self.renaming_flow {
            let new_name = self.flow_rename_input.trim().to_string();
            if !new_name.is_empty() {
                self.flow_name = new_name.clone();
            }
            self.renaming_flow = false;
            self.flow_rename_input.clear();
            return Some(self.flow_name.clone());
        }
        None
    }

    pub fn cancel_rename_flow(&mut self) {
        self.renaming_flow = false;
        self.flow_rename_input.clear();
    }

    pub fn is_renaming_flow(&self) -> bool {
        self.renaming_flow
    }

    pub fn rename_flow(&mut self, new_name: &str) -> String {
        let trimmed = new_name.trim();
        if !trimmed.is_empty() {
            self.flow_name = trimmed.to_string();
        }
        self.flow_name.clone()
    }
}

pub fn is_file_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    let extensions = [
        ".py", ".js", ".ts", ".mjs", ".cjs", ".jsx", ".tsx",
        ".sh", ".bash", ".rs", ".go", ".rb", ".json", ".toml",
        ".yaml", ".yml", ".html", ".css", ".sql", ".c", ".cpp",
        ".h", ".md", ".txt",
    ];
    if extensions.iter().any(|ext| lower.ends_with(ext)) {
        return true;
    }
    std::path::Path::new(token).exists()
}

pub fn extract_files_from_text(text: &str) -> Vec<String> {
    let mut files = Vec::new();
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|s| s.trim_matches(|p: char| p == '\'' || p == '"' || p == '(' || p == ')' || p == '[' || p == ']' || p == '>' || p == '<'))
        .filter(|s| !s.is_empty())
        .collect();

    for token in tokens {
        if is_file_token(token) && !files.contains(&token.to_string()) {
            files.push(token.to_string());
        }
    }
    files
}

pub fn is_only_files(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return false;
    }
    words.iter().all(|w| {
        let clean = w.trim_matches(|c: char| c == ',' || c == ';' || c == '\'' || c == '"');
        is_file_token(clean)
    })
}

impl AgentFlowCanvas {
    pub fn rename_selected(&mut self, new_title: &str) -> Option<String> {
        if let Some(ref sel_id) = self.selected_card_id.clone() {
            let trimmed = new_title.trim();
            if !trimmed.is_empty() {
                if let Some(card) = self.get_card_mut(sel_id) {
                    card.title = trimmed.to_string();
                    return Some(card.title.clone());
                }
            }
        }
        None
    }

    pub fn start_editing_selected(&mut self) -> bool {
        let Some(sel_id) = self.selected_card_id.clone() else {
            return false;
        };
        let initial = self.get_card(&sel_id).map(|card| {
            if !card.prompt.is_empty() {
                card.prompt.clone()
            } else if !card.files.is_empty() {
                format!("Run {}", card.files.join(" "))
            } else {
                card.policy.clone()
            }
        });
        if let Some(val) = initial {
            self.cancel_linking();
            self.ensure_selected_visible();
            self.edit_input = val;
            self.editing_card_id = Some(sel_id);
            return true;
        }
        false
    }

    pub fn confirm_edit(&mut self) -> Option<String> {
        if let Some(ref card_id) = self.editing_card_id.clone() {
            let val = self.edit_input.trim().to_string();
            let final_prompt = if val.starts_with("Run ") || val.starts_with("run ") {
                val.clone()
            } else if is_only_files(&val) {
                format!("Run {}", val)
            } else {
                val.clone()
            };

            let extracted_files = extract_files_from_text(&final_prompt);

            if let Some(card) = self.get_card_mut(card_id) {
                card.prompt = final_prompt.clone();
                card.policy = final_prompt.clone();
                card.files = extracted_files;

                if final_prompt.starts_with("Run ") || final_prompt.starts_with("run ") {
                    if card.files.len() == 1 && card.files[0].ends_with(".py") {
                        card.payload_kind = CardPayloadKind::Python;
                    } else {
                        card.payload_kind = CardPayloadKind::Program;
                    }
                } else if !card.files.is_empty() {
                    card.payload_kind = CardPayloadKind::Prompt;
                } else {
                    card.payload_kind = CardPayloadKind::Prompt;
                }
            }
            self.editing_card_id = None;
            self.edit_input.clear();
            return Some(final_prompt);
        }
        None
    }

    pub fn cancel_edit(&mut self) {
        self.editing_card_id = None;
        self.edit_input.clear();
    }

    pub fn is_editing(&self) -> bool {
        self.editing_card_id.is_some()
    }

    pub fn scan_workspace_files() -> Vec<String> {
        let mut files = Vec::new();
        let valid_extensions = [
            "py", "js", "ts", "mjs", "cjs", "jsx", "tsx",
            "sh", "bash", "rs", "go", "rb", "json", "toml",
            "yaml", "yml", "html", "css", "sql", "c", "cpp", "h", "md", "txt",
        ];

        if let Ok(entries) = std::fs::read_dir(".") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if !fname.starts_with('.') {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            if valid_extensions.contains(&ext) {
                                files.push(fname.to_string());
                            }
                        }
                    }
                }
            }
        }
        files.sort();
        if files.is_empty() {
            files = vec![
                "script.py".to_string(),
                "server.js".to_string(),
                "index.ts".to_string(),
                "run.sh".to_string(),
            ];
        }
        files
    }

    pub fn cycle_file_or_toggle(&mut self) {
        let files = Self::scan_workspace_files();
        if files.is_empty() {
            return;
        }

        let input = self.edit_input.trim_start();
        if input.is_empty() {
            self.edit_input = format!("Run {}", files[0]);
            return;
        }

        // If input starts with "Run "
        if let Some(rest) = input.strip_prefix("Run ") {
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if self.edit_input.ends_with(' ') {
                // User pressed space: append next available file not yet in tokens
                let next_file = files.iter().find(|f| !tokens.contains(&f.as_str())).unwrap_or(&files[0]);
                self.edit_input = format!("Run {} {}", rest.trim(), next_file);
            } else if tokens.is_empty() {
                self.edit_input = format!("Run {}", files[0]);
            } else {
                // Cycle the last token
                let last_token = tokens[tokens.len() - 1];
                let current_idx = files.iter().position(|f| f == last_token);
                let next_idx = match current_idx {
                    Some(i) => (i + 1) % files.len(),
                    None => 0,
                };
                let prefix = if tokens.len() > 1 {
                    format!("Run {} ", tokens[..tokens.len() - 1].join(" "))
                } else {
                    "Run ".to_string()
                };
                self.edit_input = format!("{}{}", prefix, files[next_idx]);
            }
        } else if is_only_files(input) {
            let current_idx = files.iter().position(|f| f == input);
            let next_idx = match current_idx {
                Some(i) => (i + 1) % files.len(),
                None => 0,
            };
            self.edit_input = format!("Run {}", files[next_idx]);
        } else {
            // It's a custom prompt
            if self.edit_input.ends_with(' ') {
                self.edit_input.push_str(&files[0]);
            } else {
                let words: Vec<&str> = self.edit_input.split_whitespace().collect();
                if let Some(last) = words.last() {
                    if is_file_token(last) {
                        let current_idx = files.iter().position(|f| f == *last);
                        let next_idx = match current_idx {
                            Some(i) => (i + 1) % files.len(),
                            None => 0,
                        };
                        let prefix = words[..words.len() - 1].join(" ");
                        if prefix.is_empty() {
                            self.edit_input = format!("Run {}", files[next_idx]);
                        } else {
                            self.edit_input = format!("{} {}", prefix, files[next_idx]);
                        }
                    } else {
                        self.edit_input.push(' ');
                        self.edit_input.push_str(&files[0]);
                    }
                }
            }
        }
    }

    pub fn cycle_python_file_or_toggle(&mut self) {
        self.cycle_file_or_toggle();
    }

    /// Attempts to delete the selected card. Blocks deleting the last inner card inside a Loop.
    pub fn try_delete_selected(&mut self) -> Result<String, String> {
        self.cancel_linking();
        let Some(sel_id) = self.selected_card_id.clone() else {
            return Err("No card selected to remove.".to_string());
        };

        if let Some(parent_id) = self.parent_loop_id_of(&sel_id) {
            if let Some(parent) = self.get_card_mut(&parent_id) {
                if parent.inner_cards.len() <= 1 {
                    return Err("Loop must contain at least 1 card.".to_string());
                }
                parent
                    .inner_edges
                    .retain(|e| e.from_id != sel_id && e.to_id != sel_id);
                parent.inner_cards.retain(|c| c.id != sel_id);
                self.selected_card_id = parent
                    .inner_cards
                    .first()
                    .map(|c| c.id.clone())
                    .or(Some(parent_id));
                self.finalize_graph_change();
                return Ok("Removed card from Loop".to_string());
            }
        }

        self.edges
            .retain(|e| e.from_id != sel_id && e.to_id != sel_id);
        self.cards.retain(|c| c.id != sel_id);
        self.selected_card_id = self.cards.first().map(|c| c.id.clone());

        self.finalize_graph_change();
        Ok("Removed card and connections".to_string())
    }

    pub fn delete_selected(&mut self) {
        let _ = self.try_delete_selected();
    }

    pub fn handle_mouse_down(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        self.viewport_width.set(area.width);
        self.viewport_height.set(area.height);

        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let max_w = area.width as usize;
        let max_h = area.height as usize;

        if self.is_linking() {
            let item_count = if self.is_selecting_link_session() {
                2
            } else {
                self.link_candidates.len()
            };
            let (px, py, pw, ph, list_start_y) =
                link_popup_geometry(max_w, max_h, item_count);
            let ux = rel_x as usize;
            let uy = rel_y as usize;
            if ux >= px && ux < px + pw && uy >= py && uy < py + ph {
                if self.is_selecting_link_session() {
                    if uy >= list_start_y && uy < py + ph - 2 {
                        let clicked_idx = uy - list_start_y;
                        if clicked_idx < 2 {
                            self.link_session_index = clicked_idx;
                            return self.confirm_link_session();
                        }
                    }
                    return CanvasAction::None;
                }
                let max_visible = ph.saturating_sub(6);
                let scroll = link_popup_scroll_offset(self.link_selected_index, max_visible);
                if uy >= list_start_y && uy < py + ph - 2 {
                    let clicked_idx = scroll + (uy - list_start_y);
                    if clicked_idx < self.link_candidates.len() {
                        self.link_selected_index = clicked_idx;
                        self.link_input.clear();
                        return self.confirm_link_selection();
                    }
                }
                return CanvasAction::None;
            }
            self.cancel_linking();
        }

        // Card bar actions click hit-testing
        if max_h >= 4 && (rel_y as usize) == max_h.saturating_sub(2) {
            let card_prefix_len = "Card Bar: ".len() as u16;
            let mut bx = 2u16 + card_prefix_len;
            let is_card_running = self.selected_card().map(|c| matches!(c.status, CardStatus::Running { .. })).unwrap_or(false);
            let run_card_label = if is_card_running { "Running Card..." } else { "Run Card (Enter)" };
            let mut bottom_actions = vec![
                "Edit (e)",
                "Rename Card (F2)",
                "Delete Card (x)",
                "Kind (k)",
                "Link (l)",
                "Unlink (u)",
                run_card_label,
            ];
            if self.selected_loop_target_id().is_some() {
                bottom_actions.push("+ Inner (m)");
            }
            for (idx, label) in bottom_actions.iter().enumerate() {
                let btn_len = (label.len() + 3) as u16; // "[label] "
                if rel_x >= bx && rel_x < bx + btn_len {
                    match idx {
                        0 => {
                            if self.start_editing_selected() {
                                return CanvasAction::StatusMessage("Editing card: write prompt or choose python file (<Enter> save, <Tab> .py, <Esc> cancel)".to_string());
                            } else {
                                return CanvasAction::StatusMessage("Select a card to edit.".to_string());
                            }
                        }
                        1 => {
                            if self.start_renaming_selected() {
                                return CanvasAction::StatusMessage("Type new card name, press <Enter> to save, <Esc> to cancel".to_string());
                            } else {
                                return CanvasAction::StatusMessage("Select a card to rename.".to_string());
                            }
                        }
                        2 => {
                            match self.try_delete_selected() {
                                Ok(_) => return CanvasAction::StatusMessage("Removed card/wire from Canvas".to_string()),
                                Err(err) => return CanvasAction::StatusMessage(err),
                            }
                        }
                        3 => {
                            if let Some(kind) = self.toggle_selected_card_kind() {
                                let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                                return CanvasAction::StatusMessage(format!("Card [{}] kind toggled to {}", title, kind.status_display()));
                            }
                        }
                        4 => {
                            return self.start_linking_or_auto_link();
                        }
                        5 => {
                            if let Some((title, removed)) = self.disconnect_selected() {
                                if removed {
                                    return CanvasAction::StatusMessage(format!("Unlinked right-side cards from [{}].", title));
                                } else {
                                    return CanvasAction::StatusMessage(format!("Card [{}] has no right-side connections to unlink.", title));
                                }
                            }
                            return CanvasAction::StatusMessage("Select a card to unlink its right-side cards.".to_string());
                        }
                        6 => {
                            return self.run_selected_card();
                        }
                        7 => {
                            if self.add_inner_card_for_selection().is_some() {
                                return CanvasAction::StatusMessage("Added inner card to Loop".to_string());
                            }
                            return CanvasAction::StatusMessage("Select a Loop card to add an inner card.".to_string());
                        }
                        _ => {}
                    }
                    return CanvasAction::None;
                }
                bx += btn_len;
            }
        }

        // Toolbar Click Hit-Testing (Word-Wrapped Flow Bar)
        let (toolbar_buttons, sep_y) = self.toolbar_button_layout(area.width, area.height);
        for (bx, by, text, idx) in toolbar_buttons {
            let btn_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
            if rel_y == by && rel_x >= bx && rel_x < bx + btn_w + 2 {
                match idx {
                    0 => {
                        self.start_pipeline();
                        return CanvasAction::StatusMessage("Flow run started!".to_string());
                    }
                    1 => {
                        let (_, inside_loop) = self.add_custom_card_for_context();
                        let msg = if inside_loop {
                            "Added inner card to Loop"
                        } else {
                            "Added new card to Flow Canvas"
                        };
                        return CanvasAction::StatusMessage(msg.to_string());
                    }
                    2 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Condition) {
                            let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                            return CanvasAction::StatusMessage(format!("Card [{}] set to {}", title, kind.status_display()));
                        } else {
                            let id = self.add_condition_card("", CardPayloadKind::Prompt);
                            return CanvasAction::StatusMessage(format!("Added If card [{}]", id));
                        }
                    }
                    3 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Loop) {
                            let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                            return CanvasAction::StatusMessage(format!("Card [{}] set to {}", title, kind.status_display()));
                        } else {
                            let id = self.add_loop_card("", CardPayloadKind::Prompt);
                            return CanvasAction::StatusMessage(format!("Added Loop card [{}]", id));
                        }
                    }
                    4 => return self.zoom_in(),
                    5 => return self.zoom_out(),
                    6 => return self.reset_zoom(),
                    7 => return self.rearrange_cards(),
                    8 => {
                        return self.delete_flow();
                    }
                    _ => {}
                }
                return CanvasAction::None;
            }
        }

        // Scrollbar Click Hit-Testing
        let m = self.scroll_metrics_for(area.width, area.height);
        if area.width >= 12 && area.height >= 7 {
            if rel_x == m.vbar_x && rel_y >= m.content_top && rel_y < m.hbar_y {
                if rel_y == m.content_top {
                    self.scroll_y = self.scroll_y.saturating_sub(4);
                } else if rel_y + 1 == m.hbar_y {
                    self.scroll_y = (self.scroll_y + 4).min(m.max_scroll_y);
                } else {
                    self.scroll_y = scroll_from_track_pos(
                        rel_y,
                        m.content_top + 1,
                        m.hbar_y.saturating_sub(2),
                        m.max_scroll_y,
                    );
                    self.drag_state = DragState::VScrollbar;
                }
                return CanvasAction::None;
            }
            if rel_y == m.hbar_y && rel_x < m.vbar_x {
                if rel_x == 0 {
                    self.scroll_x = self.scroll_x.saturating_sub(8);
                } else if rel_x + 1 == m.vbar_x {
                    self.scroll_x = (self.scroll_x + 8).min(m.max_scroll_x);
                } else {
                    self.scroll_x = scroll_from_track_pos(
                        rel_x,
                        1,
                        m.vbar_x.saturating_sub(2),
                        m.max_scroll_x,
                    );
                    self.drag_state = DragState::HScrollbar;
                }
                return CanvasAction::None;
            }
            if rel_x == m.vbar_x && rel_y == m.hbar_y {
                return CanvasAction::None;
            }
        }

        if rel_y < m.content_top || (sep_y < m.content_top && rel_y <= sep_y) {
            return CanvasAction::None;
        }

        if rel_y >= m.hbar_y || rel_x >= m.vbar_x {
            return CanvasAction::None;
        }

        let eff_sx = self.scroll_x.min(m.max_scroll_x);
        let eff_sy = self.scroll_y.min(m.max_scroll_y);
        let wx = rel_x + eff_sx;
        let wy = rel_y + eff_sy;

        // 1. Check if clicking a Loop expand/collapse button `[▾ Alt+z]` / `[▸ Alt+z]`
        if let Some(loop_id) = find_clicked_loop_toggle(&self.cards, wx, wy) {
            self.cancel_rename();
            self.cancel_rename_flow();
            self.cancel_edit();
            if let Some(collapsed) = self.toggle_loop_collapse(&loop_id) {
                let title = self
                    .get_card(&loop_id)
                    .map(|c| c.title.as_str())
                    .unwrap_or("Loop");
                let msg = if collapsed {
                    format!("Collapsed Loop [{}]", title)
                } else {
                    format!("Expanded Loop [{}]", title)
                };
                return CanvasAction::StatusMessage(msg);
            }
        }

        // 2. Check if clicking on an Output Port `●` to initiate connection dragging (inner cards first)
        if let Some((from_id, from_title, start)) = find_clicked_output_port(&self.cards, wx, wy) {
            self.drag_state = DragState::Connecting {
                from_id: from_id.clone(),
                start,
                current: (wx, wy),
            };
            self.selected_card_id = Some(from_id);
            return CanvasAction::StatusMessage(format!("Linking wire from [{}] (drag to input port)", from_title));
        }

        // 2. Check if clicking inside a Card to initiate dragging, selection, or double-click edit
        let clicked = find_clicked_card(&self.cards, wx, wy);
        if let Some((id, clicked_header, grab_offset)) = clicked {
            let was_already_selected = self.selected_card_id.as_deref() == Some(&id);
            self.selected_card_id = Some(id.clone());

            let now = std::time::Instant::now();
            let is_double_click = if let (Some(ref last_id), Some(last_time)) = (&self.last_clicked_card_id, self.last_click_time) {
                last_id == &id && now.duration_since(last_time).as_millis() < 500
            } else {
                false
            };
            self.last_clicked_card_id = Some(id.clone());
            self.last_click_time = Some(now);

            if is_double_click {
                self.start_editing_selected();
                return CanvasAction::StatusMessage("Editing card: write prompt or choose python file (<Enter> save, <Tab> .py, <Esc> cancel)".to_string());
            }

            if was_already_selected && clicked_header {
                self.start_renaming_selected();
                return CanvasAction::StatusMessage("Type new card name, press <Enter> to save, <Esc> to cancel".to_string());
            }
            self.drag_state = DragState::Card {
                card_id: id,
                offset_x: grab_offset.0,
                offset_y: grab_offset.1,
            };
            return CanvasAction::None;
        }

        // Click on blank canvas deselects card and cancels rename & edit
        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.selected_card_id = None;
        CanvasAction::None
    }

    pub fn handle_mouse_drag(&mut self, col: u16, row: u16, area: Rect) {
        self.viewport_width.set(area.width);
        self.viewport_height.set(area.height);

        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let m = self.scroll_metrics_for(area.width, area.height);
        let eff_sx = self.scroll_x.min(m.max_scroll_x);
        let eff_sy = self.scroll_y.min(m.max_scroll_y);
        let wx = rel_x + eff_sx;
        let wy = rel_y + eff_sy;

        match self.drag_state {
            DragState::VScrollbar => {
                self.scroll_y = scroll_from_track_pos(
                    rel_y,
                    m.content_top + 1,
                    m.hbar_y.saturating_sub(2),
                    m.max_scroll_y,
                );
            }
            DragState::HScrollbar => {
                self.scroll_x = scroll_from_track_pos(
                    rel_x,
                    1,
                    m.vbar_x.saturating_sub(2),
                    m.max_scroll_x,
                );
            }
            DragState::Card { ref card_id, offset_x, offset_y } => {
                let id = card_id.clone();
                let zoom = self.zoom_level;
                if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
                    let new_x = wx.saturating_sub(offset_x).max(1);
                    let new_y = wy.saturating_sub(offset_y).max(2);
                    let max_x = area.width.max(eff_sx + m.view_w).saturating_sub(card.width).max(1);
                    let max_y = area.height.max(eff_sy + m.view_bot + 3).saturating_sub(card.height + 3).max(2);
                    let clamped_x = new_x.min(max_x);
                    let clamped_y = new_y.min(max_y);
                    let dx = clamped_x as i32 - card.x as i32;
                    let dy = clamped_y as i32 - card.y as i32;
                    translate_card_recursive(card, dx, dy, zoom);
                } else if let Some(parent_id) = self.parent_loop_id_of(&id) {
                    if let Some(parent_loop) = self.get_card_mut(&parent_id) {
                        if let Some(inner) = parent_loop.inner_cards.iter_mut().find(|c| c.id == id) {
                            let new_x = wx.saturating_sub(offset_x).max(1);
                            let new_y = wy.saturating_sub(offset_y).max(2);
                            let dx = new_x as i32 - inner.x as i32;
                            let dy = new_y as i32 - inner.y as i32;
                            translate_card_recursive(inner, dx, dy, zoom);
                        }
                        clamp_inner_card_to_loop(parent_loop, &id, zoom);
                    }
                }
            }
            DragState::Connecting { ref mut current, .. } => {
                *current = (wx, wy);
            }
            DragState::None => {}
        }
    }

    pub fn handle_mouse_up(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let m = self.scroll_metrics_for(area.width, area.height);
        let wx = rel_x + self.scroll_x.min(m.max_scroll_x);
        let wy = rel_y + self.scroll_y.min(m.max_scroll_y);

        match self.drag_state.clone() {
            DragState::Connecting { from_id, .. } => {
                self.drag_state = DragState::None;
                // Check if dropped onto another card or its input port (inner cards first)
                if let Some((target_id, target_title)) =
                    find_drop_target_card(&self.cards, &from_id, wx, wy)
                {
                    return self.prompt_link_session_or_error(&from_id, &target_id, &target_title);
                }
            }
            DragState::Card { .. } | DragState::VScrollbar | DragState::HScrollbar => {
                self.drag_state = DragState::None;
            }
            DragState::None => {}
        }

        CanvasAction::None
    }

    pub fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> CanvasAction {
        if self.is_renaming_flow() {
            match code {
                KeyCode::Esc => {
                    self.cancel_rename_flow();
                    return CanvasAction::StatusMessage("Flow rename cancelled".to_string());
                }
                KeyCode::Enter => {
                    if let Some(new_name) = self.confirm_rename_flow() {
                        return CanvasAction::StatusMessage(format!("Renamed flow to [{}]", new_name));
                    }
                    return CanvasAction::None;
                }
                KeyCode::Backspace => {
                    self.flow_rename_input.pop();
                    return CanvasAction::None;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.flow_rename_input.push(c);
                    return CanvasAction::None;
                }
                _ => return CanvasAction::None,
            }
        }

        if self.is_renaming() {
            match code {
                KeyCode::Esc => {
                    self.cancel_rename();
                    return CanvasAction::StatusMessage("Card rename cancelled".to_string());
                }
                KeyCode::Enter => {
                    if let Some(new_title) = self.confirm_rename() {
                        return CanvasAction::StatusMessage(format!("Renamed card to [{}]", new_title));
                    }
                    return CanvasAction::None;
                }
                KeyCode::Backspace => {
                    self.rename_input.pop();
                    return CanvasAction::None;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.rename_input.push(c);
                    return CanvasAction::None;
                }
                _ => return CanvasAction::None,
            }
        }

        if self.is_editing() {
            match code {
                KeyCode::Esc => {
                    self.cancel_edit();
                    return CanvasAction::StatusMessage("Editing cancelled".to_string());
                }
                KeyCode::Enter => {
                    if let Some(val) = self.confirm_edit() {
                        return CanvasAction::StatusMessage(format!("Updated card prompt/file to [{}]", val));
                    }
                    return CanvasAction::None;
                }
                KeyCode::Backspace => {
                    self.edit_input.pop();
                    return CanvasAction::None;
                }
                KeyCode::Tab => {
                    self.cycle_python_file_or_toggle();
                    return CanvasAction::None;
                }
                KeyCode::Char(c) if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                    self.edit_input.push(c);
                    return CanvasAction::None;
                }
                _ => return CanvasAction::None,
            }
        }

        if self.is_linking() {
            return self.handle_link_popup_key(code, modifiers);
        }

        match code {
            KeyCode::Esc => {
                self.drag_state = DragState::None;
                self.selected_card_id = None;
                CanvasAction::None
            }
            KeyCode::Char('z') | KeyCode::Char('Z') if modifiers == KeyModifiers::ALT => {
                if let Some((loop_id, collapsed)) = self.toggle_selected_loop_collapse() {
                    let title = self
                        .get_card(&loop_id)
                        .map(|c| c.title.as_str())
                        .unwrap_or("Loop");
                    let msg = if collapsed {
                        format!("Collapsed Loop [{}]", title)
                    } else {
                        format!("Expanded Loop [{}]", title)
                    };
                    return CanvasAction::StatusMessage(msg);
                }
                CanvasAction::None
            }
            KeyCode::Tab if modifiers.contains(KeyModifiers::SHIFT) => {
                self.select_prev_card();
                CanvasAction::None
            }
            KeyCode::Tab => {
                self.select_next_card();
                CanvasAction::None
            }
            KeyCode::BackTab => {
                self.select_prev_card();
                CanvasAction::None
            }
            KeyCode::Char(' ') => {
                // Toggle grab / drop of selected card
                if matches!(self.drag_state, DragState::Card { .. }) {
                    self.drag_state = DragState::None;
                    CanvasAction::StatusMessage("Card dropped".to_string())
                } else if let Some(ref sel_id) = self.selected_card_id {
                    self.drag_state = DragState::Card {
                        card_id: sel_id.clone(),
                        offset_x: 2,
                        offset_y: 1,
                    };
                    CanvasAction::StatusMessage("Card grabbed! Use arrow keys to move, Space/Enter to drop".to_string())
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Enter => {
                if matches!(self.drag_state, DragState::Card { .. }) {
                    self.drag_state = DragState::None;
                    CanvasAction::StatusMessage("Card dropped".to_string())
                } else {
                    self.run_selected_card()
                }
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right => {
                if matches!(self.drag_state, DragState::Card { .. }) {
                    if let Some(ref id) = self.selected_card_id.clone() {
                        let delta = if modifiers.contains(KeyModifiers::SHIFT) { 3i32 } else { 1i32 };
                        let (raw_dx, raw_dy) = match code {
                            KeyCode::Up => (0, -delta),
                            KeyCode::Down => (0, delta),
                            KeyCode::Left => (-delta, 0),
                            KeyCode::Right => (delta, 0),
                            _ => (0, 0),
                        };
                        let zoom = self.zoom_level;
                        let max_w = self.viewport_width.get().saturating_sub(6).max(40);
                        let max_h = self.viewport_height.get().saturating_sub(6).max(20);
                        if let Some(card) = self.cards.iter_mut().find(|c| c.id == *id) {
                            let target_x = ((card.x as i32 + raw_dx).max(1) as u16).min(max_w);
                            let target_y = ((card.y as i32 + raw_dy).max(2) as u16).min(max_h);
                            let dx = target_x as i32 - card.x as i32;
                            let dy = target_y as i32 - card.y as i32;
                            translate_card_recursive(card, dx, dy, zoom);
                        } else if let Some(parent_id) = self.parent_loop_id_of(id) {
                            if let Some(parent_loop) = self.get_card_mut(&parent_id) {
                                if let Some(inner) = parent_loop.inner_cards.iter_mut().find(|c| c.id == *id) {
                                    translate_card_recursive(inner, raw_dx, raw_dy, zoom);
                                }
                                clamp_inner_card_to_loop(parent_loop, id, zoom);
                            }
                        }
                    }
                } else {
                    self.select_card_in_direction(code);
                }
                CanvasAction::None
            }
            KeyCode::Char('+') | KeyCode::Char('=') => self.zoom_in(),
            KeyCode::Char('-') | KeyCode::Char('_') => self.zoom_out(),
            KeyCode::Char('0') => self.reset_zoom(),
            KeyCode::Char(']') => self.zoom_in(),
            KeyCode::Char('[') => self.zoom_out(),
            KeyCode::Char('r') if modifiers.is_empty() => {
                self.start_pipeline();
                CanvasAction::StatusMessage("Flow run started!".to_string())
            }
            KeyCode::Char('D') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                self.delete_flow()
            }
            KeyCode::Char('d') if modifiers == KeyModifiers::SHIFT => {
                self.delete_flow()
            }
            KeyCode::Char('l') | KeyCode::Char('c') if modifiers.is_empty() => {
                self.start_linking_or_auto_link()
            }
            KeyCode::Char('u') | KeyCode::Char('d') if modifiers.is_empty() => {
                if let Some((title, removed)) = self.disconnect_selected() {
                    if removed {
                        CanvasAction::StatusMessage(format!("Unlinked right-side cards from [{}].", title))
                    } else {
                        CanvasAction::StatusMessage(format!("Card [{}] has no right-side connections to unlink.", title))
                    }
                } else {
                    CanvasAction::StatusMessage("No card selected. Select a card to unlink its right-side cards.".to_string())
                }
            }
            KeyCode::F(3) => {
                self.start_renaming_flow();
                CanvasAction::StatusMessage(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", self.flow_name))
            }
            KeyCode::F(2) => {
                if code == KeyCode::F(2) && modifiers == KeyModifiers::SHIFT {
                    self.start_renaming_flow();
                    CanvasAction::StatusMessage(format!("Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel", self.flow_name))
                } else if self.start_renaming_selected() {
                    CanvasAction::StatusMessage("Type new card name, press <Enter> to save, <Esc> to cancel".to_string())
                } else {
                    CanvasAction::StatusMessage("Select a card to rename".to_string())
                }
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                if self.start_editing_selected() {
                    CanvasAction::StatusMessage("Editing card: write prompt or choose python file (<Enter> save, <Tab> .py, <Esc> cancel)".to_string())
                } else {
                    CanvasAction::StatusMessage("Select a card to edit.".to_string())
                }
            }
            KeyCode::Char('n') if modifiers.is_empty() => {
                let (_, inside_loop) = self.add_custom_card_for_context();
                if inside_loop {
                    CanvasAction::StatusMessage("Added inner card to Loop".to_string())
                } else {
                    CanvasAction::StatusMessage("Added new card".to_string())
                }
            }
            KeyCode::Char('m') if modifiers.is_empty() => {
                if self.add_inner_card_for_selection().is_some() {
                    CanvasAction::StatusMessage("Added inner card to Loop".to_string())
                } else {
                    CanvasAction::StatusMessage("Select a Loop card to add an inner card.".to_string())
                }
            }
            KeyCode::Char('N') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                CanvasAction::NewFlow
            }
            KeyCode::Char('F') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                CanvasAction::SwitchFlow
            }
            KeyCode::Char('x') | KeyCode::Delete if modifiers.is_empty() => {
                match self.try_delete_selected() {
                    Ok(msg) => CanvasAction::StatusMessage(msg),
                    Err(err) => CanvasAction::StatusMessage(err),
                }
            }
            KeyCode::Char('a') if modifiers.is_empty() => {
                self.rearrange_cards()
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                if let Some(kind) = self.toggle_selected_card_kind() {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] kind set to {}", title, kind.status_display()))
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Char('f') if modifiers.is_empty() => {
                if let Some(kind) = self.set_selected_card_kind(CardKind::Loop) {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] set to {}", title, kind.status_display()))
                } else {
                    let id = self.add_loop_card("", CardPayloadKind::Prompt);
                    CanvasAction::StatusMessage(format!("Added Loop card [{}]", id))
                }
            }
            KeyCode::Char('i') | KeyCode::Char('o') if modifiers.is_empty() => {
                if let Some(kind) = self.set_selected_card_kind(CardKind::Condition) {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] set to {}", title, kind.status_display()))
                } else {
                    let id = self.add_condition_card("", CardPayloadKind::Prompt);
                    CanvasAction::StatusMessage(format!("Added If card [{}]", id))
                }
            }
            KeyCode::Char('t') if modifiers.is_empty() => {
                if let Some(payload) = self.toggle_selected_payload_kind() {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] payload set to {}", title, payload.label()))
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Char('C') => {
                if let Some(sched) = self.toggle_selected_schedule() {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    if let Some(cron) = sched {
                        CanvasAction::StatusMessage(format!("Card [{}] scheduled: {}", title, cron))
                    } else {
                        CanvasAction::StatusMessage(format!("Card [{}] schedule disabled", title))
                    }
                } else {
                    CanvasAction::None
                }
            }
            _ => CanvasAction::None,
        }
    }
}

fn find_clicked_loop_toggle(cards: &[FlowCard], x: u16, y: u16) -> Option<String> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_loop_toggle(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if let Some((bx, by, bw, _)) = card.loop_toggle_button_rect() {
            if y == by && x >= bx && x < bx + bw {
                return Some(card.id.clone());
            }
        }
    }
    None
}

fn find_clicked_output_port(
    cards: &[FlowCard],
    x: u16,
    y: u16,
) -> Option<(String, String, (u16, u16))> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_output_port(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if card.is_over_output_port(x, y) {
            return Some((card.id.clone(), card.title.clone(), card.output_port_pos()));
        }
    }
    None
}

fn find_clicked_card(
    cards: &[FlowCard],
    x: u16,
    y: u16,
) -> Option<(String, bool, (u16, u16))> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_card(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if card.contains_point(x, y) {
            return Some((
                card.id.clone(),
                card.is_over_header(x, y),
                (x.saturating_sub(card.x), y.saturating_sub(card.y)),
            ));
        }
    }
    None
}

fn find_drop_target_card(
    cards: &[FlowCard],
    from_id: &str,
    x: u16,
    y: u16,
) -> Option<(String, String)> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_drop_target_card(&card.inner_cards, from_id, x, y) {
                return Some(hit);
            }
        }
        if card.id != from_id && (card.contains_point(x, y) || card.is_over_input_port(x, y)) {
            return Some((card.id.clone(), card.title.clone()));
        }
    }
    None
}

fn scroll_from_track_pos(pos: u16, start: u16, end: u16, max_scroll: u16) -> u16 {
    if max_scroll == 0 || end <= start {
        return 0;
    }
    if pos <= start {
        return 0;
    }
    if pos >= end {
        return max_scroll;
    }
    let span = (end - start) as f64;
    let rel = (pos - start) as f64;
    ((rel / span) * max_scroll as f64).round() as u16
}

/// Computes `(thumb_start, thumb_len)` along a scrollbar track of length `track_len`.
pub fn scrollbar_thumb(
    track_len: u16,
    view_size: u16,
    content_size: u16,
    scroll: u16,
    max_scroll: u16,
) -> (u16, u16) {
    if track_len == 0 {
        return (0, 0);
    }
    if max_scroll == 0 || content_size <= view_size {
        return (0, track_len);
    }
    let min_thumb = 2u32.min(track_len as u32);
    let thumb_len = ((track_len as u32 * view_size.max(1) as u32) / content_size.max(1) as u32)
        .clamp(min_thumb, track_len as u32) as u16;
    let usable = track_len.saturating_sub(thumb_len);
    let thumb_start = if scroll >= max_scroll {
        usable
    } else {
        ((scroll as u32 * usable as u32) / max_scroll as u32) as u16
    };
    (thumb_start, thumb_len)
}
