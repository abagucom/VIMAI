include!("app_defs.rs");
include!("app_bootstrap_and_events.rs");
include!("app_input_dispatch.rs");
include!("app_layout_management.rs");
include!("app_sidebar_effects.rs");
include!("app_pane_runtime.rs");
include!("app_rendering.rs");
include!("app_shortcut_dispatch.rs");

impl App {
    app_bootstrap_and_events!();
    app_input_dispatch!();
    app_layout_management!();
    app_sidebar_effects!();
    app_pane_runtime!();
    app_rendering!();
    app_shortcut_dispatch!();
}

include!("app_layout_defaults_and_shortcuts.rs");
include!("app_pane_runtime_helpers.rs");

#[cfg(test)]
mod tests {
    include!("app_test_support.rs");
    include!("app_layout_and_shortcuts_tests.rs");
    include!("app_sidebar_workflow_tests.rs");
    include!("app_command_and_persistence_tests.rs");
}

include!("app_process_and_log_helpers.rs");
