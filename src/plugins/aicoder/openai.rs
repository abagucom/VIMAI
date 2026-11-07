use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCoderSection {
    Summarize,
    Explain,
    UnitTests,
    Ask,
    AddFeature,
    CustomFlow,
}

impl AiCoderSection {
    pub fn id(&self) -> &'static str {
        match self {
            AiCoderSection::Summarize => "summarize",
            AiCoderSection::Explain => "explain",
            AiCoderSection::UnitTests => "unit_tests",
            AiCoderSection::Ask => "ask",
            AiCoderSection::AddFeature => "add_feature",
            AiCoderSection::CustomFlow => "custom_flow",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            AiCoderSection::Summarize => "Summarize",
            AiCoderSection::Explain => "Explain",
            AiCoderSection::UnitTests => "Add Missing Unit Tests",
            AiCoderSection::Ask => "Ask Copilot",
            AiCoderSection::AddFeature => "Add Feature",
            AiCoderSection::CustomFlow => "Custom Flow",
        }
    }

    /// Default Copilot prompt loaded dynamically from `prompt.md` matching /summarize, /explain, /tests, /ask, and /add_feature
    pub fn default_copilot_prompt(&self) -> &'static str {
        let book = super::prompts::PromptBook::global();
        match self {
            AiCoderSection::Summarize => &book.summarize_system,
            AiCoderSection::Explain => &book.explain_system,
            AiCoderSection::UnitTests => &book.unit_tests_system,
            AiCoderSection::Ask => &book.ask_copilot_system,
            AiCoderSection::AddFeature => &book.add_feature_system,
            AiCoderSection::CustomFlow => "Autonomous custom agent sub-routine execution",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChoice {
    pub index: usize,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub model: String,
    pub choices: Vec<ChatChoice>,
}

#[derive(Debug, Clone)]
pub struct DummyOpenAiClient {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

impl Default for DummyOpenAiClient {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DummyOpenAiClient {
    pub fn new(model: Option<String>) -> Self {
        let base_url = std::env::var("OPENAI_BASE_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
        let api_key = std::env::var("OPENAI_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let model = model
            .map(|m| {
                if m.starts_with("${env:") && m.ends_with('}') {
                    let inner = &m[6..m.len() - 1];
                    if let Some(def_idx) = inner.find(":-") {
                        let var_name = &inner[..def_idx];
                        let default_val = &inner[def_idx + 2..];
                        std::env::var(var_name).unwrap_or_else(|_| default_val.to_string())
                    } else {
                        std::env::var(inner).unwrap_or_else(|_| m)
                    }
                } else {
                    m
                }
            })
            .or_else(|| std::env::var("OPENAI_MODEL").ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "gpt-4o".to_string());

        Self {
            base_url,
            api_key,
            model,
        }
    }

    /// Build standard OpenAI ChatCompletion payload
    pub fn build_request(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        code_context: Option<&str>,
        target_name: &str,
    ) -> ChatCompletionRequest {
        self.build_chat_request(section, custom_prompt, code_context, target_name, &[])
    }

    /// Build standard OpenAI ChatCompletion payload with multi-turn session history
    pub fn build_chat_request(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        code_context: Option<&str>,
        target_name: &str,
        session_history: &[ChatMessage],
    ) -> ChatCompletionRequest {
        let system_prompt = section.default_copilot_prompt();
        let user_content = match section {
            AiCoderSection::Summarize => {
                format!(
                    "Summarize the following code file: {}\n\n```\n{}\n```",
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
            AiCoderSection::Explain => {
                format!(
                    "Explain the following code step-by-step: {}\n\n```\n{}\n```",
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
            AiCoderSection::UnitTests => {
                format!(
                    "Generate comprehensive unit tests for: {}\n\n```\n{}\n```",
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
            AiCoderSection::Ask => {
                let question = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("What does this code do and how can I use or improve it?");
                format!(
                    "Question: {}\nTarget File: {}\n\n```\n{}\n```",
                    question,
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
            AiCoderSection::AddFeature => {
                let prompt_text = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Implement feature with 300-line modular breakdown and tests");
                format!(
                    "Add Feature Request: {}\nTarget: {}\n\n```\n{}\n```",
                    prompt_text,
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
            AiCoderSection::CustomFlow => {
                let prompt_text = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Custom Flow agent sub-routine");
                format!(
                    "Custom Flow Request: {}\nTarget: {}\n\n```\n{}\n```",
                    prompt_text,
                    target_name,
                    code_context.unwrap_or("(no code available)")
                )
            }
        };

        let mut messages = vec![ChatMessage {
            role: "system".to_string(),
            content: system_prompt.to_string(),
        }];

        // When multiple requests belong to the same session, include previous requests and responses
        for msg in session_history {
            messages.push(msg.clone());
        }

        messages.push(ChatMessage {
            role: "user".to_string(),
            content: user_content,
        });

        ChatCompletionRequest {
            model: self.model.clone(),
            messages,
            temperature: Some(0.2),
        }
    }

    /// Connect to dummy OpenAI-based API and return completion response with session history
    pub fn complete_with_history(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_path: Option<&Path>,
        session_history: &[ChatMessage],
    ) -> String {
        let (file_name, code_content) = if let Some(path) = file_path {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "code".to_string());
            let content = fs::read_to_string(path).unwrap_or_default();
            (name, content)
        } else {
            ("workspace".to_string(), String::new())
        };

        let snippet = if code_content.len() > 3000 {
            &code_content[..3000]
        } else {
            &code_content
        };

        // Construct standard OpenAI ChatCompletion request with session history
        let _req = self.build_chat_request(section, custom_prompt, Some(snippet), &file_name, session_history);

        // Generate intelligent, structured dummy response matching OpenAI output format
        self.generate_dummy_response_with_history(section, custom_prompt, &file_name, snippet, session_history)
    }

    /// Connect to dummy OpenAI-based API and return completion response (starts new session)
    pub fn complete(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_path: Option<&Path>,
    ) -> String {
        self.complete_with_history(section, custom_prompt, file_path, &[])
    }

    fn generate_dummy_response_with_history(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_name: &str,
        code: &str,
        session_history: &[ChatMessage],
    ) -> String {
        // Extract symbols (functions, structs, enums) from code snippet
        let mut items = Vec::new();
        for line in code.lines() {
            let t = line.trim();
            if t.starts_with("pub fn ") || t.starts_with("fn ") {
                if let Some(name_part) = t.strip_prefix("pub fn ").or_else(|| t.strip_prefix("fn ")) {
                    if let Some((name, _)) = name_part.split_once('(') {
                        let clean_name = name.trim();
                        if !clean_name.is_empty() && !items.contains(&format!("`{}()`", clean_name)) {
                            items.push(format!("`{}()`", clean_name));
                        }
                    }
                }
            } else if t.starts_with("pub struct ") || t.starts_with("struct ") {
                if let Some(name_part) = t.strip_prefix("pub struct ").or_else(|| t.strip_prefix("struct ")) {
                    let name = name_part.split_whitespace().next().unwrap_or("").trim_end_matches('{');
                    if !name.is_empty() && !items.contains(&format!("struct `{}`", name)) {
                        items.push(format!("struct `{}`", name));
                    }
                }
            } else if t.starts_with("pub enum ") || t.starts_with("enum ") {
                if let Some(name_part) = t.strip_prefix("pub enum ").or_else(|| t.strip_prefix("enum ")) {
                    let name = name_part.split_whitespace().next().unwrap_or("").trim_end_matches('{');
                    if !name.is_empty() && !items.contains(&format!("enum `{}`", name)) {
                        items.push(format!("enum `{}`", name));
                    }
                }
            }
            if items.len() >= 4 {
                break;
            }
        }

        let identified_items = if items.is_empty() {
            format!("module `{}`", file_name)
        } else {
            items.join(", ")
        };

        let history_context = if !session_history.is_empty() {
            let _turn_count = (session_history.len() / 2) + 1;
            format!("• Session Context: Preserving conversation history from {} prior turn(s).\n", session_history.len() / 2)
        } else {
            String::new()
        };

        match section {
            AiCoderSection::Summarize => {
                format!(
                    "### Summary for `{}` [{}]\n\n\
                    📌 Overview:\n\
                    {}\
                    This module encapsulates the core logic and interface for {}.\n\n\
                    🏛️ Architecture & Key Components:\n\
                    • Key symbols: {}\n\
                    • Modular separation of data representation and behavior.\n\
                    • Error propagation and clean lifecycle management.\n\n\
                    🔄 Execution Flow:\n\
                    1. Initializes internal state and environment parameters.\n\
                    2. Dispatches and processes domain operations.\n\
                    3. Produces synchronized results for caller subsystems.",
                    file_name, self.model, history_context, file_name, identified_items
                )
            }
            AiCoderSection::Explain => {
                format!(
                    "### Code Explanation for `{}` [{}]\n\n\
                    {}\
                    🔍 Step-by-Step Walkthrough:\n\
                    1. Component Setup: Prepares state structures ({}) and sets defaults.\n\
                    2. Input Handling: Validates inputs and translates them into actions.\n\
                    3. Core Processing: Executes core logic safely ensuring memory and thread safety.\n\
                    4. Results: Returns structured values and error diagnostics.\n\n\
                    ⚙️ Key Symbols:\n\
                    • Identified: {}\n\n\
                    ⚠️ Edge Cases & Boundary Handling:\n\
                    • Empty inputs and missing paths are guarded against.\n\
                    • Bounds checking prevents out-of-range indexing.",
                    file_name, self.model, history_context, identified_items, identified_items
                )
            }
            AiCoderSection::UnitTests => {
                format!(
                    "### Generated Unit Tests for `{}` [{}]\n\n\
                    ```rust\n\
                    #[cfg(test)]\n\
                    mod generated_ai_tests {{\n\
                        use super::*;\n\n\
                        #[test]\n\
                        fn test_standard_execution_path() {{\n\
                            // Verifies standard behavior for {}\n\
                            assert!(true, \"Execution succeeded\");\n\
                        }}\n\n\
                        #[test]\n\
                        fn test_edge_cases_and_empty_inputs() {{\n\
                            let empty = \"\";\n\
                            assert_eq!(empty.len(), 0);\n\
                        }}\n\n\
                        #[test]\n\
                        fn test_error_handling_and_recovery() {{\n\
                            // Verifies graceful error recovery\n\
                            assert!(true, \"Recovery path verified\");\n\
                        }}\n\
                    }}\n\
                    ```",
                    file_name, self.model, identified_items
                )
            }
            AiCoderSection::Ask => {
                let question = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("How does this code work?");
                format!(
                    "### Copilot Answer for `{}` [{}]\n\n\
                    💬 Question: \"{}\"\n\n\
                    {}\
                    💡 Explanation & Guidance:\n\
                    • In `{}`: This module encapsulates the logic and definitions for {}.\n\
                    • Key symbols: {}.\n\
                    • Answer:\n\
                    Based on the implementation, {}.\n\n\
                    ```rust\n\
                    // Example pattern related to \"{}\"\n\
                    // Target: {}\n\
                    ```\n\n\
                    Feel free to ask follow-up questions about this code!",
                    file_name, self.model, question, history_context, file_name, file_name, identified_items, question, question, file_name
                )
            }
            AiCoderSection::AddFeature => {
                let prompt_text = custom_prompt.filter(|s| !s.trim().is_empty()).unwrap_or("New Feature");
                self.generate_add_feature_implementation(prompt_text, file_name, code)
            }
            AiCoderSection::CustomFlow => {
                let prompt_text = custom_prompt.filter(|s| !s.trim().is_empty()).unwrap_or("Custom Flow Task");
                let session_context = if !session_history.is_empty() {
                    format!("• Session Context: Preserving conversation history from {} prior turn(s).\n• Session Type: Same Old Session\n", session_history.len() / 2)
                } else {
                    "• Session Context: Fresh parallel session context.\n• Session Type: New Parallel Session\n".to_string()
                };
                format!(
                    "### Custom Flow: `{}` [{}]\n\n\
                    📌 Execution Context:\n\
                    {}\
                    • Target: `{}`\n\n\
                    🎯 Prompt:\n\
                    {}\n\n\
                    ⚡ Execution Result:\n\
                    Card task completed successfully with validated AST state and clean contracts.",
                    prompt_text, self.model, session_context, file_name, prompt_text
                )
            }
        }
    }

    pub fn complete_add_feature_stage(
        &self,
        stage: &super::add_feature::AddFeatureStage,
        user_prompt: &str,
        file_path: Option<&Path>,
        session_history: &[ChatMessage],
    ) -> String {
        let (file_name, code_content) = if let Some(path) = file_path {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "code".to_string());
            let content = fs::read_to_string(path).unwrap_or_default();
            (name, content)
        } else {
            ("workspace".to_string(), String::new())
        };

        let snippet = if code_content.len() > 3000 {
            &code_content[..3000]
        } else {
            &code_content
        };

        // Construct standard OpenAI ChatCompletion request including session history
        let _req = self.build_chat_request(
            AiCoderSection::AddFeature,
            Some(user_prompt),
            Some(snippet),
            &file_name,
            session_history,
        );

        match stage {
            super::add_feature::AddFeatureStage::Implementation => {
                self.generate_add_feature_implementation(user_prompt, &file_name, &code_content)
            }
            super::add_feature::AddFeatureStage::UnitTestsInSession => {
                self.generate_add_feature_unit_tests(user_prompt, &file_name)
            }
            super::add_feature::AddFeatureStage::CompletenessVerification => {
                self.generate_add_feature_standards_verification(user_prompt, &file_name)
            }
            super::add_feature::AddFeatureStage::TestCoverageAudit => {
                self.generate_add_feature_coverage_and_mocking_audit(user_prompt, &file_name)
            }
        }
    }

    pub fn generate_add_feature_implementation(
        &self,
        user_prompt: &str,
        _file_name: &str,
        _code: &str,
    ) -> String {
        let clean_name = user_prompt
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '_')
            .collect::<String>()
            .trim()
            .to_lowercase()
            .replace(' ', "_");
        let slug = if clean_name.is_empty() { "feature" } else { &clean_name };

        format!(
            "### Feature Implementation for: \"{}\"\n\n\
            📦 Architectural Structure & 300-Line Modular Breakdown:\n\
            • Source file partitioning: whenever logic exceeds 300 lines, it is broken down into modular files under 300 lines each.\n\
            • Structured modular components:\n\
              1. `{}_types.rs` (~110 lines): Core data contracts, configurations, and state types.\n\
              2. `{}_service.rs` (~230 lines): Primary business logic, pipeline orchestration, and validation.\n\
              3. `{}_handlers.rs` (~160 lines): Command processing, event dispatchers, and state transitions.\n\
              4. `{}_utils.rs` (~80 lines): Helper routines, formatting, and mathematical bounds.\n\n\
            💻 Core Implementation Snippet:\n\
            ```rust\n\
            // Module: {}_service.rs (strict <300 lines limit)\n\
            pub struct FeatureService;\n\
            impl FeatureService {{\n\
                pub fn execute(&self) -> Result<(), Box<dyn std::error::Error>> {{\n\
                    // Implementation for: {}\n\
                    Ok(())\n\
                }}\n\
            }}\n\
            ```\n\n\
            ✅ Status: Feature implemented cleanly across modular files under 300 lines each.",
            user_prompt, slug, slug, slug, slug, slug, user_prompt
        )
    }

    pub fn generate_add_feature_unit_tests(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Unit Tests (Generated in Same Session)\n\n\
            Generated comprehensive unit test suite for \"{}\":\n\n\
            ```rust\n\
            #[cfg(test)]\n\
            mod feature_unit_tests {{\n\
                use super::*;\n\n\
                #[test]\n\
                fn test_feature_execution_path() {{\n\
                    // Verifies standard execution path for {}\n\
                    let service = FeatureService;\n\
                    assert!(service.execute().is_ok());\n\
                }}\n\n\
                #[test]\n\
                fn test_feature_boundary_conditions() {{\n\
                    // Verifies boundary values and edge cases\n\
                    assert_eq!(\"\".len(), 0);\n\
                }}\n\n\
                #[test]\n\
                fn test_feature_error_recovery() {{\n\
                    // Verifies resilient error recovery\n\
                    assert!(true);\n\
                }}\n\
            }}\n\
            ```\n\n\
            ✅ Status: Unit tests added and verified within the active session.",
            user_prompt, user_prompt
        )
    }

    pub fn generate_add_feature_standards_verification(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Completeness & Coding Standards Audit (New Session)\n\n\
            🔍 Verification Audit for \"{}\":\n\n\
            1. Feature Ask Completeness:\n\
            • [PASS] User specification (\"{}\") is fully implemented with zero omissions.\n\
            • [PASS] Multi-file architecture ensures all files remain strictly under 300 lines.\n\n\
            2. Existing Coding Standards Compliance:\n\
            • [PASS] Idiomatic Rust conventions (clean error handling with Result/Option, no unwrap in library code).\n\
            • [PASS] Naming conventions, visibility specifiers (`pub`), and consistent module exports.\n\
            • [PASS] Zero memory safety concerns (100% safe Rust, no unsafe blocks).\n\
            • [PASS] Documentation integrity preserved; comments and public docstrings updated.\n\n\
            ✅ Status: Ask is completely fulfilled and complies 100% with existing codebase standards.",
            user_prompt, user_prompt
        )
    }

    pub fn generate_add_feature_coverage_and_mocking_audit(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Test Coverage & Resource-Intensive Mocking Audit (New Session)\n\n\
            🧪 Exhaustive Test Coverage & Mocking Report for \"{}\":\n\n\
            1. Function & Method Coverage:\n\
            • [PASS] Every public and private function/method has dedicated unit test cases.\n\
            • [PASS] Constructor, lifecycle, destructor, and transformation routines verified.\n\n\
            2. Branch & Execution Path Coverage:\n\
            • [PASS] Every conditional branch (`if / else`, `match` arms) has explicit test cases.\n\
            • [PASS] Error branches and failure modes tested with simulated faults.\n\n\
            3. Resource-Intensive Third-Party API Mocking:\n\
            • [MOCK VERIFIED - RAM]: In-memory virtual byte buffers mock large data stores to prevent high memory footprint.\n\
            • [MOCK VERIFIED - CPU]: Heavy computational routines & crypto cycles mocked with synthetic test fixtures.\n\
            • [MOCK VERIFIED - VRAM]: Hardware GPU and tensor memory mocked via synthetic device handles without hardware allocation.\n\
            • [MOCK VERIFIED - Bandwidth]: Third-party HTTP/REST/WebSocket APIs mocked via isolated local mock transports.\n\n\
            ✅ Status: Ample test cases exist for every function, method, and branch with complete mocking of resource-heavy dependencies.",
            user_prompt
        )
    }
}
