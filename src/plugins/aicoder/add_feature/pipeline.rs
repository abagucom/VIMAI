use std::path::Path;

use super::openai::DummyOpenAiClient;
use super::{AddFeatureSessionData, AddFeatureStage, AddFeatureTurn, AddFeatureWorkflow};

/// Executes the complete 3-session, 4-stage Add Feature autonomous pipeline:
/// - Session 1, Turn 1: Feature Implementation breaking files >300 lines into multiple files
/// - Session 1, Turn 2: Add Unit Tests in the SAME session
/// - Session 2, Turn 1: Completeness & Coding Standards Verification in a NEW session
/// - Session 3, Turn 1: Branch Test Coverage & Resource-Intensive API Mocking Audit in a NEW session
pub fn execute_pipeline(
    wf: &mut AddFeatureWorkflow,
    user_prompt: &str,
    client: &DummyOpenAiClient,
    file_path: Option<&Path>,
) {
    let prompt_trimmed = user_prompt.trim_end();
    if prompt_trimmed.is_empty() {
        wf.status = "Prompt cannot be empty".to_string();
        return;
    }
    let prompt_text = prompt_trimmed;
    wf.prompt = prompt_text.to_string();
    wf.sessions.clear();

    let book = crate::plugins::aicoder::prompts::PromptBook::global();

    // ── Session 1: Implementation & Unit Tests ───────────────────────────
    // Turn 1: Feature Implementation + 300-line modular breakdown rule
    wf.current_stage = Some(0);
    let p1 = book.format_add_feature_stage_1(prompt_text);
    let resp1 = client.complete_add_feature_stage(
        &AddFeatureStage::Implementation,
        prompt_text,
        file_path,
        &[],
    );
    let turn1 = AddFeatureTurn {
        stage: AddFeatureStage::Implementation,
        session_number: 1,
        is_new_session: true,
        user_display_text: prompt_text.to_string(),
        prompt: p1.clone(),
        response: resp1.clone(),
    };

    // Turn 2: Add Unit Tests in the SAME session (passes old requests & responses)
    wf.current_stage = Some(1);
    let p2 = book.format_add_feature_stage_2(prompt_text);
    let session_1_history = vec![
        crate::plugins::aicoder::openai::ChatMessage {
            role: "user".to_string(),
            content: p1,
        },
        crate::plugins::aicoder::openai::ChatMessage {
            role: "assistant".to_string(),
            content: resp1,
        },
    ];
    let resp2 = client.complete_add_feature_stage(
        &AddFeatureStage::UnitTestsInSession,
        prompt_text,
        file_path,
        &session_1_history,
    );
    let turn2 = AddFeatureTurn {
        stage: AddFeatureStage::UnitTestsInSession,
        session_number: 1,
        is_new_session: false,
        user_display_text: "Add comprehensive unit tests for this feature".to_string(),
        prompt: p2,
        response: resp2,
    };

    wf.sessions.push(AddFeatureSessionData {
        session_number: 1,
        title: "Implementation & Unit Tests",
        is_new_session: true,
        turns: vec![turn1, turn2],
    });

    // ── Session 2: Completeness & Standards Verification (New Session) ────
    wf.current_stage = Some(2);
    let p3 = book.format_add_feature_stage_3(prompt_text);
    let resp3 = client.complete_add_feature_stage(
        &AddFeatureStage::CompletenessVerification,
        prompt_text,
        file_path,
        &[], // New session resets conversation history
    );
    let turn3 = AddFeatureTurn {
        stage: AddFeatureStage::CompletenessVerification,
        session_number: 2,
        is_new_session: true,
        user_display_text: format!(
            "Verify: Is the implementation of \"{}\" really complete and following existing coding standards?",
            prompt_text
        ),
        prompt: p3,
        response: resp3,
    };

    wf.sessions.push(AddFeatureSessionData {
        session_number: 2,
        title: "Completeness & Standards Verification",
        is_new_session: true,
        turns: vec![turn3],
    });

    // ── Session 3: Branch Test Coverage & API Mocking Audit (New Session) ──
    wf.current_stage = Some(3);
    let p4 = book.format_add_feature_stage_4(prompt_text);
    let resp4 = client.complete_add_feature_stage(
        &AddFeatureStage::TestCoverageAudit,
        prompt_text,
        file_path,
        &[], // New session resets conversation history
    );
    let turn4 = AddFeatureTurn {
        stage: AddFeatureStage::TestCoverageAudit,
        session_number: 3,
        is_new_session: true,
        user_display_text: format!(
            "Verify: Ample test cases for every method/branch and mock heavy third-party APIs for \"{}\"",
            prompt_text
        ),
        prompt: p4,
        response: resp4,
    };

    wf.sessions.push(AddFeatureSessionData {
        session_number: 3,
        title: "Ample Test Coverage & Resource-Intensive Mocking Audit",
        is_new_session: true,
        turns: vec![turn4],
    });

    wf.is_completed = true;
    wf.current_stage = None;
    wf.active_tab = 1; // Default directly to Session 1
    wf.selected_island = 0;
    wf.status = "Add Feature Pipeline Completed ✓".to_string();
}

/// Appends a new conversational request turn to the currently active session,
/// preserving and passing all previous requests and responses as session history.
pub fn execute_turn(
    wf: &mut AddFeatureWorkflow,
    user_prompt: &str,
    client: &DummyOpenAiClient,
    file_path: Option<&Path>,
) {
    let prompt_trimmed = user_prompt.trim_end();
    if prompt_trimmed.is_empty() {
        wf.status = "Prompt cannot be empty".to_string();
        return;
    }
    let prompt_text = prompt_trimmed;

    // Build session history from all prior turns in the active session
    let mut session_history = Vec::new();
    if let Some(session) = wf.sessions.iter().find(|s| s.session_number == wf.active_tab) {
        for turn in &session.turns {
            session_history.push(crate::plugins::aicoder::openai::ChatMessage {
                role: "user".to_string(),
                content: turn.prompt.clone(),
            });
            session_history.push(crate::plugins::aicoder::openai::ChatMessage {
                role: "assistant".to_string(),
                content: turn.response.clone(),
            });
        }
    }

    let stage = match wf.active_tab {
        1 => AddFeatureStage::Implementation,
        2 => AddFeatureStage::CompletenessVerification,
        3 => AddFeatureStage::TestCoverageAudit,
        _ => AddFeatureStage::Implementation,
    };

    let resp = client.complete_add_feature_stage(
        &stage,
        prompt_text,
        file_path,
        &session_history,
    );

    let new_turn = AddFeatureTurn {
        stage,
        session_number: wf.active_tab,
        is_new_session: false,
        user_display_text: prompt_text.to_string(),
        prompt: prompt_text.to_string(),
        response: resp,
    };

    if let Some(session) = wf.sessions.iter_mut().find(|s| s.session_number == wf.active_tab) {
        session.turns.push(new_turn);
    } else {
        wf.sessions.push(AddFeatureSessionData {
            session_number: wf.active_tab,
            title: "Feature Implementation",
            is_new_session: false,
            turns: vec![new_turn],
        });
    }

    wf.is_completed = true;
    wf.status = format!("Follow-up added to Session {} ✓", wf.active_tab);
}
