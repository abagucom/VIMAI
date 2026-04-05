fn self_heal_state_for_default_layout(state: &mut AppState, next_id: &mut PaneId) {
    state.focused = SIDEBAR_PANE_ID;
    state.next_pane_id = state.next_pane_id.max(6);
    *next_id = (*next_id).max(6);
}

fn default_layout_tree() -> LayoutNode {
    LayoutNode::Split {
        direction: SplitDirection::Vertical,
        ratio: DEFAULT_LEFT_SIDEBAR_RATIO,
        first: Box::new(LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: DEFAULT_NAV_WITHIN_LEFT_RATIO,
            first: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![NAV_PANE_ID],
            }),
            second: Box::new(LayoutNode::TabGroup {
                active: 0,
                panes: vec![SIDEBAR_PANE_ID],
            }),
        }),
        second: Box::new(LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 2.0 / 3.0,
            first: Box::new(LayoutNode::Split {
                direction: SplitDirection::Vertical,
                ratio: 2.0 / 3.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![FILE_OPEN_TARGET_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![4],
                }),
            }),
            second: Box::new(LayoutNode::Split {
                direction: SplitDirection::Vertical,
                ratio: 1.0 / 4.0,
                first: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![OUTPUT_PANE_ID],
                }),
                second: Box::new(LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![6],
                }),
            }),
        }),
    }
}

fn matches_legacy_default_layout(layout: &LayoutNode) -> bool {
    matches_legacy_four_pane_layout(layout) || matches_legacy_three_pane_layout(layout)
}

fn matches_legacy_four_pane_layout(layout: &LayoutNode) -> bool {
    match layout {
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio,
            first,
            second,
        } if (*ratio - DEFAULT_NAV_RATIO).abs() < LAYOUT_RATIO_TOLERANCE => {
            matches!(
                first.as_ref(),
                LayoutNode::TabGroup {
                    active: 0,
                    panes,
                } if panes == &vec![NAV_PANE_ID]
            ) && matches!(
                second.as_ref(),
                LayoutNode::Split {
                    direction: SplitDirection::Vertical,
                    ratio,
                    first,
                    second,
                } if (*ratio - LEGACY_SIDEBAR_RATIO).abs() < LAYOUT_RATIO_TOLERANCE
                    && matches!(
                        first.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![SIDEBAR_PANE_ID]
                    )
                    && matches!(
                        second.as_ref(),
                        LayoutNode::Split {
                            direction: SplitDirection::Horizontal,
                            first,
                            second,
                            ..
                        } if matches!(
                            first.as_ref(),
                            LayoutNode::TabGroup {
                                active: 0,
                                panes,
                            } if panes == &vec![FILE_OPEN_TARGET_PANE_ID]
                        ) && matches!(
                            second.as_ref(),
                            LayoutNode::TabGroup {
                                active: 0,
                                panes,
                            } if panes == &vec![4]
                        )
                    )
            )
        }
        _ => false,
    }
}

fn matches_legacy_three_pane_layout(layout: &LayoutNode) -> bool {
    match layout {
        LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio,
            first,
            second,
        } if (*ratio - DEFAULT_LEFT_SIDEBAR_RATIO).abs() < LAYOUT_RATIO_TOLERANCE => {
            matches!(
                first.as_ref(),
                LayoutNode::TabGroup {
                    active: 0,
                    panes,
                } if panes == &vec![NAV_PANE_ID]
            ) && matches!(
                second.as_ref(),
                LayoutNode::Split {
                    direction: SplitDirection::Horizontal,
                    ratio,
                    first,
                    second,
                } if (*ratio - (2.0 / 3.0)).abs() < LAYOUT_RATIO_TOLERANCE
                    && matches!(
                        first.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![SIDEBAR_PANE_ID]
                    )
                    && matches!(
                        second.as_ref(),
                        LayoutNode::TabGroup {
                            active: 0,
                            panes,
                        } if panes == &vec![FILE_OPEN_TARGET_PANE_ID]
                    )
            )
        }
        _ => false,
    }
}

fn default_command_for_pane(pane_id: PaneId, config: &crate::config::Config) -> String {
    match pane_id {
        NAV_PANE_ID => String::new(),
        SIDEBAR_PANE_ID => config.commands.pane1_left.clone(),
        FILE_OPEN_TARGET_PANE_ID => config.commands.pane2_right_top.clone(),
        4 => config.commands.pane3_right_bottom.clone(),
        OUTPUT_PANE_ID => "".to_string(),
        _ => "".to_string(),
    }
}

fn self_managed_pane(pane_id: PaneId) -> bool {
    pane_id == NAV_PANE_ID || pane_id == SIDEBAR_PANE_ID
}

fn contains_point(area: Rect, column: u16, row: u16) -> bool {
    ui::contains_point(area, column, row)
}

fn pane_id_at_position(layout: &LayoutNode, area: Rect, column: u16, row: u16) -> Option<PaneId> {
    let content = content_area(area);
    let mut rects = Vec::new();
    compute_layout_rects(layout, content, &mut rects);
    rects
        .into_iter()
        .find(|(_, rect)| contains_point(*rect, column, row))
        .map(|(pane_id, _)| pane_id)
}

fn content_area(area: Rect) -> Rect {
    let status_height = STATUS_HEIGHT.min(area.height.saturating_sub(1));
    Rect::new(
        area.x,
        area.y,
        area.width,
        area.height.saturating_sub(status_height),
    )
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    ui::centered_rect(width, height, area)
}

fn centered_rect_within(width: u16, height: u16, area: Rect) -> Rect {
    ui::centered_rect(width, height, area)
}

fn command_preview(command: &str) -> String {
    command_program_name(command)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "idle".to_string())
        .chars()
        .take(COMMAND_NAME_LEN)
        .collect::<String>()
}

#[cfg(test)]
pub fn parse_key_combo(combo: &str) -> (KeyCode, KeyModifiers) {
    input::parse_key_combo(combo)
}

fn parse_shortcut_sequence(binding: &str) -> Vec<&str> {
    binding
        .split_whitespace()
        .filter(|part| !part.is_empty())
        .collect()
}

pub fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, combo: &str) -> bool {
    input::matches_key_combo(code, modifiers, combo)
}

fn shortcut_sequence_matches_binding(sequence: &[KeyComboEvent], binding: &str) -> bool {
    let steps = parse_shortcut_sequence(binding);
    sequence.len() == steps.len()
        && sequence
            .iter()
            .zip(steps)
            .all(|(event, step)| matches_key_combo(event.code, event.modifiers, step))
}

fn shortcut_sequence_prefix_matches_binding(sequence: &[KeyComboEvent], binding: &str) -> bool {
    let steps = parse_shortcut_sequence(binding);
    sequence.len() < steps.len()
        && sequence
            .iter()
            .zip(steps)
            .all(|(event, step)| matches_key_combo(event.code, event.modifiers, step))
}

fn matches_shortcut_sequence(
    sequence: &[KeyComboEvent],
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| shortcut_sequence_matches_binding(sequence, binding))
}

fn shortcut_bindings_have_prefix(
    sequence: &[KeyComboEvent],
    bindings: &crate::config::ShortcutBindings,
) -> bool {
    bindings
        .iter()
        .any(|binding| shortcut_sequence_prefix_matches_binding(sequence, binding))
}

