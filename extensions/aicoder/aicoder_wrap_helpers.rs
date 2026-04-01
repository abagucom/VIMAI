fn wrap_text_to_lines(text: &str, width: usize) -> Vec<String> {
    if width == 0 { return vec![text.to_string()]; }
    if text.is_empty() { return vec![String::new()]; }
    
    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_len = 0;
    
    for word in text.split_inclusive(char::is_whitespace) {
        let w_len = word.chars().count();
        if current_len + w_len > width {
            if current_len > 0 {
                lines.push(current_line);
                current_len = 0;
            }
            if w_len > width {
                let mut chunk = String::new();
                for ch in word.chars() {
                    if current_len == width {
                        lines.push(chunk);
                        chunk = String::new();
                        current_len = 0;
                    }
                    chunk.push(ch);
                    current_len += 1;
                }
                if chunk.trim().is_empty() {
                    current_line = String::new();
                    current_len = 0;
                } else {
                    current_line = chunk;
                }
            } else {
                current_line = word.to_string();
                current_len = w_len;
            }
        } else {
            current_line.push_str(word);
            current_len += w_len;
        }
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn wrap_styled_line(line: Line<'static>, width: usize) -> Vec<Line<'static>> {
    if width == 0 || line.width() <= width {
        return vec![line];
    }

    let mut result = Vec::new();
    let mut current_spans = Vec::new();
    let mut current_line_width = 0;

    for span in line.spans {
        let style = span.style;
        let content = span.content.to_string();
        
        let mut words = Vec::new();
        let mut current_word = String::new();
        for ch in content.chars() {
            current_word.push(ch);
            if ch.is_whitespace() {
                words.push(current_word.clone());
                current_word.clear();
            }
        }
        if !current_word.is_empty() {
            words.push(current_word);
        }

        for word in words {
            let word_chars: Vec<char> = word.chars().collect();
            let word_width = word_chars.len();
            
            if current_line_width + word_width > width && current_line_width > 0 {
                result.push(Line::from(std::mem::take(&mut current_spans)));
                current_line_width = 0;
            }

            if word_width > width {
                let mut start = 0;
                while start < word_width {
                    let available = width - current_line_width;
                    if available == 0 {
                        result.push(Line::from(std::mem::take(&mut current_spans)));
                        current_line_width = 0;
                        continue;
                    }
                    let end = (start + available).min(word_width);
                    let chunk: String = word_chars[start..end].iter().collect();
                    current_spans.push(Span::styled(chunk, style));
                    
                    if end < word_width {
                        result.push(Line::from(std::mem::take(&mut current_spans)));
                        current_line_width = 0;
                        start = end;
                    } else {
                        current_line_width = word_chars[start..end].len();
                        start = end;
                    }
                }
            } else {
                current_spans.push(Span::styled(word, style));
                current_line_width += word_width;
            }
        }
    }

    if !current_spans.is_empty() {
        result.push(Line::from(current_spans));
    }

    result
}

#[cfg(test)]
mod helper_tests {
    use super::*;

    #[test]
    fn coder_endpoint_from_url_basics() {
        let ep = CoderEndpoint::from_url("http://localhost:11434/api/generate");
        assert_eq!(ep.host, "localhost");
        assert_eq!(ep.port, 11434);
        assert_eq!(ep.path, "/api/generate");

        let ep2 = CoderEndpoint::from_url("127.0.0.1:8787");
        assert_eq!(ep2.host, "127.0.0.1");
        assert_eq!(ep2.port, 8787);
        assert_eq!(ep2.path, "/ai"); 
    }

    #[test]
    fn normalize_endpoint_path_behaviour() {
        assert_eq!(normalize_endpoint_path("/api/v1"), "/api/v1");
        let path = "api/v1/";
        assert_eq!(normalize_endpoint_path(path), "/api/v1");
        assert_eq!(normalize_endpoint_path(""), CODER_ENDPOINT_PATH);
    }

    #[test]
    fn wrap_text_to_lines_behaviour() {
        let lines = wrap_text_to_lines("hello world", 5);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "hello");
        assert_eq!(lines[1], "world");
    }
}
