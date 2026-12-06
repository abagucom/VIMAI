use std::collections::HashMap;
use std::path::Path;

use crate::flow_canvas::edge::{FlowEdge, LinkSessionMode};

use super::super::openai::{AiCoderSection, ChatMessage, DummyOpenAiClient};

pub(super) fn build_effective_prompt(prompt: &str, files: &[String]) -> String {
    if !files.is_empty() && !prompt.contains(&files[0]) {
        format!("{}\n\nAttached Files: {}", prompt, files.join(", "))
    } else {
        prompt.to_string()
    }
}

pub(super) fn push_session_turn(
    session: &mut Vec<ChatMessage>,
    user_content: String,
    assistant_content: String,
) {
    session.push(ChatMessage {
        role: "user".to_string(),
        content: user_content,
    });
    session.push(ChatMessage {
        role: "assistant".to_string(),
        content: assistant_content,
    });
}

pub(super) fn run_prompt_in_session(
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    prompt: &str,
    session: &mut Vec<ChatMessage>,
) -> String {
    let res = openai.complete_with_history(AiCoderSection::AddFlow, Some(prompt), file_path, session);
    push_session_turn(session, prompt.to_string(), res.clone());
    res
}

pub(super) fn collect_parent_session_in(
    edges: &[FlowEdge],
    topo_order: &[String],
    card_id: &str,
    card_sessions: &HashMap<String, Vec<ChatMessage>>,
    base_session: &[ChatMessage],
) -> Vec<ChatMessage> {
    let incoming: Vec<&FlowEdge> = edges.iter().filter(|e| e.to_id == card_id).collect();
    let has_continue_parent = incoming
        .iter()
        .any(|e| e.session_mode == LinkSessionMode::Continue);
    let mut session = if incoming.is_empty() || has_continue_parent {
        base_session.to_vec()
    } else {
        Vec::new()
    };
    for parent_id in topo_order {
        if parent_id == card_id {
            continue;
        }
        let continues_from_parent = incoming
            .iter()
            .any(|e| e.from_id == *parent_id && e.session_mode == LinkSessionMode::Continue);
        if !continues_from_parent {
            continue;
        }
        if let Some(parent_hist) = card_sessions.get(parent_id) {
            for msg in parent_hist {
                if !session
                    .iter()
                    .any(|m: &ChatMessage| m.role == msg.role && m.content == msg.content)
                {
                    session.push(msg.clone());
                }
            }
        }
    }
    session
}

/// Extracts an explicit loop iteration count from config text (e.g. `3`, `count=3`, `range(3)`).
pub(super) fn parse_loop_repeat_count(prompt: &str) -> Option<usize> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(n) = trimmed.parse::<usize>() {
        return (1..=20).contains(&n).then_some(n);
    }

    let lower = trimmed.to_lowercase();
    for needle in ["range(", "repeat ", "count=", "count:", "loop ", "iterations="] {
        if let Some(idx) = lower.find(needle) {
            let after = &lower[idx + needle.len()..];
            let digits: String = after
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = digits.parse::<usize>() {
                if (1..=20).contains(&n) {
                    return Some(n);
                }
            }
        }
    }

    let words: Vec<&str> = lower.split_whitespace().collect();
    for win in words.windows(2) {
        if matches!(
            win[1].trim_end_matches(|c: char| !c.is_ascii_alphanumeric()),
            "time" | "times" | "iteration" | "iterations"
        ) {
            if let Ok(n) = win[0].parse::<usize>() {
                if (1..=20).contains(&n) {
                    return Some(n);
                }
            }
        }
    }

    None
}
