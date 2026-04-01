macro_rules! app_layout_management {
    () => {
    fn focus_pane_at_position(&mut self, column: u16, row: u16) {
        if let Some(pane_id) = pane_id_at_position(&self.layout, self.last_area, column, row) {
            self.state.focused = pane_id;
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
        }
    }

    fn find_split_boundary_index(&self, column: u16, row: u16) -> Option<usize> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return None;
        }
        let mut boundaries = Vec::new();
        collect_split_boundaries(&self.layout, content_area(self.last_area), &mut boundaries);
        boundaries
            .into_iter()
            .find(|boundary| contains_point(boundary.area, column, row))
            .map(|boundary| boundary.index)
    }

    fn resize_split_at(&mut self, split_index: usize, column: u16, row: u16) {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return;
        }
        let mut boundaries = Vec::new();
        collect_split_boundaries(&self.layout, content_area(self.last_area), &mut boundaries);
        let Some(boundary) = boundaries
            .into_iter()
            .find(|value| value.index == split_index)
        else {
            return;
        };

        let ratio = match boundary.direction {
            SplitDirection::Vertical => {
                let width = boundary.container.width.max(1) as f32;
                (column.saturating_sub(boundary.container.x)) as f32 / width
            }
            SplitDirection::Horizontal => {
                let height = boundary.container.height.max(1) as f32;
                (row.saturating_sub(boundary.container.y)) as f32 / height
            }
        };

        if set_split_ratio_by_index(&mut self.layout, split_index, ratio) {
            self.status_message = String::new();
            let _ = self.resize_pty_sessions();
        }
    }

    fn is_nav_panel_mode(&self, pane_id: PaneId) -> bool {
        pane_id == NAV_PANE_ID
    }

    fn split_focused(&mut self, direction: SplitDirection) {
        let target = self.state.focused;
        if !self.panes.contains_key(&target) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }
        let new_pane_id = self.allocate_pane_id();
        if !split_leaf(&mut self.layout, target, new_pane_id, direction) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }
        match create_pane_session(
            new_pane_id,
            &self.shell,
            "",
            &self.cwd,
            self.output_tx.clone(),
        ) {
            Ok(session) => {
                self.panes.insert(new_pane_id, session);
                self.state.focused = new_pane_id;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                self.status_message = String::new();
                let _ = self.resize_pty_sessions();
            }
            Err(error) => {
                self.status_message = error.to_string();
            }
        }
    }

    fn add_tab_focused(&mut self) {
        let target = self.state.focused;
        if self.is_persistent_pane(target) {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }
        if !self.panes.contains_key(&target) {
            self.status_message = std::io::Error::from(std::io::ErrorKind::NotFound).to_string();
            return;
        }
        let new_pane_id = self.allocate_pane_id();
        if !crate::layout::add_tab(&mut self.layout, target, new_pane_id) {
            self.status_message = std::io::Error::from(std::io::ErrorKind::NotFound).to_string();
            return;
        }
        match create_pane_session(
            new_pane_id,
            &self.shell,
            "",
            &self.cwd,
            self.output_tx.clone(),
        ) {
            Ok(session) => {
                self.panes.insert(new_pane_id, session);
                self.state.focused = new_pane_id;
                crate::layout::activate_tab(&mut self.layout, self.state.focused);
                let _ = self.resize_pty_sessions();
            }
            Err(e) => {
                self.set_pane_error(new_pane_id, e.to_string());
            }
        }
    }

    fn close_focused_pane(&mut self) {
        self.close_pane_by_id(self.state.focused);
    }

    fn close_pane_by_id(&mut self, target: PaneId) {
        if self.is_persistent_pane(target) {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }
        let mut ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut ids);
        if ids.len() <= 1 {
            self.status_message = io::Error::from(io::ErrorKind::Unsupported).to_string();
            return;
        }

        let mut next_focus = None;
        if self.state.focused == target {
            if let Some(panes) = crate::layout::get_tab_group(&self.layout, target) {
                if let Some(pos) = panes.iter().position(|&p| p == target) {
                    if panes.len() > 1 {
                        if pos > 0 {
                            next_focus = Some(panes[pos - 1]);
                        } else {
                            next_focus = Some(panes[pos + 1]);
                        }
                    }
                }
            }
        }

        if !crate::layout::remove_leaf(&mut self.layout, target) {
            self.status_message = io::Error::from(io::ErrorKind::NotFound).to_string();
            return;
        }

        if let Some(mut session) = self.panes.remove(&target) {
            let _ = session.writer.flush();
            let _ = session.child.kill();
            let _ = session.child.wait();
        }

        if self.state.focused == target {
            if let Some(next) = next_focus {
                self.state.focused = next;
            } else {
                let mut remaining = Vec::new();
                crate::layout::collect_leaf_ids(&self.layout, &mut remaining);
                if let Some(next) = remaining.first().copied() {
                    self.state.focused = next;
                }
            }
            crate::layout::activate_tab(&mut self.layout, self.state.focused);
        }
        self.status_message = String::new();
        let _ = self.resize_pty_sessions();
    }

    fn allocate_pane_id(&mut self) -> PaneId {
        let pane_id = self.state.next_pane_id.max(1);
        self.state.next_pane_id = pane_id.saturating_add(1);
        pane_id
    }

    fn is_persistent_pane(&self, pane_id: PaneId) -> bool {
        self_managed_pane(pane_id)
    }

    fn ensure_pane(&mut self, pane_id: PaneId) {
        let mut ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut ids);
        if !ids.contains(&pane_id) {
            let split_source = if ids.contains(&SIDEBAR_PANE_ID) {
                SIDEBAR_PANE_ID
            } else if ids.contains(&NAV_PANE_ID) {
                NAV_PANE_ID
            } else {
                ids[0]
            };
            crate::layout::split_leaf(
                &mut self.layout,
                split_source,
                pane_id,
                crate::layout::SplitDirection::Vertical,
            );
        }
        crate::layout::activate_tab(&mut self.layout, pane_id);
    }

    };
}
