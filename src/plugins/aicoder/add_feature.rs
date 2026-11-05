use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use std::path::Path;

use super::openai::DummyOpenAiClient;
use super::wrap_text_line;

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

#[derive(Debug, Clone)]
pub struct AddFeatureWorkflow {
    pub prompt: String,
    pub sessions: Vec<AddFeatureSessionData>,
    pub status: String,
    pub active_tab: usize, // 0: All Sessions, 1: Session 1, 2: Session 2, 3: Session 3
    pub is_completed: bool,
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
        let prompt_trimmed = user_prompt.trim();
        let prompt_text = if prompt_trimmed.is_empty() {
            "Implement high-performance modular feature"
        } else {
            prompt_trimmed
        };
        self.prompt = prompt_text.to_string();
        self.sessions.clear();

        // ── Session 1: Implementation & Unit Tests ───────────────────────────
        // Turn 1: Feature Implementation + 300-line modular breakdown rule
        let p1 = format!(
            "Implement the requested feature: \"{}\".\n\nRule: Any file that crosses beyond 300 lines must be broken down into multiple cohesive, modular files under 300 lines each.",
            prompt_text
        );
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
        let p2 = "In the same session, add unit tests for the newly implemented feature. Ensure all newly introduced modules and methods are covered with tests.".to_string();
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
        let p3 = format!(
            "In this new session, verify: Is the feature ask ('{}') really complete and following the existing coding standards?",
            prompt_text
        );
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
        let p4 = format!(
            "In this new session, verify whether there are ample test cases for feature ('{}'): every function/method and every branch must have a unit test case, and all third-party APIs using extensive RAM, CPU, VRAM, and bandwidth must be mocked.",
            prompt_text
        );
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
        self.status = "Add Feature Pipeline Completed ✅".to_string();
    }

    pub fn render_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
    ) -> Vec<String> {
        let sep = "─".repeat(max_w.min(50).max(10));
        let mut lines = Vec::new();

        lines.push("Active Mode: Add Feature (Autonomous 3-Session Pipeline)".to_string());
        if let Some(name) = target_name {
            lines.push(format!("Target: {}", name));
        }

        // Sessions tabs bar
        let tab_labels = [
            (0, "All (S1-S3)"),
            (1, "S1: Impl & Tests"),
            (2, "S2: Standards"),
            (3, "S3: Mock Audit"),
        ];
        let mut tab_str = "Sessions: ".to_string();
        for (idx, label) in tab_labels {
            let marker = if self.active_tab == idx { "> " } else { "" };
            tab_str.push_str(&format!("[{}{}] ", marker, label));
        }
        for t_line in wrap_text_line(&tab_str, max_w) {
            lines.push(t_line);
        }
        lines.push("  (Tab/1-4: Switch Session Tab | Enter: Run Pipeline)".to_string());

        // Prompt input box
        let edit_indicator = if is_editing { "_" } else { "" };
        let prompt_line = format!("💬 Feature Prompt: {}{}", input, edit_indicator);
        for p_line in wrap_text_line(&prompt_line, max_w) {
            lines.push(p_line);
        }
        if is_editing {
            lines.push("  (Enter: Execute Add Feature Pipeline | Esc: Exit)".to_string());
        } else {
            lines.push("  (Enter/i: Edit Prompt | 1-6: Switch Mode)".to_string());
        }

        // Render session turns based on active tab
        let sessions_to_show: Vec<&AddFeatureSessionData> = match self.active_tab {
            1 => self.sessions.iter().filter(|s| s.session_number == 1).collect(),
            2 => self.sessions.iter().filter(|s| s.session_number == 2).collect(),
            3 => self.sessions.iter().filter(|s| s.session_number == 3).collect(),
            _ => self.sessions.iter().collect(),
        };

        for session in sessions_to_show {
            lines.push(sep.clone());
            let sess_header = format!(
                "📦 SESSION {} - {} ({})",
                session.session_number,
                session.title,
                if session.is_new_session { "New Session" } else { "Continued Session" }
            );
            for h_line in wrap_text_line(&sess_header, max_w) {
                lines.push(h_line);
            }

            for turn in &session.turns {
                lines.push(String::new());
                let turn_tag = match turn.stage {
                    AddFeatureStage::Implementation => "👤 You [Turn 1 - Implementation & 300L Breakdown]:",
                    AddFeatureStage::UnitTestsInSession => "👤 You [Turn 2 - Unit Tests (Same Session)]:",
                    AddFeatureStage::CompletenessVerification => "👤 You [New Session - Completeness Verification]:",
                    AddFeatureStage::TestCoverageAudit => "👤 You [New Session - Test Coverage & Mocking Audit]:",
                };
                lines.push(turn_tag.to_string());
                for p_line in wrap_text_line(&turn.prompt, max_w) {
                    lines.push(format!("  {}", p_line));
                }

                lines.push(String::new());
                lines.push("🤖 Copilot:".to_string());
                for r_line in turn.response.lines() {
                    for wrapped in wrap_text_line(r_line, max_w) {
                        lines.push(wrapped);
                    }
                }
            }
        }

        lines
    }

    pub fn render_styled_lines(
        &self,
        max_w: usize,
        input: &str,
        is_editing: bool,
        target_name: Option<&str>,
    ) -> Vec<Line<'static>> {
        let sep = "─".repeat(max_w.min(50).max(10));
        let mut lines = Vec::new();

        lines.push(Line::from(Span::styled(
            "Active Mode: Add Feature (Autonomous 3-Session Pipeline)",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        if let Some(name) = target_name {
            lines.push(Line::from(Span::styled(
                format!("Target: {}", name),
                Style::default().fg(Color::DarkGray),
            )));
        }

        // Sessions tabs bar
        let tab_labels = [
            (0, "All (S1-S3)"),
            (1, "S1: Impl & Tests"),
            (2, "S2: Standards"),
            (3, "S3: Mock Audit"),
        ];
        let mut tab_spans = vec![
            Span::styled("Sessions: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        ];
        for (idx, label) in tab_labels {
            let is_sel = self.active_tab == idx;
            let marker = if is_sel { "> " } else { "" };
            let style = if is_sel {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            tab_spans.push(Span::styled(format!("[{}{}] ", marker, label), style));
        }
        lines.push(Line::from(tab_spans));

        lines.push(Line::from(Span::styled(
            "  (Tab/1-4: Switch Session Tab | Enter: Run Pipeline)",
            Style::default().fg(Color::DarkGray),
        )));

        // Prompt input box
        let edit_indicator = if is_editing { "_" } else { "" };
        let prompt_style = if is_editing {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Cyan)
        };
        let prompt_line = format!("💬 Feature Prompt: {}{}", input, edit_indicator);
        for p_line in wrap_text_line(&prompt_line, max_w) {
            lines.push(Line::from(Span::styled(p_line, prompt_style)));
        }
        if is_editing {
            lines.push(Line::from(Span::styled(
                "  (Enter: Execute Add Feature Pipeline | Esc: Exit)",
                Style::default().fg(Color::DarkGray),
            )));
        } else {
            lines.push(Line::from(Span::styled(
                "  (Enter/i: Edit Prompt | 1-6: Switch Mode)",
                Style::default().fg(Color::DarkGray),
            )));
        }

        let sessions_to_show: Vec<&AddFeatureSessionData> = match self.active_tab {
            1 => self.sessions.iter().filter(|s| s.session_number == 1).collect(),
            2 => self.sessions.iter().filter(|s| s.session_number == 2).collect(),
            3 => self.sessions.iter().filter(|s| s.session_number == 3).collect(),
            _ => self.sessions.iter().collect(),
        };

        for session in sessions_to_show {
            lines.push(Line::from(Span::styled(
                sep.clone(),
                Style::default().fg(Color::DarkGray),
            )));
            let sess_header = format!(
                "📦 SESSION {} - {} ({})",
                session.session_number,
                session.title,
                if session.is_new_session { "New Session" } else { "Continued Session" }
            );
            lines.push(Line::from(Span::styled(
                sess_header,
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            )));

            for turn in &session.turns {
                lines.push(Line::from(Span::raw("")));
                let turn_tag = match turn.stage {
                    AddFeatureStage::Implementation => "👤 You [Turn 1 - Implementation & 300L Breakdown]:",
                    AddFeatureStage::UnitTestsInSession => "👤 You [Turn 2 - Unit Tests (Same Session)]:",
                    AddFeatureStage::CompletenessVerification => "👤 You [New Session - Completeness Verification]:",
                    AddFeatureStage::TestCoverageAudit => "👤 You [New Session - Test Coverage & Mocking Audit]:",
                };
                lines.push(Line::from(Span::styled(
                    turn_tag,
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )));
                for p_line in wrap_text_line(&turn.prompt, max_w) {
                    lines.push(Line::from(vec![
                        Span::raw("  "),
                        Span::styled(p_line, Style::default().fg(Color::White)),
                    ]));
                }

                lines.push(Line::from(Span::raw("")));
                lines.push(Line::from(Span::styled(
                    "🤖 Copilot:",
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )));
                for r_line in turn.response.lines() {
                    let style = if r_line.starts_with("```") {
                        Style::default().fg(Color::DarkGray)
                    } else if r_line.starts_with("### ") || r_line.starts_with("📦 ") || r_line.starts_with("🧪 ") {
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
                    } else if r_line.starts_with("//") {
                        Style::default().fg(Color::LightGreen)
                    } else if r_line.starts_with("✅") || r_line.starts_with("• [PASS]") {
                        Style::default().fg(Color::Green)
                    } else {
                        Style::default().fg(Color::White)
                    };
                    for wrapped in wrap_text_line(r_line, max_w) {
                        lines.push(Line::from(Span::styled(wrapped, style)));
                    }
                }
            }
        }

        lines
    }
}
