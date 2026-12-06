use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};

use super::{AiCoderPlugin, AiCoderSection};

impl AiCoderPlugin {
    pub(super) fn handle_plugin_click_at(
        &mut self,
        row: usize,
        _col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        let width = self
            .last_render_width
            .load(std::sync::atomic::Ordering::Relaxed)
            .max(20);
        let rendered = self.render_lines(width);

        let now = std::time::Instant::now();
        let is_double_click = matches!(
            (self.last_click_row, self.last_click_time),
            (Some(last_row), Some(last_time))
                if last_row == row && now.duration_since(last_time).as_millis() < 600
        );
        self.last_click_row = Some(row);
        self.last_click_time = Some(now);

        if let Some(line) = rendered.get(row) {
            if line.contains("[1] Flow") || line.contains("[1] Add Flow") {
                return self.execute_by_index(0, config);
            }

            let matched_flow = if self.has_add_flow_item() {
                self.custom_flow_workflow
                    .saved_flows
                    .iter()
                    .enumerate()
                    .find_map(|(f_idx, flow)| {
                        (line.contains(&flow.filename)
                            || (self.is_renaming_flow
                                && self.flow_rename_target.as_deref() == Some(&flow.filename)))
                        .then(|| (2 + f_idx, flow.filename.clone()))
                    })
            } else {
                None
            };

            if let Some((target_nav_idx, flow_filename)) = matched_flow {
                if is_double_click {
                    self.start_renaming_flow(&flow_filename);
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!(
                            "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                            flow_filename
                        )),
                    ];
                }
                return self.update_navigation_selection(target_nav_idx);
            }

            if let Some(ref cur_name) = self.custom_flow_workflow.current_flow_filename.clone() {
                if line.contains(cur_name) && is_double_click {
                    self.start_renaming_flow(cur_name);
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!(
                            "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                            cur_name
                        )),
                    ];
                }
            }

            if line.contains("[2] Summarize") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Summarize), config);
            } else if line.contains("[3] Explain") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Explain), config);
            } else if line.contains("[4] Add Missing Unit Tests") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::UnitTests), config);
            } else if line.contains("[5] Ask") {
                return self.execute_by_index(self.index_for_section(AiCoderSection::Ask), config);
            }

            if line.contains("[+ Flow]") || line.contains("[+ Add Flow]") || line.contains("[+ New Flow]") {
                let target_idx = if self.has_add_flow_item() { 1 } else { 0 };
                return self.execute_by_index(target_idx, config);
            } else if line.contains("[⟳ Switch Flow]") || line.contains("[Switch Flow]") {
                return if let Some(fname) = self.custom_flow_workflow.cycle_flow() {
                    vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Switched to flow [{}]", fname)),
                    ]
                } else {
                    vec![SidebarCommand::SetStatus(
                        "No other flows saved in flows/ directory".to_string(),
                    )]
                };
            }

            if self.active_section == AiCoderSection::Ask
                && (line.starts_with("> ") || line.contains("Ask a question..."))
            {
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Ask Copilot (Type question and press Enter)".to_string(),
                    ),
                ];
            }

            if self.active_section == AiCoderSection::AddFlow
                && (line.starts_with("> ")
                    || line.contains("Enter card")
                    || line.contains("Enter prompt for selected card..."))
            {
                self.is_editing_custom_flow = true;
                self.custom_flow_cursor = self.custom_flow_workflow.prompt_input.chars().count();
                self.scroll_to_bottom();
                return vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: Add Flow (Type card prompt and press Enter)".to_string(),
                    ),
                ];
            }

            if self.active_section == AiCoderSection::AddFlow {
                for flow in &self.custom_flow_workflow.saved_flows {
                    if line.contains(&flow.filename) {
                        let fname = flow.filename.clone();
                        self.custom_flow_workflow.switch_to_flow(&fname);
                        self.selected = 0;
                        return vec![
                            SidebarCommand::OpenCustomFlowCanvas,
                            SidebarCommand::SetStatus(format!("Loaded flow [{}]", fname)),
                        ];
                    }
                }
            }
        }

        if (3..=7).contains(&row) {
            return self.execute_by_index(row - 3, config);
        }

        let max_selectable = self.total_lines_count(0).saturating_sub(1).max(4);
        if row <= max_selectable {
            self.selected = row;
        }
        Vec::new()
    }
}
