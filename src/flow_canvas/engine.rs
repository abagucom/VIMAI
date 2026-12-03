use std::cell::Cell;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use super::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind, FlowCard};
use super::edge::FlowEdge;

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
    pub renaming_card_id: Option<String>,
    pub rename_input: String,
    pub flow_name: String,
    pub renaming_flow: bool,
    pub flow_rename_input: String,
    pub editing_card_id: Option<String>,
    pub edit_input: String,
    pub linking_from_card_id: Option<String>,
    pub link_input: String,
    pub link_selected_index: usize,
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
            renaming_card_id: None,
            rename_input: String::new(),
            flow_name: "Agent Workflow".to_string(),
            renaming_flow: false,
            flow_rename_input: String::new(),
            editing_card_id: None,
            edit_input: String::new(),
            linking_from_card_id: None,
            link_input: String::new(),
            link_selected_index: 0,
            link_candidates: Vec::new(),
            last_clicked_card_id: None,
            last_click_time: None,
        }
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
            renaming_card_id: None,
            rename_input: String::new(),
            flow_name: "Agent Workflow".to_string(),
            renaming_flow: false,
            flow_rename_input: String::new(),
            editing_card_id: None,
            edit_input: String::new(),
            linking_from_card_id: None,
            link_input: String::new(),
            link_selected_index: 0,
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
        let (w, h) = level.dimensions();
        let (sx, sy) = level.scale();

        for card in &mut self.cards {
            card.width = w;
            card.height = h;
            card.x = ((card.base_x as f32 * sx).round() as u16).max(1);
            card.y = ((card.base_y as f32 * sy).round() as u16).max(2);
        }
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
        use std::collections::{HashMap, HashSet, VecDeque};

        let mut in_degree: HashMap<String, usize> = HashMap::new();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();

        for card in &self.cards {
            in_degree.insert(card.id.clone(), 0);
            adj.insert(card.id.clone(), Vec::new());
        }

        for edge in &self.edges {
            if edge.from_id == edge.to_id {
                continue;
            }
            if in_degree.contains_key(&edge.to_id) && adj.contains_key(&edge.from_id) {
                *in_degree.entry(edge.to_id.clone()).or_insert(0) += 1;
                adj.entry(edge.from_id.clone()).or_default().push(edge.to_id.clone());
            }
        }

        let mut layer_map: HashMap<String, usize> = HashMap::new();
        let mut queue: VecDeque<String> = VecDeque::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut order: Vec<String> = Vec::with_capacity(self.cards.len());

        for card in &self.cards {
            if in_degree.get(&card.id).copied().unwrap_or(0) == 0 {
                layer_map.insert(card.id.clone(), 0);
                queue.push_back(card.id.clone());
                visited.insert(card.id.clone());
            }
        }

        while visited.len() < self.cards.len() || !queue.is_empty() {
            if queue.is_empty() {
                // Break cycles deterministically in card order so traversal always terminates.
                if let Some(seed) = self.cards.iter().find(|c| !visited.contains(&c.id)) {
                    layer_map.entry(seed.id.clone()).or_insert(0);
                    visited.insert(seed.id.clone());
                    queue.push_back(seed.id.clone());
                } else {
                    break;
                }
            }

            while let Some(u) = queue.pop_front() {
                order.push(u.clone());
                let current_layer = *layer_map.get(&u).unwrap_or(&0);
                if let Some(neighbors) = adj.get(&u) {
                    for v in neighbors {
                        if visited.contains(v) {
                            continue;
                        }
                        let next_layer = current_layer + 1;
                        let existing = layer_map.get(v).copied().unwrap_or(0);
                        if next_layer > existing {
                            layer_map.insert(v.clone(), next_layer);
                        }
                        if let Some(deg) = in_degree.get_mut(v) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                visited.insert(v.clone());
                                queue.push_back(v.clone());
                            }
                        }
                    }
                }
            }
        }

        for card in &self.cards {
            if !layer_map.contains_key(&card.id) {
                layer_map.insert(card.id.clone(), 0);
                order.push(card.id.clone());
            }
        }

        (order, layer_map)
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        if self.cards.is_empty() {
            return CanvasAction::StatusMessage("Canvas is blank. No cards to rearrange.".to_string());
        }

        let (sx, sy) = self.zoom_level.scale();
        let (cw, ch) = self.zoom_level.dimensions();

        let start_x: u16 = 4;
        let base_start_y: u16 = 4;
        let col_gap: u16 = 38;
        let row_gap: u16 = 8;
        let inter_tier_gap: u16 = 3;

        let vp_w = self.viewport_width.get().max(60);
        let base_vp_w = ((vp_w as f32 / sx).round() as u16).max(60);
        let effective_width = base_vp_w.saturating_sub(start_x + 2);
        let max_cols = ((effective_width + (col_gap - cw)) / col_gap).clamp(1, 6) as usize;

        // If no edges exist, organize cards cleanly into a 2D grid
        if self.edges.is_empty() {
            for (i, card) in self.cards.iter_mut().enumerate() {
                let col = (i % max_cols) as u16;
                let row = (i / max_cols) as u16;
                let col_x = start_x + (col * col_gap);
                let row_y = base_start_y + (row * row_gap);

                card.base_x = col_x;
                card.base_y = row_y;
                card.width = cw;
                card.height = ch;
                card.x = ((col_x as f32 * sx).round() as u16).max(1);
                card.y = ((row_y as f32 * sy).round() as u16).max(2);
            }
            return CanvasAction::StatusMessage("Rearranged cards cleanly in grid".to_string());
        }

        let (_order, layer_map) = self.topological_order_with_layers();

        let mut max_layer = 0;
        for &l in layer_map.values() {
            if l > max_layer {
                max_layer = l;
            }
        }

        let mut layers: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
        for card in &self.cards {
            let l = *layer_map.get(&card.id).unwrap_or(&0);
            layers[l].push(card.id.clone());
        }

        // Layout layers into row tiers of max_cols columns per tier
        let num_tiers = (layers.len() + max_cols - 1) / max_cols;
        let mut current_tier_y = base_start_y;

        for tier in 0..num_tiers {
            let layer_start = tier * max_cols;
            let layer_end = (layer_start + max_cols).min(layers.len());
            let tier_layers = &layers[layer_start..layer_end];

            let max_cards_in_tier = tier_layers
                .iter()
                .map(|card_ids| card_ids.len())
                .max()
                .unwrap_or(1)
                .max(1);

            for (col_idx, card_ids) in tier_layers.iter().enumerate() {
                let col_x = start_x + (col_idx as u16 * col_gap);
                let total_cards = card_ids.len() as u16;
                let y_offset_start = ((max_cards_in_tier as u16).saturating_sub(total_cards) * row_gap) / 2;

                for (r_idx, cid) in card_ids.iter().enumerate() {
                    let row_y = current_tier_y + y_offset_start + (r_idx as u16 * row_gap);
                    if let Some(card) = self.get_card_mut(cid) {
                        card.base_x = col_x;
                        card.base_y = row_y;
                        card.width = cw;
                        card.height = ch;
                        card.x = ((col_x as f32 * sx).round() as u16).max(1);
                        card.y = ((row_y as f32 * sy).round() as u16).max(2);
                    }
                }
            }

            let tier_height = (max_cards_in_tier as u16) * row_gap;
            current_tier_y += tier_height + inter_tier_gap;
        }

        CanvasAction::StatusMessage("Rearranged cards cleanly in topological order".to_string())
    }

    pub fn get_card(&self, id: &str) -> Option<&FlowCard> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn get_card_mut(&mut self, id: &str) -> Option<&mut FlowCard> {
        self.cards.iter_mut().find(|c| c.id == id)
    }

    pub fn selected_card(&self) -> Option<&FlowCard> {
        self.selected_card_id.as_deref().and_then(|id| self.get_card(id))
    }

    pub fn select_next_card(&mut self) {
        if self.cards.is_empty() {
            return;
        }
        let next_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| self.cards.iter().position(|c| &c.id == id))
        {
            Some(cur_idx) => (cur_idx + 1) % self.cards.len(),
            None => 0,
        };
        self.selected_card_id = Some(self.cards[next_idx].id.clone());
    }

    pub fn select_prev_card(&mut self) {
        if self.cards.is_empty() {
            return;
        }
        let prev_idx = match self
            .selected_card_id
            .as_ref()
            .and_then(|id| self.cards.iter().position(|c| &c.id == id))
        {
            Some(0) | None => self.cards.len() - 1,
            Some(cur_idx) => cur_idx - 1,
        };
        self.selected_card_id = Some(self.cards[prev_idx].id.clone());
    }

    pub fn select_card_in_direction(&mut self, code: KeyCode) {
        if self.cards.is_empty() {
            self.selected_card_id = None;
            return;
        }
        let Some(cur_id) = self.selected_card_id.as_deref() else {
            self.selected_card_id = match code {
                KeyCode::Left | KeyCode::Up => self.cards.last().map(|c| c.id.clone()),
                _ => self.cards.first().map(|c| c.id.clone()),
            };
            return;
        };
        let Some(cur) = self.cards.iter().find(|c| c.id == cur_id) else {
            self.selected_card_id = self.cards.first().map(|c| c.id.clone());
            return;
        };

        let cur_cx = cur.x as i32 + (cur.width as i32) / 2;
        let cur_cy = cur.y as i32 + (cur.height as i32) / 2;

        let best = self
            .cards
            .iter()
            .filter(|c| c.id != cur_id)
            .filter_map(|c| {
                let cx = c.x as i32 + (c.width as i32) / 2;
                let cy = c.y as i32 + (c.height as i32) / 2;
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
        } else {
            match code {
                KeyCode::Right | KeyCode::Down => self.select_next_card(),
                KeyCode::Left | KeyCode::Up => self.select_prev_card(),
                _ => {}
            }
        }
    }

    pub fn start_pipeline(&mut self) {
        for card in &mut self.cards {
            card.status = CardStatus::Pending;
        }
        for edge in &mut self.edges {
            edge.active = false;
        }
        self.is_running = true;
        self.execution_step = 0;
        self.step_progress = 0;
    }

    pub fn run_selected_card(&mut self) -> CanvasAction {
        if let Some(ref sel_id) = self.selected_card_id.clone() {
            if let Some(card) = self.get_card_mut(sel_id) {
                let title = card.title.clone();
                card.status = CardStatus::Running { progress: 50 };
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

    pub fn tick(&mut self) {
        self.anim_tick = self.anim_tick.wrapping_add(1);

        if !self.is_running {
            for card in &mut self.cards {
                if let CardStatus::Running { progress } = card.status {
                    if progress >= 100 {
                        card.status = CardStatus::Complete;
                    } else {
                        card.status = CardStatus::Running { progress: progress.saturating_add(50) };
                    }
                }
            }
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
            // General DAG execution for custom cards
            let running_ids: Vec<String> = self.cards.iter()
                .filter(|c| matches!(c.status, CardStatus::Running { .. }))
                .map(|c| c.id.clone())
                .collect();

            if !running_ids.is_empty() {
                self.step_progress = self.step_progress.saturating_add(25);
                let progress = self.step_progress;

                for id in &running_ids {
                    if let Some(c) = self.get_card_mut(id) {
                        c.status = CardStatus::Running { progress };
                    }
                }

                if self.step_progress >= 100 {
                    for id in &running_ids {
                        if let Some(c) = self.get_card_mut(id) {
                            c.status = CardStatus::Complete;
                        }
                        for e in &mut self.edges {
                            if &e.from_id == id {
                                e.active = true;
                            }
                        }
                    }
                    self.step_progress = 0;
                }
            } else {
                let completed_ids: Vec<String> = self.cards.iter()
                    .filter(|c| matches!(c.status, CardStatus::Complete))
                    .map(|c| c.id.clone())
                    .collect();

                let ready_ids: Vec<String> = self.cards.iter()
                    .filter(|c| matches!(c.status, CardStatus::Pending))
                    .filter(|c| {
                        let incoming: Vec<&crate::flow_canvas::edge::FlowEdge> = self.edges.iter().filter(|e| e.to_id == c.id).collect();
                        incoming.is_empty() || incoming.iter().all(|e| completed_ids.contains(&e.from_id))
                    })
                    .map(|c| c.id.clone())
                    .collect();

                if ready_ids.is_empty() {
                    self.is_running = false;
                } else {
                    let has_parallel = ready_ids.iter().any(|id| {
                        self.get_card(id).map_or(false, |c| c.execution_kind == ExecutionKind::Parallel)
                    });

                    let to_run: Vec<String> = if has_parallel {
                        ready_ids.into_iter().filter(|id| {
                            self.get_card(id).map_or(false, |c| c.execution_kind == ExecutionKind::Parallel)
                        }).collect()
                    } else {
                        vec![ready_ids[0].clone()]
                    };

                    self.step_progress = 25;
                    for id in &to_run {
                        if let Some(c) = self.get_card_mut(id) {
                            c.status = CardStatus::Running { progress: 25 };
                        }
                    }
                }
            }
        }
    }

    fn next_custom_card(&mut self) -> (usize, String) {
        loop {
            self.next_card_counter += 1;
            let id = format!("custom_{}", self.next_card_counter);
            if !self.cards.iter().any(|c| c.id == id) {
                return (self.next_card_counter, id);
            }
        }
    }

    pub fn add_custom_card_with_details(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
    ) -> String {
        let (num, id) = self.next_custom_card();
        let title = format!("Card {}", num);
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
        self.auto_update_execution_kinds();
        self.rearrange_cards();
    }

    pub fn auto_update_execution_kinds(&mut self) {
        use std::collections::{BTreeSet, HashMap};
        let mut parents_map: HashMap<String, BTreeSet<String>> = HashMap::new();
        for card in &self.cards {
            parents_map.insert(card.id.clone(), BTreeSet::new());
        }
        for edge in &self.edges {
            if let Some(parents) = parents_map.get_mut(&edge.to_id) {
                parents.insert(edge.from_id.clone());
            }
        }

        // Automatic execution kind deduction:
        // 1. If not parent then it is parallel.
        // 2. If for two or more cards parents are same then both cards are parallel after parent is executed.
        // 3. Otherwise sequential.
        let mut new_kinds: HashMap<String, ExecutionKind> = HashMap::new();
        for card in &self.cards {
            let parents = parents_map.get(&card.id).cloned().unwrap_or_default();
            if parents.is_empty() {
                new_kinds.insert(card.id.clone(), ExecutionKind::Parallel);
            } else {
                let has_same_parents_sibling = self.cards.iter().any(|other| {
                    if other.id == card.id {
                        return false;
                    }
                    if let Some(other_parents) = parents_map.get(&other.id) {
                        !other_parents.is_empty() && other_parents == &parents
                    } else {
                        false
                    }
                });

                if has_same_parents_sibling {
                    new_kinds.insert(card.id.clone(), ExecutionKind::Parallel);
                } else {
                    new_kinds.insert(card.id.clone(), ExecutionKind::Sequential);
                }
            }
        }

        for card in &mut self.cards {
            if let Some(&kind) = new_kinds.get(&card.id) {
                card.execution_kind = kind;
                card.subtitle = card.card_kind.badge().to_string();
            }
        }

        for edge in &mut self.edges {
            if let Some(&target_kind) = new_kinds.get(&edge.to_id) {
                edge.kind = target_kind;
            }
        }
    }

    pub fn has_directed_path(&self, start_id: &str, target_id: &str) -> bool {
        use std::collections::{HashSet, VecDeque};

        if start_id == target_id {
            return true;
        }
        let mut visited: HashSet<&str> = HashSet::new();
        let mut queue: VecDeque<&str> = VecDeque::new();
        visited.insert(start_id);
        queue.push_back(start_id);

        while let Some(curr) = queue.pop_front() {
            for edge in &self.edges {
                if edge.from_id == curr {
                    if edge.to_id == target_id {
                        return true;
                    }
                    if visited.insert(edge.to_id.as_str()) {
                        queue.push_back(edge.to_id.as_str());
                    }
                }
            }
        }
        false
    }

    pub fn would_create_cycle(&self, from_id: &str, to_id: &str) -> bool {
        from_id == to_id || self.has_directed_path(to_id, from_id)
    }

    pub fn card_display_numbers(&self) -> std::collections::HashMap<String, usize> {
        use std::collections::{HashMap, HashSet};

        let mut numbers = HashMap::with_capacity(self.cards.len());
        let mut used = HashSet::with_capacity(self.cards.len());

        for card in &self.cards {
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
        for card in &self.cards {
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
        self.cards
            .iter()
            .filter(|c| {
                !self.would_create_cycle(from_id, &c.id)
                    && !self
                        .edges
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

    pub fn is_linking(&self) -> bool {
        self.linking_from_card_id.is_some()
    }

    pub fn cancel_linking(&mut self) {
        self.linking_from_card_id = None;
        self.link_input.clear();
        self.link_selected_index = 0;
        self.link_candidates.clear();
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
            let has_cycle_blocked = self
                .cards
                .iter()
                .any(|c| c.id != from_id && self.would_create_cycle(&from_id, &c.id));
            if self.cards.len() < 2 {
                return CanvasAction::StatusMessage("Need at least 2 cards to link.".to_string());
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
            let target = &candidates[0];
            let target_id = target.card_id.clone();
            let target_title = target.title.clone();
            self.cancel_linking();
            return self.try_link_action(&from_id, &target_id, &target_title);
        }

        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.linking_from_card_id = Some(from_id);
        self.link_input.clear();
        self.link_selected_index = 0;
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

        self.cancel_linking();
        self.try_link_action(&from_id, &chosen.card_id, &chosen.title)
    }

    pub fn handle_link_popup_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> CanvasAction {
        if !self.is_linking() {
            return CanvasAction::None;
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

    fn try_link_action(&mut self, from_id: &str, to_id: &str, target_label: &str) -> CanvasAction {
        if self.connect(from_id, to_id).is_some() {
            CanvasAction::StatusMessage(format!("Linked [{}] ──► [{}]", from_id, target_label))
        } else {
            CanvasAction::StatusMessage(format!(
                "Cannot link [{}] ──► [{}]: cycles are not allowed (DAG only)",
                from_id, target_label
            ))
        }
    }

    pub fn connect(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        if self.would_create_cycle(from_id, to_id) {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        if !self.edges.iter().any(|e| e.from_id == from_id && e.to_id == to_id) {
            self.edges.push(FlowEdge::new(eid.clone(), from_id, to_id));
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
        let card = self.get_card_mut(&sel_id)?;
        Some(card.toggle_card_kind())
    }

    pub fn set_selected_card_kind(&mut self, kind: CardKind) -> Option<CardKind> {
        let sel_id = self.selected_card_id.clone()?;
        let card = self.get_card_mut(&sel_id)?;
        Some(card.set_card_kind(kind))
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
            CardKind::Task => format!("Card {}", num),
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
        let exec = ExecutionKind::Parallel;
        let id = self.add_custom_card_with_details("", exec);

        // Auto-connect to previously selected card if present
        let cards_len = self.cards.len();
        if cards_len >= 2 {
            let prev_id = self.cards[cards_len - 2].id.clone();
            self.connect(&prev_id, &id);
        }
        id
    }

    pub fn disconnect_outgoing(&mut self, card_id: &str) -> bool {
        let before_count = self.edges.len();
        // Disconnect/unlink only on right-side cards (outgoing edges from this card)
        self.edges.retain(|e| e.from_id != card_id);
        let removed = self.edges.len() < before_count;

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

    pub fn delete_selected(&mut self) {
        self.cancel_linking();
        if let Some(sel_id) = self.selected_card_id.clone() {
            self.edges.retain(|e| e.from_id != sel_id && e.to_id != sel_id);
            self.cards.retain(|c| c.id != sel_id);
            self.selected_card_id = self.cards.first().map(|c| c.id.clone());

            self.finalize_graph_change();
        }
    }

    pub fn handle_mouse_down(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        self.viewport_width.set(area.width);
        self.viewport_height.set(area.height);

        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let max_w = area.width as usize;
        let max_h = area.height as usize;

        if self.is_linking() {
            let (px, py, pw, ph, list_start_y) =
                link_popup_geometry(max_w, max_h, self.link_candidates.len());
            let ux = rel_x as usize;
            let uy = rel_y as usize;
            if ux >= px && ux < px + pw && uy >= py && uy < py + ph {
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
            let bottom_actions = [
                "Edit (e)",
                "Rename Card (F2)",
                "Delete Card (x)",
                "Kind (k)",
                "Link (l)",
                "Unlink (u)",
                run_card_label,
            ];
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
                            self.delete_selected();
                            return CanvasAction::StatusMessage("Removed card/wire from Canvas".to_string());
                        }
                        3 => {
                            if let Some(kind) = self.toggle_selected_card_kind() {
                                let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                                return CanvasAction::StatusMessage(format!("Card [{}] kind toggled to {}", title, kind.badge()));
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
                        _ => {}
                    }
                    return CanvasAction::None;
                }
                bx += btn_len;
            }
        }

        // Toolbar Click Hit-Testing (Word-Wrapped Flow Bar)
        let max_toolbar_rows = (area.height as usize).saturating_sub(4).max(1);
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
            "[Add Card (n)]".to_string(),
            "[If (i)]".to_string(),
            "[Loop (f)]".to_string(),
            "[Zoom+ (+)]".to_string(),
            "[Zoom- (-)]".to_string(),
            zoom_btn,
            "[Rearrange (a)]".to_string(),
            delete_flow_btn,
        ];

        let flow_prefix = "Flow Bar: ";
        let flow_prefix_w = unicode_width::UnicodeWidthStr::width(flow_prefix) as u16;

        let mut cur_y = 0u16;
        let mut cur_x = 2u16 + flow_prefix_w;
        for (idx, text) in actions.iter().enumerate() {
            let btn_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
            if (cur_x as usize) + (btn_w as usize) + 1 >= max_w && cur_x > 2 {
                if (cur_y as usize) + 1 < max_toolbar_rows {
                    cur_y += 1;
                    cur_x = 2;
                } else {
                    break;
                }
            }
            let next_x = cur_x + btn_w;
            if rel_y == cur_y && rel_x >= cur_x && rel_x < next_x + 2 {
                match idx {
                    0 => {
                        self.start_pipeline();
                        return CanvasAction::StatusMessage("Flow run started!".to_string());
                    }
                    1 => {
                        self.add_custom_card();
                        return CanvasAction::StatusMessage("Added new card to Flow Canvas".to_string());
                    }
                    2 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Condition) {
                            let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                            return CanvasAction::StatusMessage(format!("Card [{}] set to {} {}", title, kind.badge(), kind.label()));
                        } else {
                            let id = self.add_condition_card("", CardPayloadKind::Prompt);
                            return CanvasAction::StatusMessage(format!("Added If card [{}]", id));
                        }
                    }
                    3 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Loop) {
                            let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                            return CanvasAction::StatusMessage(format!("Card [{}] set to {} {}", title, kind.badge(), kind.label()));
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
            cur_x = next_x + 2;
        }

        let sep_y = cur_y + 1;
        if rel_y <= sep_y {
            return CanvasAction::None;
        }

        // 1. Check if clicking on an Output Port `●` to initiate connection dragging
        for card in &self.cards {
            if card.is_over_output_port(rel_x, rel_y) {
                self.drag_state = DragState::Connecting {
                    from_id: card.id.clone(),
                    start: card.output_port_pos(),
                    current: (rel_x, rel_y),
                };
                self.selected_card_id = Some(card.id.clone());
                return CanvasAction::StatusMessage(format!("Linking wire from [{}] (drag to input port)", card.title));
            }
        }

        // 2. Check if clicking inside a Card to initiate dragging, selection, or double-click edit
        let mut clicked_card_id = None;
        let mut clicked_header = false;
        let mut grab_offset = (0, 0);

        for card in self.cards.iter().rev() {
            if card.contains_point(rel_x, rel_y) {
                clicked_card_id = Some(card.id.clone());
                clicked_header = card.is_over_header(rel_x, rel_y);
                grab_offset = (rel_x.saturating_sub(card.x), rel_y.saturating_sub(card.y));
                break;
            }
        }

        if let Some(id) = clicked_card_id {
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

        match self.drag_state {
            DragState::Card { ref card_id, offset_x, offset_y } => {
                let id = card_id.clone();
                let (sx, sy) = self.zoom_level.scale();
                if let Some(card) = self.get_card_mut(&id) {
                    let new_x = rel_x.saturating_sub(offset_x).max(1);
                    let new_y = rel_y.saturating_sub(offset_y).max(2);
                    let max_x = area.width.saturating_sub(card.width).max(1);
                    let max_y = area.height.saturating_sub(card.height + 3).max(2);
                    card.x = new_x.min(max_x);
                    card.y = new_y.min(max_y);
                    card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
                    card.base_y = ((card.y as f32 / sy).round() as u16).max(2);
                }
            }
            DragState::Connecting { ref mut current, .. } => {
                *current = (rel_x, rel_y);
            }
            DragState::None => {}
        }
    }

    pub fn handle_mouse_up(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);

        match self.drag_state.clone() {
            DragState::Connecting { from_id, .. } => {
                self.drag_state = DragState::None;
                // Check if dropped onto another card (or its input port)
                if let Some((target_id, target_title)) = self
                    .cards
                    .iter()
                    .find(|target| {
                        target.id != from_id
                            && (target.contains_point(rel_x, rel_y) || target.is_over_input_port(rel_x, rel_y))
                    })
                    .map(|t| (t.id.clone(), t.title.clone()))
                {
                    return self.try_link_action(&from_id, &target_id, &target_title);
                }
            }
            DragState::Card { .. } => {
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
                if self.drag_state != DragState::None {
                    self.drag_state = DragState::None;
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
                        let delta = if modifiers.contains(KeyModifiers::SHIFT) { 3 } else { 1 };
                        let (sx, sy) = self.zoom_level.scale();
                        let max_w = self.viewport_width.get().saturating_sub(6).max(40);
                        let max_h = self.viewport_height.get().saturating_sub(6).max(20);
                        if let Some(card) = self.get_card_mut(id) {
                            match code {
                                KeyCode::Up => card.y = card.y.saturating_sub(delta).max(2),
                                KeyCode::Down => card.y = (card.y + delta).min(max_h),
                                KeyCode::Left => card.x = card.x.saturating_sub(delta).max(1),
                                KeyCode::Right => card.x = (card.x + delta).min(max_w),
                                _ => {}
                            }
                            card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
                            card.base_y = ((card.y as f32 / sy).round() as u16).max(2);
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
                self.add_custom_card();
                CanvasAction::StatusMessage("Added new card".to_string())
            }
            KeyCode::Char('N') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                CanvasAction::NewFlow
            }
            KeyCode::Char('F') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => {
                CanvasAction::SwitchFlow
            }
            KeyCode::Char('x') | KeyCode::Delete if modifiers.is_empty() => {
                self.delete_selected();
                CanvasAction::StatusMessage("Removed card and connections".to_string())
            }
            KeyCode::Char('a') if modifiers.is_empty() => {
                self.rearrange_cards()
            }
            KeyCode::Char('k') if modifiers.is_empty() => {
                if let Some(kind) = self.toggle_selected_card_kind() {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] kind set to {} {}", title, kind.badge(), kind.label()))
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Char('f') if modifiers.is_empty() => {
                if let Some(kind) = self.set_selected_card_kind(CardKind::Loop) {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] set to {} {}", title, kind.badge(), kind.label()))
                } else {
                    let id = self.add_loop_card("", CardPayloadKind::Prompt);
                    CanvasAction::StatusMessage(format!("Added Loop card [{}]", id))
                }
            }
            KeyCode::Char('i') | KeyCode::Char('o') if modifiers.is_empty() => {
                if let Some(kind) = self.set_selected_card_kind(CardKind::Condition) {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] set to {} {}", title, kind.badge(), kind.label()))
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
