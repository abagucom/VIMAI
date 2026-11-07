pub mod flow;
pub mod markdown;
pub mod pipeline;
pub mod render_plain;
pub mod render_styled;

use std::path::Path;

use super::openai;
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
    /// Session 3, Turn 1 (New Session): Verify ample test coverage & API mocking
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
            AddFeatureStage::CompletenessVerification => "Completeness & Standards Verification (New Session)",
            AddFeatureStage::TestCoverageAudit => "Branch Test Coverage & Resource Mocking Audit (New Session)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AddFeatureTurn {
    pub stage: AddFeatureStage,
    pub session_number: usize,
    pub is_new_session: bool,
    pub user_display_text: String,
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
    /// Visual Pipeline DAG Flow graph with Process Islands & animated flow connectors
    Flow,
    /// WhatsApp Chat view showing clean isolated single-session messages
    Transcript,
}

#[derive(Debug, Clone)]
pub struct AddFeatureWorkflow {
    pub prompt: String,
    pub sessions: Vec<AddFeatureSessionData>,
    pub status: String,
    pub active_tab: usize, // 1: Session 1, 2: Session 2, 3: Session 3 (Only ONE session shown at a time)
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
            active_tab: 1, // Default to Session 1
            is_completed: false,
            view_mode: AddFeatureViewMode::Transcript,
            selected_island: 0,
            current_stage: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    pub fn next_tab(&mut self) {
        self.active_tab = match self.active_tab {
            1 => 2,
            2 => 3,
            _ => 1,
        };
        self.selected_island = match self.active_tab {
            1 => 0,
            2 => 2,
            3 => 3,
            _ => 0,
        };
    }

    pub fn prev_tab(&mut self) {
        self.active_tab = match self.active_tab {
            3 => 2,
            2 => 1,
            _ => 3,
        };
        self.selected_island = match self.active_tab {
            1 => 0,
            2 => 2,
            3 => 3,
            _ => 0,
        };
    }

    pub fn set_tab(&mut self, tab: usize) {
        self.active_tab = match tab {
            2 => 2,
            3 => 3,
            _ => 1,
        };
        self.selected_island = match self.active_tab {
            1 => 0,
            2 => 2,
            3 => 3,
            _ => 0,
        };
    }

    pub fn toggle_view_mode(&mut self) {
        self.view_mode = match self.view_mode {
            AddFeatureViewMode::Flow => AddFeatureViewMode::Transcript,
            AddFeatureViewMode::Transcript => AddFeatureViewMode::Flow,
        };
    }

    pub fn next_island(&mut self) {
        self.selected_island = (self.selected_island + 1) % 4;
        self.active_tab = match self.selected_island {
            0 | 1 => 1,
            2 => 2,
            3 => 3,
            _ => 1,
        };
    }

    pub fn prev_island(&mut self) {
        if self.selected_island == 0 {
            self.selected_island = 3;
        } else {
            self.selected_island -= 1;
        }
        self.active_tab = match self.selected_island {
            0 | 1 => 1,
            2 => 2,
            3 => 3,
            _ => 1,
        };
    }

    pub fn set_island(&mut self, idx: usize) {
        self.selected_island = idx.min(3);
        self.active_tab = match self.selected_island {
            0 | 1 => 1,
            2 => 2,
            3 => 3,
            _ => 1,
        };
    }

    pub fn execute_pipeline(
        &mut self,
        user_prompt: &str,
        client: &DummyOpenAiClient,
        file_path: Option<&Path>,
    ) {
        pipeline::execute_pipeline(self, user_prompt, client, file_path);
    }

    pub fn execute_turn(
        &mut self,
        user_prompt: &str,
        client: &DummyOpenAiClient,
        file_path: Option<&Path>,
    ) {
        pipeline::execute_turn(self, user_prompt, client, file_path);
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
        cursor: usize,
    ) -> Vec<String> {
        render_plain::render_lines(self, max_w, input, is_editing, target_name, cursor)
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
        cursor: usize,
    ) -> Vec<ratatui::text::Line<'static>> {
        render_styled::render_styled_lines(self, max_w, input, is_editing, target_name, cursor)
    }
}
