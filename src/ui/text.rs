use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::shared::prompt_cursor::{compute_prompt_visual_lines, find_cursor_visual_pos};

/// Converts styled ratatui `Line`s into plain text strings by concatenating span contents.
pub fn lines_to_plain(lines: &[Line<'_>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        })
        .collect()
}

/// Word-wraps `text` with `first_prefix` on line 0 and `cont_indent` on wrapped lines.
pub fn wrap_prefixed_words(
    first_prefix: &str,
    cont_indent: &str,
    text: &str,
    max_width: usize,
) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return vec![first_prefix.to_string()];
    }

    let mut result = Vec::new();
    let mut current_line = String::from(first_prefix);
    let mut current_width = first_prefix.width();

    for word in words {
        let word_width = word.width();
        let at_line_start = current_line == first_prefix || current_line == cont_indent;
        let space_needed = if at_line_start { 0 } else { 1 };

        if current_width + space_needed + word_width <= max_width {
            if space_needed > 0 {
                current_line.push(' ');
                current_width += 1;
            }
            current_line.push_str(word);
            current_width += word_width;
        } else if word_width > max_width {
            if !current_line.trim().is_empty() && !at_line_start {
                result.push(current_line);
                current_line = cont_indent.to_string();
                current_width = cont_indent.width();
            }
            let mut chunk = String::new();
            let mut chunk_w = 0;
            for c in word.chars() {
                let cw = c.width().unwrap_or(1);
                if chunk_w + cw > max_width && !chunk.is_empty() {
                    result.push(chunk);
                    chunk = String::new();
                    chunk_w = 0;
                }
                chunk.push(c);
                chunk_w += cw;
            }
            if !chunk.is_empty() {
                current_line = format!("{}{}", cont_indent, chunk);
                current_width = cont_indent.width() + chunk_w;
            }
        } else {
            if !current_line.trim().is_empty() && !at_line_start {
                result.push(current_line);
            }
            current_line = format!("{}{}", cont_indent, word);
            current_width = cont_indent.width() + word_width;
        }
    }

    if !current_line.trim().is_empty() {
        result.push(current_line);
    }
    if result.is_empty() {
        vec![first_prefix.to_string()]
    } else {
        result
    }
}

/// Wraps a single line of text within `max_width`, preserving markdown bullet/numbered hanging indentation.
pub fn wrap_text_line(line: &str, max_width: usize) -> Vec<String> {
    let max_width = max_width.max(15);
    if line.trim().is_empty() {
        return vec![String::new()];
    }
    if line.width() <= max_width {
        return vec![line.to_string()];
    }

    let (prefix, cont_indent, content): (&str, String, &str) =
        if let Some(rest) = line.strip_prefix("• ") {
            ("• ", "  ".to_string(), rest)
        } else if let Some(rest) = line.strip_prefix("- ") {
            ("- ", "  ".to_string(), rest)
        } else if let Some(rest) = line.strip_prefix("* ") {
            ("* ", "  ".to_string(), rest)
        } else if let Some(dot_idx) = line.find(". ") {
            let candidate = &line[..dot_idx];
            if !candidate.is_empty() && candidate.chars().all(|c| c.is_ascii_digit()) {
                let full_prefix = &line[..dot_idx + 2];
                (
                    full_prefix,
                    " ".repeat(full_prefix.width()),
                    &line[dot_idx + 2..],
                )
            } else {
                ("", String::new(), line)
            }
        } else if let Some(rest) = line.strip_prefix("Active Mode: ") {
            ("Active Mode: ", "  ".to_string(), rest)
        } else {
            ("", String::new(), line)
        };

    if content.split_whitespace().next().is_none() {
        return vec![line.to_string()];
    }
    wrap_prefixed_words(prefix, &cont_indent, content, max_width)
}

/// Splits `text` into styled spans highlighting either the first or all matches of `query`.
pub fn highlight_query_spans(
    text: &str,
    query: &str,
    case_insensitive: bool,
    first_only: bool,
    base_style: Style,
    match_style: Style,
) -> Vec<Span<'static>> {
    if query.is_empty() {
        return vec![Span::styled(text.to_string(), base_style)];
    }
    let hay = if case_insensitive {
        text.to_lowercase()
    } else {
        text.to_string()
    };
    let needle = if case_insensitive {
        query.to_lowercase()
    } else {
        query.to_string()
    };
    if needle.is_empty() {
        return vec![Span::styled(text.to_string(), base_style)];
    }

    let mut spans = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = hay[cursor..].find(&needle) {
        let abs = cursor + rel;
        if abs > cursor {
            spans.push(Span::styled(text[cursor..abs].to_string(), base_style));
        }
        let end = abs + needle.len();
        if end <= text.len() && text.is_char_boundary(abs) && text.is_char_boundary(end) {
            spans.push(Span::styled(text[abs..end].to_string(), match_style));
            cursor = end;
            if first_only {
                break;
            }
        } else {
            break;
        }
    }
    if cursor < text.len() {
        spans.push(Span::styled(text[cursor..].to_string(), base_style));
    }
    if spans.is_empty() {
        spans.push(Span::styled(text.to_string(), base_style));
    }
    spans
}

/// Renders a multi-line prompt input field with optional inline yellow cursor highlight.
pub fn push_wrapped_prompt_input_lines(
    lines: &mut Vec<Line<'static>>,
    input: &str,
    is_editing: bool,
    cursor: usize,
    max_w: usize,
    placeholder: &str,
    muted_fg: Color,
) {
    if input.is_empty() && !is_editing {
        lines.push(Line::from(Span::styled(
            placeholder.to_string(),
            Style::default().fg(muted_fg),
        )));
        return;
    }

    let prompt_width = max_w.saturating_sub(2).max(10);
    let visual_lines = compute_prompt_visual_lines(input, prompt_width);
    let (cursor_line, cursor_col) = find_cursor_visual_pos(&visual_lines, cursor);
    let active_style = if is_editing {
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };

    for (idx, v_line) in visual_lines.iter().enumerate() {
        let prefix = if idx == 0 { "> " } else { "  " };
        let mut spans = vec![Span::styled(prefix, active_style)];

        if is_editing && idx == cursor_line {
            let chars: Vec<char> = v_line.text.chars().collect();
            let before: String = chars.iter().take(cursor_col).collect();
            if !before.is_empty() {
                spans.push(Span::styled(before, active_style));
            }
            if cursor_col < chars.len() {
                let ch = chars[cursor_col];
                let after: String = chars.iter().skip(cursor_col + 1).collect();
                spans.push(Span::styled(
                    ch.to_string(),
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ));
                if !after.is_empty() {
                    spans.push(Span::styled(after, active_style));
                }
            } else {
                spans.push(Span::styled("_", active_style));
            }
        } else {
            spans.push(Span::styled(v_line.text.clone(), active_style));
        }
        lines.push(Line::from(spans));
    }
}
