use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptVisualLine {
    pub char_start: usize,
    pub char_end: usize,
    pub text: String,
}

/// Wraps multi-paragraph text at display width `wrap_width` while tracking global char ranges.
pub fn compute_prompt_visual_lines(text: &str, wrap_width: usize) -> Vec<PromptVisualLine> {
    let wrap_w = wrap_width.max(10);
    if text.is_empty() {
        return vec![PromptVisualLine {
            char_start: 0,
            char_end: 0,
            text: String::new(),
        }];
    }

    let mut visual_lines = Vec::new();
    let mut global_char_idx = 0;

    for (p_idx, para) in text.split('\n').enumerate() {
        if p_idx > 0 {
            global_char_idx += 1;
        }
        let para_chars: Vec<char> = para.chars().collect();
        if para_chars.is_empty() {
            visual_lines.push(PromptVisualLine {
                char_start: global_char_idx,
                char_end: global_char_idx,
                text: String::new(),
            });
            continue;
        }

        let mut idx = 0;
        while idx < para_chars.len() {
            let line_start = global_char_idx + idx;
            let mut line_end_idx = idx;
            let mut cur_w = 0;
            let mut last_space = None;

            while line_end_idx < para_chars.len() {
                let ch = para_chars[line_end_idx];
                let ch_w = ch.width().unwrap_or(1);
                if cur_w + ch_w > wrap_w && line_end_idx > idx {
                    break;
                }
                cur_w += ch_w;
                if ch == ' ' {
                    last_space = Some(line_end_idx);
                }
                line_end_idx += 1;
            }

            let break_at = if line_end_idx < para_chars.len() {
                last_space.filter(|&sp| sp > idx).map(|sp| sp + 1).unwrap_or(line_end_idx)
            } else {
                line_end_idx
            };

            let line_str: String = para_chars[idx..break_at].iter().collect();
            let line_end = global_char_idx + break_at;
            visual_lines.push(PromptVisualLine {
                char_start: line_start,
                char_end: line_end,
                text: line_str,
            });
            idx = break_at;
        }
        global_char_idx += para_chars.len();
    }

    if visual_lines.is_empty() {
        vec![PromptVisualLine {
            char_start: 0,
            char_end: 0,
            text: String::new(),
        }]
    } else {
        visual_lines
    }
}

pub fn find_cursor_visual_pos(visual_lines: &[PromptVisualLine], cursor: usize) -> (usize, usize) {
    if visual_lines.is_empty() {
        return (0, 0);
    }
    for (i, line) in visual_lines.iter().enumerate() {
        let is_last = i + 1 == visual_lines.len();
        if is_last
            || cursor < line.char_end
            || (i + 1 < visual_lines.len() && cursor < visual_lines[i + 1].char_start)
        {
            let col = cursor
                .saturating_sub(line.char_start)
                .min(line.char_end.saturating_sub(line.char_start));
            return (i, col);
        }
    }
    let last_idx = visual_lines.len() - 1;
    let col = cursor
        .saturating_sub(visual_lines[last_idx].char_start)
        .min(visual_lines[last_idx].char_end.saturating_sub(visual_lines[last_idx].char_start));
    (last_idx, col)
}

pub fn prompt_move_up(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, cur_col) = find_cursor_visual_pos(&lines, cursor);
    if cur_line > 0 {
        let target_line = &lines[cur_line - 1];
        let target_len = target_line.char_end.saturating_sub(target_line.char_start);
        target_line.char_start + cur_col.min(target_len)
    } else {
        lines[0].char_start
    }
}

pub fn prompt_move_down(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, cur_col) = find_cursor_visual_pos(&lines, cursor);
    if cur_line + 1 < lines.len() {
        let target_line = &lines[cur_line + 1];
        let target_len = target_line.char_end.saturating_sub(target_line.char_start);
        target_line.char_start + cur_col.min(target_len)
    } else {
        lines[lines.len() - 1].char_end
    }
}

pub fn prompt_move_home(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, _) = find_cursor_visual_pos(&lines, cursor);
    let target = lines[cur_line].char_start;
    if cursor == target && cur_line > 0 { 0 } else { target }
}

pub fn prompt_move_end(text: &str, cursor: usize, wrap_width: usize) -> usize {
    let lines = compute_prompt_visual_lines(text, wrap_width);
    let (cur_line, _) = find_cursor_visual_pos(&lines, cursor);
    let target = lines[cur_line].char_end;
    let total_chars = text.chars().count();
    if cursor == target && cur_line + 1 < lines.len() {
        total_chars
    } else {
        target
    }
}
