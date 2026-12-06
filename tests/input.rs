use crossterm::event::{KeyCode, KeyModifiers};
use vimai::input::{
    is_chord_prefix, is_plain_text_input, key_to_pty_bytes, matches_any_binding, matches_chord,
    matches_key_combo, parse_key_combo, KeyCombo,
};

#[test]
fn parse_key_combo_simple_char() {
    let combo = parse_key_combo("a").unwrap();
    assert_eq!(combo.code, KeyCode::Char('a'));
    assert_eq!(combo.modifiers, KeyModifiers::empty());
}

#[test]
fn parse_key_combo_ctrl_modifier() {
    let combo = parse_key_combo("ctrl+p").unwrap();
    assert_eq!(combo.code, KeyCode::Char('p'));
    assert_eq!(combo.modifiers, KeyModifiers::CONTROL);
}

#[test]
fn parse_key_combo_alt_shift_modifier() {
    let combo = parse_key_combo("alt+shift+v").unwrap();
    assert_eq!(combo.code, KeyCode::Char('v'));
    assert_eq!(combo.modifiers, KeyModifiers::ALT | KeyModifiers::SHIFT);
}

#[test]
fn parse_key_combo_enter() {
    let combo = parse_key_combo("enter").unwrap();
    assert_eq!(combo.code, KeyCode::Enter);
}

#[test]
fn parse_key_combo_f_key() {
    let combo = parse_key_combo("f2").unwrap();
    assert_eq!(combo.code, KeyCode::F(2));
}

#[test]
fn parse_key_combo_space() {
    let combo = parse_key_combo("alt+shift+space").unwrap();
    assert_eq!(combo.code, KeyCode::Char(' '));
    assert_eq!(combo.modifiers, KeyModifiers::ALT | KeyModifiers::SHIFT);
}

#[test]
fn parse_key_combo_shift_tab() {
    let combo = parse_key_combo("shift+tab").unwrap();
    assert_eq!(combo.code, KeyCode::BackTab);
}

#[test]
fn matches_key_combo_ctrl_shift_p() {
    assert!(matches_key_combo(
        KeyCode::Char('p'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        "ctrl+shift+p"
    ));
}

#[test]
fn matches_key_combo_alt_shift_v() {
    assert!(matches_key_combo(
        KeyCode::Char('v'),
        KeyModifiers::ALT | KeyModifiers::SHIFT,
        "alt+shift+v"
    ));
}

#[test]
fn matches_key_combo_enter() {
    assert!(matches_key_combo(
        KeyCode::Enter,
        KeyModifiers::empty(),
        "enter"
    ));
}

#[test]
fn matches_key_combo_f2_case_insensitive() {
    assert!(matches_key_combo(
        KeyCode::F(2),
        KeyModifiers::empty(),
        "f2"
    ));
    assert!(matches_key_combo(
        KeyCode::F(2),
        KeyModifiers::empty(),
        "F2"
    ));
}

#[test]
fn matches_key_combo_no_match() {
    assert!(!matches_key_combo(
        KeyCode::Char('x'),
        KeyModifiers::CONTROL,
        "ctrl+p"
    ));
}

#[test]
fn matches_any_binding_finds_match() {
    let bindings = vec!["ctrl+p".to_string(), "alt+shift+p".to_string()];
    assert!(matches_any_binding(
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
        &bindings
    ));
}

#[test]
fn matches_any_binding_no_match() {
    let bindings = vec!["ctrl+p".to_string()];
    assert!(!matches_any_binding(
        KeyCode::Char('q'),
        KeyModifiers::CONTROL,
        &bindings
    ));
}

#[test]
fn is_plain_text_input_regular_char() {
    assert!(is_plain_text_input(KeyCode::Char('a'), KeyModifiers::empty()));
}

#[test]
fn is_plain_text_input_ctrl_char_is_not_plain() {
    assert!(!is_plain_text_input(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
    ));
}

#[test]
fn is_plain_text_input_enter_is_not_plain() {
    assert!(!is_plain_text_input(KeyCode::Enter, KeyModifiers::empty()));
}

#[test]
fn key_to_pty_bytes_ctrl_c() {
    assert_eq!(
        key_to_pty_bytes(KeyCode::Char('c'), KeyModifiers::CONTROL),
        Some(vec![3])
    );
}

#[test]
fn key_to_pty_bytes_enter() {
    assert_eq!(
        key_to_pty_bytes(KeyCode::Enter, KeyModifiers::empty()),
        Some(vec![b'\r'])
    );
}

#[test]
fn key_to_pty_bytes_unknown_returns_none() {
    assert_eq!(
        key_to_pty_bytes(KeyCode::Null, KeyModifiers::empty()),
        None
    );
}

#[test]
fn parse_and_match_chord() {
    let binding = "ctrl+k ctrl+o";
    let k1 = KeyCombo {
        code: KeyCode::Char('k'),
        modifiers: KeyModifiers::CONTROL,
    };
    let k2 = KeyCombo {
        code: KeyCode::Char('o'),
        modifiers: KeyModifiers::CONTROL,
    };
    let k_other = KeyCombo {
        code: KeyCode::Char('c'),
        modifiers: KeyModifiers::CONTROL,
    };

    assert!(is_chord_prefix(&[], k1, binding));
    assert!(!is_chord_prefix(&[], k2, binding));
    assert!(matches_chord(&[k1], k2, binding));
    assert!(!matches_chord(&[k1], k_other, binding));
    assert!(!matches_chord(&[], k2, binding));
}

