use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use super::card::{CardStatus, ExecutionKind, FlowCard};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoomLevel {
    Compact,  // 75%  - High-density overview
    #[default]
    Normal,   // 100% - Standard Material Card
    Detailed, // 125% - Expanded / Large view
}

impl ZoomLevel {
    pub fn label(&self) -> &'static str {
        match self {
            ZoomLevel::Compact => "75%",
            ZoomLevel::Normal => "100%",
            ZoomLevel::Detailed => "125%",
        }
    }

    pub fn dimensions(&self) -> (u16, u16) {
        match self {
            ZoomLevel::Compact => (22, 4),
            ZoomLevel::Normal => (30, 6),
            ZoomLevel::Detailed => (38, 8),
        }
    }

    pub fn scale(&self) -> (f32, f32) {
        match self {
            ZoomLevel::Compact => (0.75, 0.75),
            ZoomLevel::Normal => (1.0, 1.0),
            ZoomLevel::Detailed => (1.25, 1.25),
        }
    }

    pub fn zoom_in(&self) -> Self {
        match self {
            ZoomLevel::Compact => ZoomLevel::Normal,
            ZoomLevel::Normal => ZoomLevel::Detailed,
            ZoomLevel::Detailed => ZoomLevel::Detailed,
        }
    }

    pub fn zoom_out(&self) -> Self {
        match self {
            ZoomLevel::Detailed => ZoomLevel::Normal,
            ZoomLevel::Normal => ZoomLevel::Compact,
            ZoomLevel::Compact => ZoomLevel::Compact,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasAction {
    None,
    Close,
    StatusMessage(String),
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
    pub next_node_counter: usize,
    pub zoom_level: ZoomLevel,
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
            next_node_counter: 0,
            zoom_level: ZoomLevel::Normal,
        }
    }

    /// Creates the default Agent Workflow DAG:
    /// Sequential Root (Spec) ──► 3 Parallel Workers (Impl, Tests, Security) ──► Sequential Gate (Completeness) ──► Final Report (Mock Audit)
    pub fn new_default_dag() -> Self {
        let cards = vec![
            FlowCard::new(
                "spec",
                "Feature Specification",
                "Sequential Root",
                "🎯",
                ExecutionKind::Sequential,
                "Decompose prompt & architecture contracts",
                "Spec AST • 4 submodules target",
                3,
                10,
            ),
            FlowCard::new(
                "code_impl",
                "Code Implementation",
                "Parallel Worker A",
                "📦",
                ExecutionKind::Parallel,
                "Partition logic <300L strict",
                "4 submodules • Result/Option safe",
                36,
                2,
            ),
            FlowCard::new(
                "unit_tests",
                "Unit Test Generator",
                "Parallel Worker B",
                "🧪",
                ExecutionKind::Parallel,
                "Exhaustive method & state tests",
                "3 Test suites • Mock harnesses",
                36,
                10,
            ),
            FlowCard::new(
                "sec_audit",
                "Security & AST Audit",
                "Parallel Worker C",
                "🛡️",
                ExecutionKind::Parallel,
                "Zero panic • Safe Rust contracts",
                "100% memory & panic check PASS",
                36,
                18,
            ),
            FlowCard::new(
                "completeness",
                "Completeness Gate",
                "Sequential Join Barrier",
                "🔍",
                ExecutionKind::Sequential,
                "Verify standard fulfillment & merge",
                "Merge A + B + C • Clean build",
                70,
                10,
            ),
            FlowCard::new(
                "mock_audit",
                "Mock & Coverage Reporter",
                "Final Verification",
                "📊",
                ExecutionKind::Sequential,
                "Audit branch coverage & API mocks",
                "100% coverage report • Release ready",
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
            next_node_counter: 1,
            zoom_level: ZoomLevel::Normal,
        }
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
            CanvasAction::StatusMessage("Canvas at maximum zoom (125%)".to_string())
        }
    }

    pub fn zoom_out(&mut self) -> CanvasAction {
        let prev = self.zoom_level;
        let next = prev.zoom_out();
        if next != prev {
            self.set_zoom(next);
            CanvasAction::StatusMessage(format!("Canvas Zoomed Out: {}", next.label()))
        } else {
            CanvasAction::StatusMessage("Canvas at minimum zoom (75%)".to_string())
        }
    }

    pub fn reset_zoom(&mut self) -> CanvasAction {
        self.set_zoom(ZoomLevel::Normal);
        CanvasAction::StatusMessage("Canvas Zoom Reset to 100%".to_string())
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
        let cur_idx = self
            .selected_card_id
            .as_ref()
            .and_then(|id| self.cards.iter().position(|c| &c.id == id))
            .unwrap_or(0);
        let next_idx = (cur_idx + 1) % self.cards.len();
        self.selected_card_id = Some(self.cards[next_idx].id.clone());
    }

    pub fn select_prev_card(&mut self) {
        if self.cards.is_empty() {
            return;
        }
        let cur_idx = self
            .selected_card_id
            .as_ref()
            .and_then(|id| self.cards.iter().position(|c| &c.id == id))
            .unwrap_or(0);
        let prev_idx = if cur_idx == 0 { self.cards.len() - 1 } else { cur_idx - 1 };
        self.selected_card_id = Some(self.cards[prev_idx].id.clone());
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

    pub fn tick(&mut self) {
        self.anim_tick = self.anim_tick.wrapping_add(1);

        if !self.is_running {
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
                    // Any newly added nodes run in a general sweep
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

    pub fn add_custom_card_with_details(
        &mut self,
        prompt: &str,
        execution_kind: ExecutionKind,
        session_kind: super::card::SessionKind,
    ) -> String {
        self.next_node_counter += 1;
        let id = format!("custom_{}", self.next_node_counter);
        let title = format!("Custom Node {}", self.next_node_counter);
        let count = self.cards.len() as u16;
        let x = (8 + (count % 3) * 34).min(110);
        let y = (4 + (count / 3) * 8).min(30);

        let mut card = FlowCard::new(
            id.clone(),
            title,
            format!("{} • {}", execution_kind.label(), session_kind.badge()),
            "🧩",
            execution_kind,
            if prompt.is_empty() { "Custom agent sub-routine".to_string() } else { prompt.to_string() },
            "Pending execution",
            x,
            y,
        );
        card.prompt = prompt.to_string();
        card.session_kind = session_kind;

        self.cards.push(card);
        self.selected_card_id = Some(id.clone());
        id
    }

    pub fn connect_sequential(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        if from_id == to_id {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        if let Some(edge) = self.edges.iter_mut().find(|e| e.from_id == from_id && e.to_id == to_id) {
            edge.kind = ExecutionKind::Sequential;
        } else {
            self.edges.push(FlowEdge::new_with_kind(eid.clone(), from_id, to_id, ExecutionKind::Sequential));
        }
        if let Some(card) = self.get_card_mut(to_id) {
            card.execution_kind = ExecutionKind::Sequential;
            card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
        }
        Some(eid)
    }

    pub fn connect_parallel(&mut self, from_id: &str, to_id: &str) -> Option<String> {
        if from_id == to_id {
            return None;
        }
        let eid = format!("e_{}_{}", from_id, to_id);
        if let Some(edge) = self.edges.iter_mut().find(|e| e.from_id == from_id && e.to_id == to_id) {
            edge.kind = ExecutionKind::Parallel;
        } else {
            self.edges.push(FlowEdge::new_with_kind(eid.clone(), from_id, to_id, ExecutionKind::Parallel));
        }
        if let Some(card) = self.get_card_mut(to_id) {
            card.execution_kind = ExecutionKind::Parallel;
            card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
        }
        Some(eid)
    }

    pub fn toggle_selected_session(&mut self) -> Option<super::card::SessionKind> {
        let sel_id = self.selected_card_id.clone()?;
        let card = self.get_card_mut(&sel_id)?;
        card.session_kind = card.session_kind.toggle();
        card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
        Some(card.session_kind)
    }

    pub fn add_custom_card(&mut self) {
        let session = super::card::SessionKind::Old;
        let exec = ExecutionKind::Parallel;
        let id = self.add_custom_card_with_details("", exec, session);

        // Auto-connect to previously selected card if present
        let cards_len = self.cards.len();
        if cards_len >= 2 {
            let prev_id = self.cards[cards_len - 2].id.clone();
            let edge_id = format!("e_{}_{}", prev_id, id);
            if !self.edges.iter().any(|e| e.from_id == prev_id && e.to_id == id) {
                self.edges.push(FlowEdge::new(edge_id, prev_id, id.clone()));
                if let Some(card) = self.get_card_mut(&id) {
                    card.execution_kind = ExecutionKind::Sequential;
                    card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
                }
            }
        }
    }

    pub fn disconnect_card(&mut self, card_id: &str) -> bool {
        let before_count = self.edges.len();
        self.edges.retain(|e| e.from_id != card_id && e.to_id != card_id);
        let removed = self.edges.len() < before_count;

        // Disconnected cards run in parallel until connected to something
        for card in &mut self.cards {
            let has_incoming = self.edges.iter().any(|e| e.to_id == card.id);
            if !has_incoming {
                card.execution_kind = ExecutionKind::Parallel;
                card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
            }
        }
        removed
    }

    pub fn disconnect_all(&mut self) {
        self.edges.clear();
        for card in &mut self.cards {
            card.execution_kind = ExecutionKind::Parallel;
            card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
        }
    }

    pub fn disconnect_selected(&mut self) -> Option<String> {
        if let Some(sel_id) = self.selected_card_id.clone() {
            let title = self.get_card(&sel_id).map(|c| c.title.clone()).unwrap_or_else(|| sel_id.clone());
            self.disconnect_card(&sel_id);
            Some(title)
        } else if !self.edges.is_empty() {
            self.disconnect_all();
            Some("all cards".to_string())
        } else {
            None
        }
    }

    pub fn delete_selected(&mut self) {
        if let Some(sel_id) = self.selected_card_id.clone() {
            self.edges.retain(|e| e.from_id != sel_id && e.to_id != sel_id);
            self.cards.retain(|c| c.id != sel_id);
            self.selected_card_id = self.cards.first().map(|c| c.id.clone());

            for card in &mut self.cards {
                let has_incoming = self.edges.iter().any(|e| e.to_id == card.id);
                if !has_incoming {
                    card.execution_kind = ExecutionKind::Parallel;
                    card.subtitle = format!("{} • {}", card.execution_kind.label(), card.session_kind.badge());
                }
            }
        }
    }

    pub fn handle_mouse_down(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);

        // Toolbar Click Hit-Testing (Row 0)
        if rel_y <= 1 {
            if rel_x >= 2 && rel_x < 23 {
                self.start_pipeline();
                return CanvasAction::StatusMessage("Flow Pipeline execution started!".to_string());
            } else if rel_x >= 23 && rel_x < 41 {
                self.add_custom_card();
                return CanvasAction::StatusMessage("Added new custom card to Flow Canvas".to_string());
            } else if rel_x >= 41 && rel_x < 60 {
                let cur_sel = self.selected_card_id.clone();
                if let Some(sel) = cur_sel {
                    self.select_next_card();
                    if let Some(next) = self.selected_card_id.clone() {
                        if sel != next {
                            let _eid = self.connect_sequential(&sel, &next);
                            return CanvasAction::StatusMessage(format!("Connected [{}] ──► [{}] (Sequential)", sel, next));
                        }
                    }
                }
            } else if rel_x >= 60 && rel_x < 80 {
                if let Some(title) = self.disconnect_selected() {
                    return CanvasAction::StatusMessage(format!("Disconnected card [{}]. Will run in parallel.", title));
                }
                return CanvasAction::StatusMessage("Card is disconnected. Will run in parallel.".to_string());
            } else if rel_x >= 80 && rel_x < 93 {
                self.delete_selected();
                return CanvasAction::StatusMessage("Removed card/wire from Canvas".to_string());
            } else if rel_x >= 93 && rel_x < 104 {
                return self.zoom_in();
            } else if rel_x >= 104 && rel_x < 115 {
                return self.zoom_out();
            } else if rel_x >= 115 && rel_x < 130 {
                return self.reset_zoom();
            } else if rel_x >= 130 && rel_x < 145 {
                *self = Self::new_default_dag();
                return CanvasAction::StatusMessage("Reset Flow Canvas to default pipeline".to_string());
            } else if rel_x >= 145 && rel_x < 155 {
                return CanvasAction::Close;
            }
            return CanvasAction::None;
        }

        // 1. Check if clicking on an Output Port `(Out) ●` to initiate connection dragging
        for card in &self.cards {
            if card.is_over_output_port(rel_x, rel_y) {
                self.drag_state = DragState::Connecting {
                    from_id: card.id.clone(),
                    start: card.output_port_pos(),
                    current: (rel_x, rel_y),
                };
                self.selected_card_id = Some(card.id.clone());
                return CanvasAction::StatusMessage(format!("Connecting wire from [{}] (drag to input port)", card.title));
            }
        }

        // 2. Check if clicking inside a Card to initiate dragging or selection
        let mut clicked_card_id = None;
        let mut grab_offset = (0, 0);

        for card in self.cards.iter().rev() {
            if card.contains_point(rel_x, rel_y) {
                clicked_card_id = Some(card.id.clone());
                grab_offset = (rel_x.saturating_sub(card.x), rel_y.saturating_sub(card.y));
                break;
            }
        }

        if let Some(id) = clicked_card_id {
            self.selected_card_id = Some(id.clone());
            self.drag_state = DragState::Card {
                card_id: id,
                offset_x: grab_offset.0,
                offset_y: grab_offset.1,
            };
            return CanvasAction::None;
        }

        // Click on blank canvas deselects card
        self.selected_card_id = None;
        CanvasAction::None
    }

    pub fn handle_mouse_drag(&mut self, col: u16, row: u16, area: Rect) {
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
                for target in &self.cards {
                    if target.id != from_id && (target.contains_point(rel_x, rel_y) || target.is_over_input_port(rel_x, rel_y)) {
                        let edge_id = format!("e_{}_{}", from_id, target.id);
                        if !self.edges.iter().any(|e| e.from_id == from_id && e.to_id == target.id) {
                            self.edges.push(FlowEdge::new(edge_id, from_id.clone(), target.id.clone()));
                            return CanvasAction::StatusMessage(format!("Connected [{}] ──► [{}]", from_id, target.title));
                        }
                        break;
                    }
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
        match code {
            KeyCode::Esc => {
                if self.drag_state != DragState::None {
                    self.drag_state = DragState::None;
                    CanvasAction::None
                } else {
                    CanvasAction::Close
                }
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
                    CanvasAction::None
                }
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right => {
                let delta = if modifiers.contains(KeyModifiers::SHIFT) { 3 } else { 1 };
                let cur_sel = self.selected_card_id.clone();
                let (sx, sy) = self.zoom_level.scale();
                if let Some(ref id) = cur_sel {
                    if let Some(card) = self.get_card_mut(id) {
                        match code {
                            KeyCode::Up => card.y = card.y.saturating_sub(delta).max(2),
                            KeyCode::Down => card.y = (card.y + delta).min(40),
                            KeyCode::Left => card.x = card.x.saturating_sub(delta).max(1),
                            KeyCode::Right => card.x = (card.x + delta).min(120),
                            _ => {}
                        }
                        card.base_x = ((card.x as f32 / sx).round() as u16).max(1);
                        card.base_y = ((card.y as f32 / sy).round() as u16).max(2);
                    }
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
                CanvasAction::StatusMessage("Pipeline execution started!".to_string())
            }
            KeyCode::Char('c') if modifiers.is_empty() => {
                let from = self.selected_card_id.clone();
                if let Some(from) = from {
                    self.select_next_card();
                    if let Some(to) = self.selected_card_id.clone() {
                        if from != to {
                            let _eid = self.connect_sequential(&from, &to);
                            return CanvasAction::StatusMessage(format!("Connected [{}] ──► [{}] (Sequential)", from, to));
                        }
                    }
                }
                CanvasAction::None
            }
            KeyCode::Char('p') if modifiers.is_empty() => {
                let from = self.selected_card_id.clone();
                if let Some(from) = from {
                    self.select_next_card();
                    if let Some(to) = self.selected_card_id.clone() {
                        if from != to {
                            let _eid = self.connect_parallel(&from, &to);
                            return CanvasAction::StatusMessage(format!("Connected [{}] ══► [{}] (Parallel)", from, to));
                        }
                    }
                }
                CanvasAction::None
            }
            KeyCode::Char('d') if modifiers.is_empty() => {
                if let Some(title) = self.disconnect_selected() {
                    CanvasAction::StatusMessage(format!("Disconnected card [{}]. Will run in parallel.", title))
                } else {
                    CanvasAction::StatusMessage("Card is disconnected. Will run in parallel.".to_string())
                }
            }
            KeyCode::Char('s') if modifiers.is_empty() => {
                if let Some(session) = self.toggle_selected_session() {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!("Card [{}] session set to {}", title, session.label()))
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Char('n') if modifiers.is_empty() => {
                self.add_custom_card();
                CanvasAction::StatusMessage("Added new custom card".to_string())
            }
            KeyCode::Char('x') | KeyCode::Delete if modifiers.is_empty() => {
                self.delete_selected();
                CanvasAction::StatusMessage("Removed card and connections".to_string())
            }
            KeyCode::Char('R') if modifiers.contains(KeyModifiers::SHIFT) => {
                *self = Self::new_default_dag();
                CanvasAction::StatusMessage("Reset Flow Canvas to default pipeline".to_string())
            }
            _ => CanvasAction::None,
        }
    }
}
