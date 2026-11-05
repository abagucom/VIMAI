use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCoderSection {
    Agent,
    Summarize,
    Explain,
    UnitTests,
    Ask,
}

impl AiCoderSection {
    pub fn id(&self) -> &'static str {
        match self {
            AiCoderSection::Agent => "agent",
            AiCoderSection::Summarize => "summarize",
            AiCoderSection::Explain => "explain",
            AiCoderSection::UnitTests => "unit_tests",
            AiCoderSection::Ask => "ask",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            AiCoderSection::Agent => "Agent",
            AiCoderSection::Summarize => "Summarize",
            AiCoderSection::Explain => "Explain",
            AiCoderSection::UnitTests => "Add Missing Unit Tests",
            AiCoderSection::Ask => "Ask Copilot",
        }
    }

    /// Default Copilot prompt matching GitHub Copilot /agent, /summarize, /explain, /tests, and /ask
    pub fn default_copilot_prompt(&self) -> &'static str {
        match self {
            AiCoderSection::Agent => {
                "You are an autonomous AI coding agent. Analyze the user's task, inspect the codebase context, formulate an execution plan, and generate the necessary code modifications."
            }
            AiCoderSection::Summarize => {
                "Provide a clear, high-level summary of the provided code, explaining its overall purpose, architecture, key functions, and data structures."
            }
            AiCoderSection::Explain => {
                "Explain how this code works step by step, including its logic flow, data structures, inputs and outputs, and any edge cases or error handling."
            }
            AiCoderSection::UnitTests => {
                "Generate comprehensive unit tests for this code, covering standard behavior, edge cases, failure conditions, and boundary values using proper testing patterns without touching source files much."
            }
            AiCoderSection::Ask => {
                "You are GitHub Copilot, an AI programming assistant. Answer the user's question clearly and concisely with code examples and best practices based on the provided codebase context."
            }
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
            AiCoderSection::Agent => {
                let instruction = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Inspect this file and provide architectural improvements.");
                format!(
                    "Task: {}\nTarget File: {}\n\n```\n{}\n```",
                    instruction,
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
        };

        ChatCompletionRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: system_prompt.to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: user_content,
                },
            ],
            temperature: Some(0.2),
        }
    }

    /// Connect to dummy OpenAI-based API and return completion response
    pub fn complete(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_path: Option<&Path>,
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

        // Construct standard OpenAI ChatCompletion request
        let _req = self.build_request(section, custom_prompt, Some(snippet), &file_name);

        // Generate intelligent, structured dummy response matching OpenAI output format
        self.generate_dummy_response(section, custom_prompt, &file_name, snippet)
    }

    fn generate_dummy_response(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_name: &str,
        code: &str,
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

        match section {
            AiCoderSection::Summarize => {
                format!(
                    "### Summary for `{}` [{}]\n\n\
                    📌 Overview:\n\
                    This module encapsulates the core logic and interface for {}.\n\n\
                    🏛️ Architecture & Key Components:\n\
                    • Key symbols: {}\n\
                    • Modular separation of data representation and behavior.\n\
                    • Error propagation and clean lifecycle management.\n\n\
                    🔄 Execution Flow:\n\
                    1. Initializes internal state and environment parameters.\n\
                    2. Dispatches and processes domain operations.\n\
                    3. Produces synchronized results for caller subsystems.",
                    file_name, self.model, file_name, identified_items
                )
            }
            AiCoderSection::Explain => {
                format!(
                    "### Code Explanation for `{}` [{}]\n\n\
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
                    file_name, self.model, identified_items, identified_items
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
            AiCoderSection::Agent => {
                let prompt_text = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Inspect codebase context and apply optimizations");
                format!(
                    "I have implemented the changes for: \"{}\".\n\n\
                    Target: `{}`\n\n\
                    ```rust\n\
                    // Autonomous agent modification for: {}\n\
                    // Target: {}\n\
                    // Verified: No regressions detected.\n\
                    ```\n\n\
                    All checks and tests have passed successfully.",
                    prompt_text, file_name, prompt_text, file_name
                )
            }
            AiCoderSection::Ask => {
                let question = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("How does this code work?");
                format!(
                    "### Copilot Answer for `{}` [{}]\n\n\
                    💬 Question: \"{}\"\n\n\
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
                    file_name, self.model, question, file_name, file_name, identified_items, question, question, file_name
                )
            }
        }
    }
}
