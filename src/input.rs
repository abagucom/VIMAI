use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::ShortcutBindings;

pub(crate) fn parse_key_combo(combo: &str) -> (KeyCode, KeyModifiers) {
    let mut modifiers = KeyModifiers::empty();
    let mut code = KeyCode::Null;

    for part in combo.split('+') {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" => modifiers.insert(KeyModifiers::CONTROL),
            "alt" => modifiers.insert(KeyModifiers::ALT),
            "shift" => modifiers.insert(KeyModifiers::SHIFT),
            "enter" => code = KeyCode::Enter,
            "esc" | "escape" => code = KeyCode::Esc,
            "tab" => code = KeyCode::Tab,
            "space" => code = KeyCode::Char(' '),
            "up" => code = KeyCode::Up,
            "down" => code = KeyCode::Down,
            "left" => code = KeyCode::Left,
            "right" => code = KeyCode::Right,
            "pageup" => code = KeyCode::PageUp,
            "pagedown" => code = KeyCode::PageDown,
            _ if part.chars().count() == 1 => {
                code = KeyCode::Char(part.chars().next().unwrap_or_default())
            }
            _ => {}
        }
    }

    (code, modifiers)
}

pub(crate) fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, combo: &str) -> bool {
    let mut actual_modifiers = modifiers;
    if let KeyCode::Char(character) = code {
        if character.is_ascii_uppercase()
            || character == '?'
            || character == '{'
            || character == '}'
            || character == '+'
            || character == '|'
        {
            actual_modifiers.insert(KeyModifiers::SHIFT);
        }
    }

    let (target_code, target_modifiers) = parse_key_combo(combo);

    let mut normalized_code = code;
    let mut normalized_target = target_code;

    if let KeyCode::Char(character) = code {
        normalized_code = KeyCode::Char(character.to_ascii_lowercase());
    }
    if let KeyCode::Char(character) = target_code {
        normalized_target = KeyCode::Char(character.to_ascii_lowercase());
    }

    if normalized_code == KeyCode::Char('/')
        && actual_modifiers.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char('?')
    {
        normalized_code = KeyCode::Char('?');
    }
    if normalized_code == KeyCode::Char('{')
        && actual_modifiers.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char('[')
    {
        normalized_code = KeyCode::Char('[');
    }
    if normalized_code == KeyCode::Char('}')
        && actual_modifiers.contains(KeyModifiers::SHIFT)
        && normalized_target == KeyCode::Char(']')
    {
        normalized_code = KeyCode::Char(']');
    }

    normalized_code == normalized_target && actual_modifiers == target_modifiers
}

pub(crate) fn matches_shortcut_bindings(
    code: KeyCode,
    modifiers: KeyModifiers,
    bindings: &ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| matches_key_combo(code, modifiers, binding))
}

pub(crate) fn is_plain_text_input(modifiers: KeyModifiers) -> bool {
    modifiers.is_empty() || modifiers == KeyModifiers::SHIFT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_key_combo_supports_common_keys() {
        let (code, modifiers) = parse_key_combo("ctrl+shift+pageup");
        assert_eq!(code, KeyCode::PageUp);
        assert!(modifiers.contains(KeyModifiers::CONTROL));
        assert!(modifiers.contains(KeyModifiers::SHIFT));
    }

    #[test]
    fn matches_key_combo_normalizes_shifted_characters() {
        assert!(matches_key_combo(
            KeyCode::Char('?'),
            KeyModifiers::SHIFT,
            "shift+?",
        ));
        assert!(matches_key_combo(
            KeyCode::Char('X'),
            KeyModifiers::NONE,
            "shift+x",
        ));
        assert!(!matches_key_combo(
            KeyCode::Char('x'),
            KeyModifiers::ALT,
            "ctrl+x",
        ));
    }

    #[test]
    fn matches_shortcut_bindings_checks_all_candidates() {
        let bindings = ShortcutBindings::new(&["ctrl+x", "g"]);
        assert!(matches_shortcut_bindings(
            KeyCode::Char('x'),
            KeyModifiers::CONTROL,
            &bindings,
        ));
        assert!(matches_shortcut_bindings(
            KeyCode::Char('g'),
            KeyModifiers::NONE,
            &bindings,
        ));
    }

    #[test]
    fn plain_text_input_allows_shift_only() {
        assert!(is_plain_text_input(KeyModifiers::NONE));
        assert!(is_plain_text_input(KeyModifiers::SHIFT));
        assert!(!is_plain_text_input(KeyModifiers::CONTROL));
    }
}
