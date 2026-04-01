include!("aicoder_core.rs");
include!("aicoder_sidebar_actions.rs");
include!("aicoder_instruction_context.rs");
include!("aicoder_transport_and_navigation.rs");
include!("aicoder_attachment_picker_and_rendering.rs");
include!("aicoder_sidebar_rendering.rs");
include!("aicoder_keyboard_controls.rs");
include!("aicoder_mouse_controls.rs");
include!("aicoder_sidebar_state.rs");

impl CoderSidebar {
    aicoder_sidebar_actions!();
    aicoder_instruction_context!();
    aicoder_transport_and_navigation!();
    aicoder_attachment_picker_and_rendering!();
}

impl SidebarExtension for CoderSidebar {
    aicoder_sidebar_rendering!();
    aicoder_keyboard_controls!();
    aicoder_mouse_controls!();
    aicoder_sidebar_state!();
}

include!("aicoder_prompt_and_tools.rs");
include!("aicoder_network_client.rs");

#[cfg(test)]
mod tests {
    include!("aicoder_attachment_tests.rs");
    include!("aicoder_request_flow_tests.rs");
    include!("aicoder_sidebar_behavior_tests.rs");
    include!("aicoder_workspace_path_tests.rs");
}

include!("aicoder_text_wrapping.rs");
