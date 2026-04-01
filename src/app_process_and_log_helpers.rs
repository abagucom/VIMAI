fn process_command_from_cmdline_bytes(cmdline: &[u8]) -> Option<String> {
    let mut command = String::new();
    for &byte in cmdline {
        if byte == 0 {
            command.push(' ');
        } else {
            command.push(byte as char);
        }
    }
    let command = command.trim().to_string();
    (!command.is_empty()).then_some(command)
}

fn get_process_command(process_pid: u32) -> Option<String> {
    let cmdline_path = format!("/proc/{}/cmdline", process_pid);
    let cmdline_content = std::fs::read(&cmdline_path).ok()?;
    process_command_from_cmdline_bytes(&cmdline_content)
}

fn get_foreground_command(shell_pid: u32) -> Option<String> {
    let stat_path = format!("/proc/{}/stat", shell_pid);
    let stat_content = std::fs::read_to_string(&stat_path).ok()?;
    let parts: Vec<&str> = stat_content.split_whitespace().collect();
    if parts.len() < 8 {
        return None;
    }

    let pgrp = parts[4];
    let tpgid = parts[7];

    if pgrp == tpgid || tpgid == "-1" {
        return None;
    }

    get_process_command(tpgid.parse().ok()?)
}

fn wrap_text_to_lines(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    if text.is_empty() {
        return vec![String::new()];
    }

    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_len = 0;

    for word in text.split_inclusive(char::is_whitespace) {
        let w_len = word.chars().count();
        if current_len + w_len > width {
            if current_len > 0 {
                lines.push(current_line);
            }
            if w_len > width {
                let mut chunk = String::new();
                let mut chunk_len = 0;
                for ch in word.chars() {
                    if chunk_len == width {
                        lines.push(chunk);
                        chunk = String::new();
                        chunk_len = 0;
                    }
                    chunk.push(ch);
                    chunk_len += 1;
                }
                if chunk.trim().is_empty() {
                    current_line = String::new();
                    current_len = 0;
                } else {
                    current_line = chunk;
                    current_len = chunk_len;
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
    lines
}

fn read_last_n_lines_from_file(path: &Path, n: usize) -> VecDeque<String> {
    use std::io::{BufRead, BufReader};
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return VecDeque::new(),
    };
    let metadata = match file.metadata() {
        Ok(m) => m,
        Err(_) => return VecDeque::new(),
    };
    let size = metadata.len();

    let mut file = file;
    if size > 1_000_000 {
        let _ = file.seek(SeekFrom::End(-1_000_000));
    }

    let reader = BufReader::new(file);
    let mut lines = VecDeque::new();

    let iter = if size > 1_000_000 {
        Box::new(reader.lines().skip(1)) as Box<dyn Iterator<Item = _>>
    } else {
        Box::new(reader.lines()) as Box<dyn Iterator<Item = _>>
    };

    for line in iter {
        if let Ok(l) = line {
            lines.push_back(l);
            if lines.len() > n {
                lines.pop_front();
            }
        }
    }
    lines
}
