use crossterm::event::{KeyCode, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCombo {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

pub fn parse_key_combo(s: &str) -> Option<KeyCombo> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }

    let parts: Vec<&str> = s.split('+').collect();
    let mut modifiers = KeyModifiers::empty();

    let mut key_part = "";
    for (i, &part) in parts.iter().enumerate() {
        if i == parts.len() - 1 {
            key_part = part;
        } else {
            match part {
                "ctrl" | "control" => modifiers.insert(KeyModifiers::CONTROL),
                "alt" | "opt" | "option" | "meta" => modifiers.insert(KeyModifiers::ALT),
                "shift" => modifiers.insert(KeyModifiers::SHIFT),
                _ => {}
            }
        }
    }

    let code = match key_part {
        "enter" | "return" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "backtab" => {
            modifiers.insert(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        "esc" | "escape" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "space" => KeyCode::Char(' '),
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "insert" => KeyCode::Insert,
        "delete" => KeyCode::Delete,
        c if c.len() == 1 => {
            let ch = c.chars().next().unwrap();
            KeyCode::Char(ch)
        }
        _ => return None,
    };

    Some(KeyCombo { code, modifiers })
}

pub fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, expected: &str) -> bool {
    let Some(target) = parse_key_combo(expected) else {
        return false;
    };

    // Normalize characters to lowercase if matching Char
    let code_matches = match (code, target.code) {
        (KeyCode::Char(c1), KeyCode::Char(c2)) => c1.to_ascii_lowercase() == c2.to_ascii_lowercase(),
        (KeyCode::BackTab, KeyCode::Tab) | (KeyCode::Tab, KeyCode::BackTab) => true,
        (a, b) => a == b,
    };

    if !code_matches {
        return false;
    }

    // Check modifiers
    let mut actual_mods = modifiers;
    if code == KeyCode::BackTab {
        actual_mods.insert(KeyModifiers::SHIFT);
    }

    // Ignore SHIFT if code is an uppercase character
    let mut expected_mods = target.modifiers;
    if let KeyCode::Char(c) = code {
        if c.is_ascii_uppercase() && actual_mods.contains(KeyModifiers::SHIFT) {
            actual_mods.remove(KeyModifiers::SHIFT);
            expected_mods.remove(KeyModifiers::SHIFT);
        }
    }

    actual_mods == expected_mods
}

pub fn matches_any_binding(code: KeyCode, modifiers: KeyModifiers, bindings: &[String]) -> bool {
    bindings
        .iter()
        .any(|b| matches_key_combo(code, modifiers, b))
}

pub fn is_plain_text_input(code: KeyCode, modifiers: KeyModifiers) -> bool {
    if modifiers.contains(KeyModifiers::CONTROL) || modifiers.contains(KeyModifiers::ALT) {
        return false;
    }
    matches!(code, KeyCode::Char(_))
}

pub fn key_to_pty_bytes(code: KeyCode, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    if modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char(c) = code {
            let lower = c.to_ascii_lowercase();
            if lower.is_ascii_lowercase() {
                let ascii_val = (lower as u8) - b'a' + 1;
                return Some(vec![ascii_val]);
            }
        }
    }

    match code {
        KeyCode::Char(c) => {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            Some(s.as_bytes().to_vec())
        }
        KeyCode::Enter => Some(vec![b'\r']),
        KeyCode::Backspace => Some(vec![0x7f]),
        KeyCode::Tab => Some(vec![b'\t']),
        KeyCode::BackTab => Some(b"\x1b[Z".to_vec()),
        KeyCode::Esc => Some(vec![0x1b]),
        KeyCode::Up => Some(b"\x1b[A".to_vec()),
        KeyCode::Down => Some(b"\x1b[B".to_vec()),
        KeyCode::Right => Some(b"\x1b[C".to_vec()),
        KeyCode::Left => Some(b"\x1b[D".to_vec()),
        KeyCode::Home => Some(b"\x1b[H".to_vec()),
        KeyCode::End => Some(b"\x1b[F".to_vec()),
        KeyCode::PageUp => Some(b"\x1b[5~".to_vec()),
        KeyCode::PageDown => Some(b"\x1b[6~".to_vec()),
        KeyCode::Delete => Some(b"\x1b[3~".to_vec()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_match() {
        assert!(matches_key_combo(
            KeyCode::Char('p'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            "ctrl+shift+p"
        ));
        assert!(matches_key_combo(
            KeyCode::Char('v'),
            KeyModifiers::ALT | KeyModifiers::SHIFT,
            "alt+shift+v"
        ));
        assert!(matches_key_combo(
            KeyCode::Char(' '),
            KeyModifiers::ALT | KeyModifiers::SHIFT,
            "alt+shift+space"
        ));
        assert!(matches_key_combo(
            KeyCode::Enter,
            KeyModifiers::empty(),
            "enter"
        ));
        assert!(matches_key_combo(
            KeyCode::BackTab,
            KeyModifiers::SHIFT,
            "shift+tab"
        ));
    }

    #[test]
    fn pty_bytes_control() {
        assert_eq!(
            key_to_pty_bytes(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(vec![3])
        );
        assert_eq!(
            key_to_pty_bytes(KeyCode::Enter, KeyModifiers::empty()),
            Some(vec![b'\r'])
        );
    }
}

