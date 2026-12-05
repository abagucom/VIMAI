use ratatui::style::{Color, Modifier, Style};

/// Parses a line of markdown into semantic components for modern TUI display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownLineKind<'a> {
    Heading { level: usize, text: &'a str },
    CodeFence { lang: &'a str },
    CodeFenceEnd,
    Bullet { text: &'a str },
    StatusPass { text: &'a str },
    StatusFail { text: &'a str },
    Normal { text: &'a str },
}

pub fn parse_markdown_line(line: &str) -> MarkdownLineKind<'_> {
    let trimmed = line.trim();

    if trimmed.starts_with("#### ") {
        MarkdownLineKind::Heading {
            level: 4,
            text: line.trim_start().strip_prefix("#### ").unwrap_or(line).trim(),
        }
    } else if trimmed.starts_with("### ") {
        MarkdownLineKind::Heading {
            level: 3,
            text: line.trim_start().strip_prefix("### ").unwrap_or(line).trim(),
        }
    } else if trimmed.starts_with("## ") {
        MarkdownLineKind::Heading {
            level: 2,
            text: line.trim_start().strip_prefix("## ").unwrap_or(line).trim(),
        }
    } else if trimmed.starts_with("# ") {
        MarkdownLineKind::Heading {
            level: 1,
            text: line.trim_start().strip_prefix("# ").unwrap_or(line).trim(),
        }
    } else if trimmed.starts_with("```") {
        let rest = trimmed.strip_prefix("```").unwrap_or("").trim();
        if rest.is_empty() {
            MarkdownLineKind::CodeFenceEnd
        } else {
            MarkdownLineKind::CodeFence { lang: rest }
        }
    } else if trimmed.starts_with("• [PASS]") || trimmed.starts_with("✓") || trimmed.starts_with("✅") {
        MarkdownLineKind::StatusPass { text: line }
    } else if trimmed.starts_with("• [FAIL]") || trimmed.starts_with("✕") || trimmed.starts_with("❌") {
        MarkdownLineKind::StatusFail { text: line }
    } else if trimmed.starts_with("* ") {
        MarkdownLineKind::Bullet {
            text: line.trim_start().strip_prefix("* ").unwrap_or(line).trim(),
        }
    } else if trimmed.starts_with("- ") {
        MarkdownLineKind::Bullet {
            text: line.trim_start().strip_prefix("- ").unwrap_or(line).trim(),
        }
    } else {
        MarkdownLineKind::Normal { text: line }
    }
}

/// Strips markdown bold `**` or `__` markers from a string
pub fn strip_markdown_bold(s: &str) -> String {
    s.replace("**", "").replace("__", "")
}

/// Formats a markdown line for plain-text rendering (no raw ###, sleek modern dividers)
pub fn format_markdown_plain(line: &str) -> String {
    match parse_markdown_line(line) {
        MarkdownLineKind::Heading { level, text } => {
            let icon = match level {
                1 => "✦ ",
                2 => "◆ ",
                3 => "▸ ",
                _ => "▪ ",
            };
            format!("{}{}", icon, strip_markdown_bold(text))
        }
        MarkdownLineKind::CodeFence { lang } => {
            let label = if lang.is_empty() { "code" } else { lang };
            format!("── {} ────────────────────────", label)
        }
        MarkdownLineKind::CodeFenceEnd => {
            "──────────────────────────────".to_string()
        }
        MarkdownLineKind::Bullet { text } => {
            format!("• {}", strip_markdown_bold(text))
        }
        MarkdownLineKind::StatusPass { text } => strip_markdown_bold(text),
        MarkdownLineKind::StatusFail { text } => strip_markdown_bold(text),
        MarkdownLineKind::Normal { text } => strip_markdown_bold(text),
    }
}

/// Formats a markdown line for Ratatui styled rendering
pub fn format_markdown_styled(line: &str) -> (String, Style) {
    match parse_markdown_line(line) {
        MarkdownLineKind::Heading { level, text } => {
            let clean = strip_markdown_bold(text);
            match level {
                1 => (
                    format!("✦ {}", clean),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                2 => (
                    format!("◆ {}", clean),
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
                3 => (
                    format!("▸ {}", clean),
                    Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
                ),
                _ => (
                    format!("▪ {}", clean),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
            }
        }
        MarkdownLineKind::CodeFence { lang } => {
            let label = if lang.is_empty() { "code" } else { lang };
            (
                format!("── {} ────────────────────────", label),
                Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD),
            )
        }
        MarkdownLineKind::CodeFenceEnd => (
            "──────────────────────────────".to_string(),
            Style::default().fg(Color::DarkGray),
        ),
        MarkdownLineKind::Bullet { text } => (
            format!("• {}", strip_markdown_bold(text)),
            Style::default().fg(Color::White),
        ),
        MarkdownLineKind::StatusPass { text } => (
            strip_markdown_bold(text),
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
        ),
        MarkdownLineKind::StatusFail { text } => (
            strip_markdown_bold(text),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        MarkdownLineKind::Normal { text } => {
            let clean = strip_markdown_bold(text);
            let style = if text.starts_with("//") {
                Style::default().fg(Color::LightGreen)
            } else if text.starts_with("▣ ") || text.starts_with("◇ ") || text.starts_with("⌕ ") || text.starts_with("◆ ") {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            (clean, style)
        }
    }
}
