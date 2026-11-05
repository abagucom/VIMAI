use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const DEFAULT_PROMPT_MD: &str = include_str!("../../../prompt.md");

/// Centralized repository of AI prompts loaded from `prompt.md`.
/// Prompts are decoupled from Rust source files and can be customized in `prompt.md`.
#[derive(Debug, Clone)]
pub struct PromptBook {
    // ── Add Feature Autonomous Pipeline Stages ──
    pub add_feature_stage_1: String,
    pub add_feature_stage_2: String,
    pub add_feature_stage_3: String,
    pub add_feature_stage_4: String,

    // ── AICoder Core System / Role Prompts ──
    pub add_feature_system: String,
    pub unit_tests_system: String,
    pub ask_copilot_system: String,
    pub agent_system: String,
    pub summarize_system: String,
    pub explain_system: String,
}

static PROMPT_BOOK_INSTANCE: OnceLock<PromptBook> = OnceLock::new();

impl PromptBook {
    /// Loads prompts from a custom markdown string.
    pub fn parse_markdown(content: &str) -> Self {
        let mut book = Self::empty();
        let mut current_section = "";
        let mut inside_block = false;
        let mut current_text = String::new();

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("### ") {
                current_section = if trimmed.contains("Stage 1") {
                    "stage_1"
                } else if trimmed.contains("Stage 2") {
                    "stage_2"
                } else if trimmed.contains("Stage 3") {
                    "stage_3"
                } else if trimmed.contains("Stage 4") {
                    "stage_4"
                } else if trimmed.contains("Add Feature") {
                    "add_feature"
                } else if trimmed.contains("Unit Tests") {
                    "unit_tests"
                } else if trimmed.contains("Ask Copilot") {
                    "ask"
                } else if trimmed.contains("Agent") {
                    "agent"
                } else if trimmed.contains("Summarize") {
                    "summarize"
                } else if trimmed.contains("Explain") {
                    "explain"
                } else {
                    ""
                };
            } else if trimmed.starts_with("```text") || trimmed == "```" && !inside_block {
                inside_block = true;
                current_text.clear();
            } else if trimmed == "```" && inside_block {
                inside_block = false;
                let text = current_text.trim().to_string();
                match current_section {
                    "stage_1" => book.add_feature_stage_1 = text,
                    "stage_2" => book.add_feature_stage_2 = text,
                    "stage_3" => book.add_feature_stage_3 = text,
                    "stage_4" => book.add_feature_stage_4 = text,
                    "add_feature" => book.add_feature_system = text,
                    "unit_tests" => book.unit_tests_system = text,
                    "ask" => book.ask_copilot_system = text,
                    "agent" => book.agent_system = text,
                    "summarize" => book.summarize_system = text,
                    "explain" => book.explain_system = text,
                    _ => {}
                }
            } else if inside_block {
                if !current_text.is_empty() {
                    current_text.push('\n');
                }
                current_text.push_str(line);
            }
        }

        book
    }

    /// Loads the singleton `PromptBook`, prioritizing a local `prompt.md` file if present,
    /// and falling back to the compile-time embedded `prompt.md`.
    pub fn global() -> &'static PromptBook {
        PROMPT_BOOK_INSTANCE.get_or_init(|| {
            Self::load_from_workspace_or_default(Path::new("prompt.md"))
        })
    }

    /// Attempts to read `prompt.md` from a path, falling back to embedded default.
    pub fn load_from_workspace_or_default(path: &Path) -> Self {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                return Self::parse_markdown(&content);
            }
        }
        Self::parse_markdown(DEFAULT_PROMPT_MD)
    }

    fn empty() -> Self {
        Self {
            add_feature_stage_1: String::new(),
            add_feature_stage_2: String::new(),
            add_feature_stage_3: String::new(),
            add_feature_stage_4: String::new(),
            add_feature_system: String::new(),
            unit_tests_system: String::new(),
            ask_copilot_system: String::new(),
            agent_system: String::new(),
            summarize_system: String::new(),
            explain_system: String::new(),
        }
    }

    /// Formats the stage 1 implementation prompt with the target feature prompt.
    pub fn format_add_feature_stage_1(&self, feature_prompt: &str) -> String {
        self.add_feature_stage_1.replace("{prompt}", feature_prompt)
    }

    /// Formats the stage 2 unit test prompt with the target feature prompt.
    pub fn format_add_feature_stage_2(&self, feature_prompt: &str) -> String {
        if self.add_feature_stage_2.contains("{prompt}") {
            self.add_feature_stage_2.replace("{prompt}", feature_prompt)
        } else {
            self.add_feature_stage_2.clone()
        }
    }

    /// Formats the stage 3 completeness audit prompt with the target feature prompt.
    pub fn format_add_feature_stage_3(&self, feature_prompt: &str) -> String {
        self.add_feature_stage_3.replace("{prompt}", feature_prompt)
    }

    /// Formats the stage 4 branch coverage and resource mocking prompt.
    pub fn format_add_feature_stage_4(&self, feature_prompt: &str) -> String {
        self.add_feature_stage_4.replace("{prompt}", feature_prompt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_book_loads_all_prompts_from_markdown() {
        let book = PromptBook::global();

        // 1. Pipeline prompts
        assert!(book.add_feature_stage_1.contains("300 lines"));
        assert!(book.add_feature_stage_1.contains("{prompt}"));
        assert!(book.add_feature_stage_2.contains("same session"));
        assert!(book.add_feature_stage_3.contains("really complete"));
        assert!(book.add_feature_stage_3.contains("coding standards"));
        assert!(book.add_feature_stage_4.contains("every function/method and every branch"));
        assert!(book.add_feature_stage_4.contains("RAM, CPU, VRAM, and bandwidth"));

        // 2. Section system prompts
        assert!(book.add_feature_system.contains("autonomous AI software engineer"));
        assert!(book.unit_tests_system.contains("comprehensive unit tests"));
        assert!(book.ask_copilot_system.contains("GitHub Copilot"));
        assert!(book.agent_system.contains("autonomous AI coding agent"));
        assert!(book.summarize_system.contains("high-level summary"));
        assert!(book.explain_system.contains("step by step"));

        // 3. Formatting placeholders
        let formatted_s1 = book.format_add_feature_stage_1("Audio Transcriber");
        assert!(formatted_s1.contains("Implement the requested feature: \"Audio Transcriber\""));
        assert!(formatted_s1.contains("300 lines"));
    }

    #[test]
    fn test_prompt_book_custom_file_override_and_fallback() {
        let temp_dir = tempfile::tempdir().unwrap();
        let custom_file = temp_dir.path().join("custom_prompt.md");

        std::fs::write(
            &custom_file,
            "### Stage 1: Custom Feature\n```text\nCustom S1: {prompt}\n```\n### Stage 2: Custom Tests\n```text\nCustom S2\n```\n",
        )
        .unwrap();

        let custom_book = PromptBook::load_from_workspace_or_default(&custom_file);
        assert_eq!(custom_book.format_add_feature_stage_1("My Feature"), "Custom S1: My Feature");
        assert_eq!(custom_book.format_add_feature_stage_2("My Feature"), "Custom S2");

        // Fallback for missing file
        let missing_file = temp_dir.path().join("non_existent.md");
        let fallback_book = PromptBook::load_from_workspace_or_default(&missing_file);
        assert!(fallback_book.add_feature_stage_1.contains("300 lines"));
    }
}
