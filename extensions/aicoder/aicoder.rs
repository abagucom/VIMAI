include!("aicoder_defs.rs");
include!("aicoder_impl_1.rs");
include!("aicoder_impl_2.rs");
include!("aicoder_impl_3.rs");
include!("aicoder_impl_4.rs");
include!("aicoder_trait_1.rs");
include!("aicoder_trait_2.rs");
include!("aicoder_trait_3.rs");
include!("aicoder_trait_4.rs");

impl CoderSidebar {
    aicoder_impl_1!();
    aicoder_impl_2!();
    aicoder_impl_3!();
    aicoder_impl_4!();
}

impl SidebarExtension for CoderSidebar {
    aicoder_trait_1!();
    aicoder_trait_2!();
    aicoder_trait_3!();
    aicoder_trait_4!();
}

include!("aicoder_helpers_1.rs");
include!("aicoder_helpers_2.rs");

#[cfg(test)]
mod tests {
    include!("aicoder_tests_1.rs");
    include!("aicoder_tests_2.rs");
    include!("aicoder_tests_3.rs");
    include!("aicoder_tests_4.rs");
}

include!("aicoder_wrap_helpers.rs");
