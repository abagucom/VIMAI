include!("git_defs.rs");
include!("git_sidebar_impl_1.rs");
include!("git_sidebar_impl_2.rs");
include!("git_sidebar_impl_3.rs");

impl GitSidebar {
    git_sidebar_impl_1!();
    git_sidebar_impl_2!();
    git_sidebar_impl_3!();
}

include!("git_trait_and_helpers.rs");

#[cfg(test)]
mod tests {
    include!("git_tests_1.rs");
    include!("git_tests_2.rs");
    include!("git_tests_3.rs");
}

include!("git_run_capture.rs");
