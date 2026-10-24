use tempfile::tempdir;
use vimai::state::{load_state, save_state, state_file_path, PersistedState};

#[test]
fn state_file_path_is_inside_dir() {
    let dir = tempdir().unwrap();
    let path = state_file_path(dir.path());
    assert!(path.starts_with(dir.path()));
    assert!(path.to_string_lossy().contains("vimai-state"));
}

#[test]
fn save_and_load_state_round_trip() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let mut state = PersistedState::default();
    state.panes.insert(3, "vim".to_string());
    state.focused = Some(3);
    state.active_view = Some("explorer".to_string());

    save_state(path, &state).unwrap();
    let loaded = load_state(path).unwrap();

    assert_eq!(loaded.panes.get(&3).map(|s| s.as_str()), Some("vim"));
    assert_eq!(loaded.focused, Some(3));
    assert_eq!(loaded.active_view.as_deref(), Some("explorer"));
}

#[test]
fn load_state_missing_file_returns_default() {
    let dir = tempdir().unwrap();
    let result = load_state(dir.path()).unwrap();
    assert_eq!(result.focused, None);
    assert!(result.panes.is_empty());
}

#[test]
fn save_state_creates_file() {
    let dir = tempdir().unwrap();
    let state = PersistedState::default();
    save_state(dir.path(), &state).unwrap();
    let file_path = state_file_path(dir.path());
    assert!(file_path.exists());
}

#[test]
fn save_and_load_empty_state() {
    let dir = tempdir().unwrap();
    let state = PersistedState::default();
    save_state(dir.path(), &state).unwrap();
    let loaded = load_state(dir.path()).unwrap();
    assert!(loaded.panes.is_empty());
    assert_eq!(loaded.focused, None);
    assert_eq!(loaded.active_view, None);
}

