include!("git_sidebar_core.rs");
include!("git_actions_and_prompts.rs");
include!("git_repository_operations.rs");
include!("git_view_builder.rs");

impl GitSidebar {
    git_actions_and_prompts!();
    git_repository_operations!();
    git_view_builder!();
}

include!("git_sidebar_extension.rs");

#[cfg(test)]
mod tests {
    include!("git_parsing_and_helpers_tests.rs");
    include!("git_sidebar_integration_tests.rs");
    include!("git_sidebar_behavior_tests.rs");
}

include!("git_run_capture.rs");
