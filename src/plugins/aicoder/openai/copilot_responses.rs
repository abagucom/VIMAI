use super::{AiCoderSection, ChatMessage, DummyOpenAiClient};

fn extract_code_symbols(code: &str, file_name: &str) -> String {
    let mut items = Vec::new();
    for line in code.lines() {
        let t = line.trim();
        if let Some(name_part) = t.strip_prefix("pub fn ").or_else(|| t.strip_prefix("fn ")) {
            if let Some((name, _)) = name_part.split_once('(') {
                let clean_name = name.trim();
                let formatted = format!("`{}()`", clean_name);
                if !clean_name.is_empty() && !items.contains(&formatted) {
                    items.push(formatted);
                }
            }
        } else if let Some(name_part) = t
            .strip_prefix("pub struct ")
            .or_else(|| t.strip_prefix("struct "))
        {
            let name = name_part.split_whitespace().next().unwrap_or("").trim_end_matches('{');
            let formatted = format!("struct `{}`", name);
            if !name.is_empty() && !items.contains(&formatted) {
                items.push(formatted);
            }
        } else if let Some(name_part) = t
            .strip_prefix("pub enum ")
            .or_else(|| t.strip_prefix("enum "))
        {
            let name = name_part.split_whitespace().next().unwrap_or("").trim_end_matches('{');
            let formatted = format!("enum `{}`", name);
            if !name.is_empty() && !items.contains(&formatted) {
                items.push(formatted);
            }
        }
        if items.len() >= 4 {
            break;
        }
    }

    if items.is_empty() {
        format!("module `{}`", file_name)
    } else {
        items.join(", ")
    }
}

impl DummyOpenAiClient {
    pub(super) fn generate_dummy_response_with_history(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_name: &str,
        code: &str,
        session_history: &[ChatMessage],
    ) -> String {
        let identified_items = extract_code_symbols(code, file_name);
        let history_context = if !session_history.is_empty() {
            format!(
                "• Session Context: Preserving conversation history from {} prior turn(s).\n",
                session_history.len() / 2
            )
        } else {
            String::new()
        };

        match section {
            AiCoderSection::Summarize => format!(
                "### Summary for `{}` [{}]\n\n\
                ◈ Overview:\n\
                {}\
                This module encapsulates the core logic and interface for {}.\n\n\
                ◫ Architecture & Key Components:\n\
                • Key symbols: {}\n\
                • Modular separation of data representation and behavior.\n\
                • Error propagation and clean lifecycle management.\n\n\
                ↻ Execution Flow:\n\
                1. Initializes internal state and environment parameters.\n\
                2. Dispatches and processes domain operations.\n\
                3. Produces synchronized results for caller subsystems.",
                file_name, self.model, history_context, file_name, identified_items
            ),
            AiCoderSection::Explain => format!(
                "### Code Explanation for `{}` [{}]\n\n\
                {}\
                ⌕ Step-by-Step Walkthrough:\n\
                1. Component Setup: Prepares state structures ({}) and sets defaults.\n\
                2. Input Handling: Validates inputs and translates them into actions.\n\
                3. Core Processing: Executes core logic safely ensuring memory and thread safety.\n\
                4. Results: Returns structured values and error diagnostics.\n\n\
                ⚙ Key Symbols:\n\
                • Identified: {}\n\n\
                ◆ Edge Cases & Boundary Handling:\n\
                • Empty inputs and missing paths are guarded against.\n\
                • Bounds checking prevents out-of-range indexing.",
                file_name, self.model, history_context, identified_items, identified_items
            ),
            AiCoderSection::UnitTests => format!(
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
            ),
            AiCoderSection::Ask => {
                let question = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("How does this code work?");
                format!(
                    "### Copilot Answer for `{}` [{}]\n\n\
                    ▸ Question: \"{}\"\n\n\
                    {}\
                    ✦ Explanation & Guidance:\n\
                    • In `{}`: This module encapsulates the logic and definitions for {}.\n\
                    • Key symbols: {}.\n\
                    • Answer:\n\
                    Based on the implementation, {}.\n\n\
                    ```rust\n\
                    // Example pattern related to \"{}\"\n\
                    // Target: {}\n\
                    ```\n\n\
                    Feel free to ask follow-up questions about this code!",
                    file_name,
                    self.model,
                    question,
                    history_context,
                    file_name,
                    file_name,
                    identified_items,
                    question,
                    question,
                    file_name
                )
            }
            AiCoderSection::AddFlow => {
                let prompt_text = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Add Flow Task");
                let session_context = if !session_history.is_empty() {
                    format!(
                        "• Session Context: Preserving conversation history from {} prior turn(s).\n• Session Type: Shared Linked Session\n",
                        session_history.len() / 2
                    )
                } else {
                    "• Session Context: Independent card session context.\n• Session Type: Independent Session\n".to_string()
                };
                format!(
                    "### Add Flow: `{}` [{}]\n\n\
                    ◈ Execution Context:\n\
                    {}\
                    • Target: `{}`\n\n\
                    ◎ Prompt:\n\
                    {}\n\n\
                    ✦ Execution Result:\n\
                    Card task completed successfully with validated AST state and clean contracts.",
                    prompt_text, self.model, session_context, file_name, prompt_text
                )
            }
        }
    }
}
