pub mod flow;
pub mod render_plain;
pub mod render_styled;

use std::path::Path;

use super::openai::DummyOpenAiClient;
pub use flow::{ProcessIsland, animation_tick};
pub use render_plain::render_lines;
pub use render_styled::render_styled_lines;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddFeatureStage {
    /// Session 1, Turn 1: Feature Implementation with 300-line modular breakdown
    Implementation,
    /// Session 1, Turn 2: Add Unit Tests in the same session
    UnitTestsInSession,
    /// Session 2, Turn 1 (New Session): Verify feature completeness & coding standards
    CompletenessVerification,
    /// Session 3, Turn 1 (New Session): Verify ample test coverage (every method/branch) & API mocking (RAM/CPU/VRAM/bandwidth)
    TestCoverageAudit,
}

impl AddFeatureStage {
    pub fn session_number(&self) -> usize {
        match self {
            AddFeatureStage::Implementation | AddFeatureStage::UnitTestsInSession => 1,
            AddFeatureStage::CompletenessVerification => 2,
            AddFeatureStage::TestCoverageAudit => 3,
        }
    }

    pub fn is_new_session(&self) -> bool {
        match self {
            AddFeatureStage::Implementation => true,
            AddFeatureStage::UnitTestsInSession => false,
            AddFeatureStage::CompletenessVerification => true,
            AddFeatureStage::TestCoverageAudit => true,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            AddFeatureStage::Implementation => "Feature Implementation (<300 Lines Modular Breakdown)",
            AddFeatureStage::UnitTestsInSession => "Add Unit Tests (Same Session)",
            AddFeatureStage::CompletenessVerification => "Completeness & Coding Standards Verification (New Session)",
            AddFeatureStage::TestCoverageAudit => "Branch Test Coverage & Resource-Intensive Mocking Audit (New Session)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AddFeatureTurn {
    pub stage: AddFeatureStage,
    pub session_number: usize,
    pub is_new_session: bool,
    pub prompt: String,
    pub response: String,
}

#[derive(Debug, Clone)]
pub struct AddFeatureSessionData {
    pub session_number: usize,
    pub title: &'static str,
    pub is_new_session: bool,
    pub turns: Vec<AddFeatureTurn>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddFeatureViewMode {
    /// Visual Pipeline DAG Flow graph with Process Islands, animated flow dotted lines & inspector
    Flow,
    /// Full transcript view of sessions, prompts & responses
    Transcript,
}

#[derive(Debug, Clone)]
pub struct AddFeatureWorkflow {
    pub prompt: String,
    pub sessions: Vec<AddFeatureSessionData>,
    pub status: String,
    pub active_tab: usize, // 0: All Sessions, 1: Session 1, 2: Session 2, 3: Session 3
    pub is_completed: bool,
    pub view_mode: AddFeatureViewMode,
    pub selected_island: usize, // 0..=3 corresponding to the 4 pipeline stages
    pub current_stage: Option<usize>,
}

impl Default for AddFeatureWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

impl AddFeatureWorkflow {
    pub fn new() -> Self {
        Self {
            prompt: String::new(),
            sessions: Vec::new(),
            status: "Ready".to_string(),
            active_tab: 0,
            is_completed: false,
            view_mode: AddFeatureViewMode::Flow,
            selected_island: 0,
            current_stage: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    pub fn next_tab(&mut self) {
        let max_tab = 3;
        self.active_tab = (self.active_tab + 1) % (max_tab + 1);
    }

    pub fn prev_tab(&mut self) {
        let max_tab = 3;
        if self.active_tab == 0 {
            self.active_tab = max_tab;
        } else {
            self.active_tab -= 1;
        }
    }

    pub fn set_tab(&mut self, tab: usize) {
        self.active_tab = tab.min(3);
    }

    pub fn toggle_view_mode(&mut self) {
        self.view_mode = match self.view_mode {
            AddFeatureViewMode::Flow => AddFeatureViewMode::Transcript,
            AddFeatureViewMode::Transcript => AddFeatureViewMode::Flow,
        };
    }

    pub fn next_island(&mut self) {
        self.selected_island = (self.selected_island + 1) % 4;
    }

    pub fn prev_island(&mut self) {
        if self.selected_island == 0 {
            self.selected_island = 3;
        } else {
            self.selected_island -= 1;
        }
    }

    pub fn set_island(&mut self, idx: usize) {
        self.selected_island = idx.min(3);
    }

    /// Executes the complete 3-session, 4-stage Add Feature workflow:
    /// - Session 1, Turn 1: Feature Implementation breaking files >300 lines into multiple files
    /// - Session 1, Turn 2: Add Unit Tests in the SAME session
    /// - Session 2, Turn 1: Completeness & Coding Standards Verification in a NEW session
    /// - Session 3, Turn 1: Branch Test Coverage & Resource-Intensive API Mocking Audit in a NEW session
    pub fn execute_pipeline(
        &mut self,
        user_prompt: &str,
        client: &DummyOpenAiClient,
        file_path: Option<&Path>,
    ) {
        let prompt_trimmed = user_prompt.trim_end();
        if prompt_trimmed.is_empty() {
            self.status = "Prompt cannot be empty".to_string();
            return;
        }
        let prompt_text = prompt_trimmed;
        self.prompt = prompt_text.to_string();
        self.sessions.clear();

        let book = super::prompts::PromptBook::global();

        // ── Session 1: Implementation & Unit Tests ───────────────────────────
        // Turn 1: Feature Implementation + 300-line modular breakdown rule
        self.current_stage = Some(0);
        let p1 = book.format_add_feature_stage_1(prompt_text);
        let resp1 = client.complete_add_feature_stage(
            &AddFeatureStage::Implementation,
            prompt_text,
            file_path,
        );
        let turn1 = AddFeatureTurn {
            stage: AddFeatureStage::Implementation,
            session_number: 1,
            is_new_session: true,
            prompt: p1,
            response: resp1,
        };

        // Turn 2: Add Unit Tests in the SAME session
        self.current_stage = Some(1);
        let p2 = book.format_add_feature_stage_2(prompt_text);
        let resp2 = client.complete_add_feature_stage(
            &AddFeatureStage::UnitTestsInSession,
            prompt_text,
            file_path,
        );
        let turn2 = AddFeatureTurn {
            stage: AddFeatureStage::UnitTestsInSession,
            session_number: 1,
            is_new_session: false,
            prompt: p2,
            response: resp2,
        };

        self.sessions.push(AddFeatureSessionData {
            session_number: 1,
            title: "Implementation & Unit Tests",
            is_new_session: true,
            turns: vec![turn1, turn2],
        });

        // ── Session 2: Completeness & Standards Verification (New Session) ────
        self.current_stage = Some(2);
        let p3 = book.format_add_feature_stage_3(prompt_text);
        let resp3 = client.complete_add_feature_stage(
            &AddFeatureStage::CompletenessVerification,
            prompt_text,
            file_path,
        );
        let turn3 = AddFeatureTurn {
            stage: AddFeatureStage::CompletenessVerification,
            session_number: 2,
            is_new_session: true,
            prompt: p3,
            response: resp3,
        };

        self.sessions.push(AddFeatureSessionData {
            session_number: 2,
            title: "Completeness & Standards Verification",
            is_new_session: true,
            turns: vec![turn3],
        });

        // ── Session 3: Branch Test Coverage & API Mocking Audit (New Session) ──
        self.current_stage = Some(3);
        let p4 = book.format_add_feature_stage_4(prompt_text);
        let resp4 = client.complete_add_feature_stage(
            &AddFeatureStage::TestCoverageAudit,
            prompt_text,
            file_path,
        );
        let turn4 = AddFeatureTurn {
            stage: AddFeatureStage::TestCoverageAudit,
            session_number: 3,
            is_new_session: true,
            prompt: p4,
            response: resp4,
        };

        self.sessions.push(AddFeatureSessionData {
            session_number: 3,
            title: "Ample Test Coverage & Resource-Intensive Mocking Audit",
            is_new_session: true,
            turns: vec![turn4],
        });

        self.is_completed = true;
        self.current_stage = None;
        self.status = "Add Feature Pipeline Completed ✅".to_string();
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
    ) -> Vec<String> {
        render_plain::render_lines(self, max_w, input, is_editing, target_name)
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
    ) -> Vec<ratatui::text::Line<'static>> {
        render_styled::render_styled_lines(self, max_w, input, is_editing, target_name)
    }
}
