pub struct OutputSidebar {
    view_ids: Vec<String>,
    selected: usize,
    scroll: usize,
}

impl OutputSidebar {
    pub fn new_with_view_order(view_order: &[String], default_id: Option<&str>) -> Self {
        let mut selected = 0;
        if let Some(id) = default_id {
            if let Some(pos) = view_order.iter().position(|v| v == id) {
                selected = pos;
            }
        }
        Self {
            view_ids: view_order.to_vec(),
            selected,
            scroll: 0,
        }
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn set_scroll(&mut self, v: usize) {
        self.scroll = v;
    }

    pub fn view_count(&self) -> usize {
        self.view_ids.len()
    }

    fn selected_id(&self) -> Option<&str> {
        self.view_ids.get(self.selected).map(|s| s.as_str())
    }

    pub fn get_selected_id(&self) -> Option<String> {
        self.view_ids.get(self.selected).cloned()
    }

    pub fn set_view_order(&mut self, view_order: &[String]) {
        self.view_ids = view_order.to_vec();
        if self.selected >= self.view_ids.len() {
            self.selected = 0;
        }
    }

    pub fn list_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push("Output".to_string());
        lines.push("Select extension:".to_string());
        for (i, id) in self.view_ids.iter().enumerate() {
            let marker = if i == self.selected { ">" } else { " " };
            lines.push(format!("{} {}", marker, id));
        }
        lines
    }

    pub fn set_selected_by_id(&mut self, id: &str) {
        if let Some(pos) = self.view_ids.iter().position(|v| v == id) {
            self.selected = pos;
        }
    }

    fn read_logs_for(&self, id: &str) -> Vec<String> {
        let path = std::path::Path::new("temp").join(format!("{}.log", id));
        if let Ok(content) = std::fs::read_to_string(&path) {
            return content.lines().map(|l| l.to_string()).collect();
        }
        Vec::new()
    }

    fn probe_process_stats_for(&self, id: &str) -> Option<(String, String)> {
        if let Ok(psout) = std::process::Command::new("ps")
            .args(["-eo", "pid,cmd"])
            .output()
        {
            if let Ok(txt) = String::from_utf8(psout.stdout) {
                for line in txt.lines() {
                    if line.contains(&format!("--extension-worker {}", id)) {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if let Ok(pid) = parts[0].parse::<u32>() {
                            if let Ok(info) = std::process::Command::new("ps")
                                .args(["-p", &pid.to_string(), "-o", "%cpu,%mem", "--no-headers"])
                                .output()
                            {
                                if let Ok(pss) = String::from_utf8(info.stdout) {
                                    let parts: Vec<&str> = pss.split_whitespace().collect();
                                    if parts.len() >= 2 {
                                        return Some((parts[0].to_string(), parts[1].to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn runtime_lines_for(&self, id: &str) -> Vec<String> {
        if let Some(stats) = crate::extensions::sidebar_worker_stats(id) {
            let average_request_time_ms = if stats.requests_handled == 0 {
                0
            } else {
                stats.total_busy_time_ms / u128::from(stats.requests_handled)
            };
            return vec![
                format!("Runtime: built-in thread ({})", stats.thread_name),
                format!("Worker: {}", stats.label),
                format!("State: {}", if stats.busy { "busy" } else { "idle" }),
                format!("Queue depth: {} (peak {})", stats.queue_depth, stats.peak_queue_depth),
                format!("Requests handled: {}", stats.requests_handled),
                format!("Last op: {} ({} ms)", stats.last_request, stats.last_request_time_ms),
                format!("Avg op: {} ms", average_request_time_ms),
                format!("Max op: {} ms", stats.max_request_time_ms),
                format!("Busy total: {} ms", stats.total_busy_time_ms),
            ];
        }

        if let Some((cpu, mem)) = self.probe_process_stats_for(id) {
            return vec![
                "Runtime: external process".to_string(),
                format!("CPU: {}%", cpu),
                format!("RAM: {}%", mem),
            ];
        }

        vec!["Runtime: unavailable".to_string()]
    }
}

impl SidebarExtension for OutputSidebar {
    fn id(&self) -> &'static str {
        "output"
    }
    fn label(&self) -> &'static str {
        "Output"
    }
    fn command_label(&self) -> String {
        "output logs".to_string()
    }

    fn render_lines(&self, _inner_width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        lines.push(Line::from("Output"));
        lines.push(Line::from("Select extension:"));
        for (i, id) in self.view_ids.iter().enumerate() {
            let marker = if i == self.selected { ">" } else { " " };
            lines.push(Line::from(format!("{} {}", marker, id)));
        }
        lines.push(Line::from(""));
        if let Some(sel) = self.selected_id() {
            lines.push(Line::from(format!("Logs for: {}", sel)));
            let logs = self.read_logs_for(sel);
            let start = logs.len().saturating_sub(20);
            for line in logs.into_iter().skip(start) {
                lines.push(Line::from(line));
            }
            for line in self.runtime_lines_for(sel) {
                lines.push(Line::from(line));
            }
        }
        lines
    }

    fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        let shortcuts = &config.shortcuts;
        vec![
            format!("{} up | {} down", &shortcuts.nav_up, &shortcuts.nav_down),
            format!("{} opens selected view", &shortcuts.output_open),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        let shortcuts = &config.shortcuts;
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_up) {
            if self.selected > 0 {
                self.selected -= 1;
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.nav_down) {
            if self.selected + 1 < self.view_ids.len() {
                self.selected += 1;
            }
            return Vec::new();
        }
        if matches_shortcut_bindings(code, modifiers, &shortcuts.output_open) {
            if let Some(id) = self.selected_id() {
                return vec![SidebarCommand::ActivateView(id.to_string())];
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        if !contains_point(inner, column, row) {
            return Vec::new();
        }
        let rel_row = row.saturating_sub(inner.y) as usize;
        if rel_row >= 2 {
            let idx = rel_row - 2;
            if idx < self.view_ids.len() {
                self.selected = idx;
                if let Some(id) = self.selected_id() {
                    return vec![
                        SidebarCommand::ClearError,
                        SidebarCommand::SetStatus(format!("selected: {}", id)),
                        SidebarCommand::ActivateView(id.to_string()),
                    ];
                }
            }
        }
        Vec::new()
    }

    fn restore_state(&mut self, _cwd: &Path, state: Option<&Value>) {
        if let Some(Value::Array(arr)) = state {
            self.view_ids = arr
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            self.selected = 0;
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
