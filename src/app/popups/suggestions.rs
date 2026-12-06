use std::path::PathBuf;

/// Filters path suggestions by case-insensitive substring query.
pub(crate) fn filter_path_suggestions(suggestions: &[PathBuf], input: &str) -> Vec<PathBuf> {
    let query = input.trim().to_lowercase();
    if query.is_empty() {
        suggestions.to_vec()
    } else {
        suggestions
            .iter()
            .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
            .cloned()
            .collect()
    }
}

/// Clamps `selected_index` to `[0, count.saturating_sub(1)]`.
pub(crate) fn clamp_selection_index(selected_index: &mut usize, count: usize) {
    if count == 0 {
        *selected_index = 0;
    } else if *selected_index >= count {
        *selected_index = count - 1;
    }
}
