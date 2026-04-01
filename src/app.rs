include!("app_defs.rs");
include!("app_impl_lifecycle.rs");
include!("app_impl_input.rs");
include!("app_impl_layout.rs");
include!("app_impl_sidebar.rs");
include!("app_impl_state.rs");
include!("app_impl_render.rs");
include!("app_impl_shortcuts.rs");

impl App {
    app_impl_lifecycle!();
    app_impl_input!();
    app_impl_layout!();
    app_impl_sidebar!();
    app_impl_state!();
    app_impl_render!();
    app_impl_shortcuts!();
}

include!("app_helpers_1.rs");
include!("app_helpers_2.rs");

#[cfg(test)]
mod tests {
    include!("app_tests_1.rs");
    include!("app_tests_2.rs");
    include!("app_tests_3.rs");
    include!("app_tests_4.rs");
}

include!("app_helpers_3.rs");
