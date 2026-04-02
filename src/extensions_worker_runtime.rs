#[derive(Clone, Debug, Default)]
pub(crate) struct SidebarWorkerStatsSnapshot {
    pub label: String,
    pub thread_name: String,
    pub busy: bool,
    pub queue_depth: usize,
    pub peak_queue_depth: usize,
    pub requests_handled: u64,
    pub total_busy_time_ms: u128,
    pub max_request_time_ms: u128,
    pub last_request: String,
    pub last_request_time_ms: u128,
}

fn sidebar_worker_registry(
) -> &'static std::sync::Mutex<
    std::collections::HashMap<
        String,
        std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
    >,
> {
    static REGISTRY: std::sync::OnceLock<
        std::sync::Mutex<
            std::collections::HashMap<
                String,
                std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
            >,
        >,
    > = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

pub(crate) fn sidebar_worker_stats(id: &str) -> Option<SidebarWorkerStatsSnapshot> {
    let stats = {
        let registry = sidebar_worker_registry().lock().ok()?;
        registry.get(id).cloned()
    }?;
    stats.read().ok().map(|snapshot| snapshot.clone())
}

pub(crate) fn extension_jobs_run_inline() -> bool {
    cfg!(test) || std::env::var("VIMAI_INLINE_EXTENSION_JOBS").is_ok()
}

enum SidebarWorkerMessage {
    CommandLabel {
        reply: Sender<String>,
    },
    RenderLines {
        inner_width: u16,
        reply: Sender<Vec<Line<'static>>>,
    },
    Scroll {
        reply: Sender<usize>,
    },
    UpdateViewport {
        inner: Rect,
        reply: Sender<()>,
    },
    CursorPosition {
        inner: Rect,
        reply: Sender<Option<Position>>,
    },
    HelpLines {
        config: crate::config::Config,
        reply: Sender<Vec<String>>,
    },
    HandleKey {
        code: KeyCode,
        modifiers: KeyModifiers,
        config: crate::config::Config,
        reply: Sender<Vec<SidebarCommand>>,
    },
    HandleClick {
        inner: Rect,
        column: u16,
        row: u16,
        reply: Sender<Vec<SidebarCommand>>,
    },
    OnActivated {
        reply: Sender<Vec<SidebarCommand>>,
    },
    PersistState {
        reply: Sender<Option<Value>>,
    },
    RestoreState {
        cwd: PathBuf,
        state: Option<Value>,
        reply: Sender<()>,
    },
    OnRootsChanged {
        roots: Vec<PathBuf>,
        reply: Sender<()>,
    },
    OnOpenFilesChanged {
        files: Vec<PathBuf>,
        reply: Sender<()>,
    },
    PollBackgroundCommands {
        reply: Sender<Vec<SidebarCommand>>,
    },
    Shutdown,
}

impl SidebarWorkerMessage {
    fn label(&self) -> &'static str {
        match self {
            Self::CommandLabel { .. } => "command_label",
            Self::RenderLines { .. } => "render_lines",
            Self::Scroll { .. } => "scroll",
            Self::UpdateViewport { .. } => "update_viewport",
            Self::CursorPosition { .. } => "cursor_position",
            Self::HelpLines { .. } => "help_lines",
            Self::HandleKey { .. } => "handle_key",
            Self::HandleClick { .. } => "handle_click",
            Self::OnActivated { .. } => "on_activated",
            Self::PersistState { .. } => "persist_state",
            Self::RestoreState { .. } => "restore_state",
            Self::OnRootsChanged { .. } => "on_roots_changed",
            Self::OnOpenFilesChanged { .. } => "on_open_files_changed",
            Self::PollBackgroundCommands { .. } => "poll_background_commands",
            Self::Shutdown => "shutdown",
        }
    }
}

struct SidebarViewHandle {
    id: String,
    label: String,
    tx: Sender<SidebarWorkerMessage>,
    stats: std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl SidebarViewHandle {
    fn new(extension: Box<dyn SidebarExtension>) -> Self {
        let id = extension.id().to_string();
        let label = extension.label().to_string();
        let thread_name = format!("sidebar-{id}");
        let stats = std::sync::Arc::new(std::sync::RwLock::new(SidebarWorkerStatsSnapshot {
            label: label.clone(),
            thread_name: thread_name.clone(),
            last_request: "idle".to_string(),
            ..SidebarWorkerStatsSnapshot::default()
        }));
        if let Ok(mut registry) = sidebar_worker_registry().lock() {
            registry.insert(id.clone(), stats.clone());
        }

        let (tx, rx) = mpsc::channel();
        let worker_id = id.clone();
        let worker_stats = stats.clone();
        let worker = thread::Builder::new()
            .name(thread_name)
            .spawn(move || run_sidebar_worker(worker_id, extension, rx, worker_stats))
            .expect("sidebar worker thread should start");
        Self {
            id,
            label,
            tx,
            stats,
            worker: Some(worker),
        }
    }

    fn request<T: Send + 'static>(
        &self,
        build_message: impl FnOnce(Sender<T>) -> SidebarWorkerMessage,
    ) -> Option<T> {
        let (reply_tx, reply_rx) = mpsc::channel();
        increment_worker_queue_depth(&self.stats);
        if self.tx.send(build_message(reply_tx)).is_err() {
            decrement_worker_queue_depth(&self.stats);
            return None;
        }
        reply_rx.recv().ok()
    }

    fn command_label(&self) -> String {
        self.request(|reply| SidebarWorkerMessage::CommandLabel { reply })
            .unwrap_or_default()
    }

    fn render_lines(&self, inner_width: u16) -> Vec<Line<'static>> {
        self.request(|reply| SidebarWorkerMessage::RenderLines { inner_width, reply })
            .unwrap_or_default()
    }

    fn scroll(&self) -> usize {
        self.request(|reply| SidebarWorkerMessage::Scroll { reply })
            .unwrap_or(0)
    }

    fn update_viewport(&self, inner: Rect) {
        let _ = self.request(|reply| SidebarWorkerMessage::UpdateViewport { inner, reply });
    }

    fn cursor_position(&self, inner: Rect) -> Option<Position> {
        self.request(|reply| SidebarWorkerMessage::CursorPosition { inner, reply })
            .flatten()
    }

    fn help_lines(&self, config: &crate::config::Config) -> Vec<String> {
        self.request(|reply| SidebarWorkerMessage::HelpLines {
            config: config.clone(),
            reply,
        })
        .unwrap_or_default()
    }

    fn handle_key(
        &self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &crate::config::Config,
    ) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::HandleKey {
            code,
            modifiers,
            config: config.clone(),
            reply,
        })
        .unwrap_or_default()
    }

    fn handle_click(&self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::HandleClick {
            inner,
            column,
            row,
            reply,
        })
        .unwrap_or_default()
    }

    fn on_activated(&self) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::OnActivated { reply })
            .unwrap_or_default()
    }

    fn persist_state(&self) -> Option<Value> {
        self.request(|reply| SidebarWorkerMessage::PersistState { reply })
            .flatten()
    }

    fn restore_state(&self, cwd: &Path, state: Option<&Value>) {
        let _ = self.request(|reply| SidebarWorkerMessage::RestoreState {
            cwd: cwd.to_path_buf(),
            state: state.cloned(),
            reply,
        });
    }

    fn on_roots_changed(&self, roots: Vec<PathBuf>) {
        let _ = self.request(|reply| SidebarWorkerMessage::OnRootsChanged { roots, reply });
    }

    fn on_open_files_changed(&self, files: Vec<PathBuf>) {
        let _ = self.request(|reply| SidebarWorkerMessage::OnOpenFilesChanged { files, reply });
    }

    fn poll_background_commands(&self) -> Vec<SidebarCommand> {
        self.request(|reply| SidebarWorkerMessage::PollBackgroundCommands { reply })
            .unwrap_or_default()
    }
}

impl Drop for SidebarViewHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(SidebarWorkerMessage::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Ok(mut registry) = sidebar_worker_registry().lock() {
            registry.remove(&self.id);
        }
    }
}

fn set_worker_busy(
    stats: &std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
    request: &str,
    busy: bool,
    elapsed_ms: Option<u128>,
) {
    if let Ok(mut snapshot) = stats.write() {
        snapshot.busy = busy;
        snapshot.last_request = request.to_string();
        if let Some(elapsed_ms) = elapsed_ms {
            snapshot.requests_handled = snapshot.requests_handled.saturating_add(1);
            snapshot.total_busy_time_ms = snapshot.total_busy_time_ms.saturating_add(elapsed_ms);
            snapshot.last_request_time_ms = elapsed_ms;
            snapshot.max_request_time_ms = snapshot.max_request_time_ms.max(elapsed_ms);
        }
    }
}

fn increment_worker_queue_depth(
    stats: &std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
) {
    if let Ok(mut snapshot) = stats.write() {
        snapshot.queue_depth = snapshot.queue_depth.saturating_add(1);
        snapshot.peak_queue_depth = snapshot.peak_queue_depth.max(snapshot.queue_depth);
    }
}

fn decrement_worker_queue_depth(
    stats: &std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
) {
    if let Ok(mut snapshot) = stats.write() {
        snapshot.queue_depth = snapshot.queue_depth.saturating_sub(1);
    }
}

fn run_sidebar_worker(
    id: String,
    mut extension: Box<dyn SidebarExtension>,
    rx: Receiver<SidebarWorkerMessage>,
    stats: std::sync::Arc<std::sync::RwLock<SidebarWorkerStatsSnapshot>>,
) {
    extension_log(&id, "worker thread started");
    while let Ok(message) = rx.recv() {
        let request = message.label().to_string();
        if matches!(message, SidebarWorkerMessage::Shutdown) {
            break;
        }

        set_worker_busy(&stats, &request, true, None);
        let started_at = std::time::Instant::now();

        match message {
            SidebarWorkerMessage::CommandLabel { reply } => {
                let _ = reply.send(extension.command_label());
            }
            SidebarWorkerMessage::RenderLines { inner_width, reply } => {
                let _ = reply.send(extension.render_lines(inner_width));
            }
            SidebarWorkerMessage::Scroll { reply } => {
                let _ = reply.send(extension.scroll());
            }
            SidebarWorkerMessage::UpdateViewport { inner, reply } => {
                extension.update_viewport(inner);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::CursorPosition { inner, reply } => {
                let _ = reply.send(extension.cursor_position(inner));
            }
            SidebarWorkerMessage::HelpLines { config, reply } => {
                let _ = reply.send(extension.help_lines(&config));
            }
            SidebarWorkerMessage::HandleKey {
                code,
                modifiers,
                config,
                reply,
            } => {
                let _ = reply.send(extension.handle_key(code, modifiers, &config));
            }
            SidebarWorkerMessage::HandleClick {
                inner,
                column,
                row,
                reply,
            } => {
                let _ = reply.send(extension.handle_click(inner, column, row));
            }
            SidebarWorkerMessage::OnActivated { reply } => {
                let _ = reply.send(extension.on_activated());
            }
            SidebarWorkerMessage::PersistState { reply } => {
                let _ = reply.send(extension.persist_state());
            }
            SidebarWorkerMessage::RestoreState { cwd, state, reply } => {
                extension.restore_state(&cwd, state.as_ref());
                let _ = reply.send(());
            }
            SidebarWorkerMessage::OnRootsChanged { roots, reply } => {
                extension.on_roots_changed(roots);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::OnOpenFilesChanged { files, reply } => {
                extension.on_open_files_changed(files);
                let _ = reply.send(());
            }
            SidebarWorkerMessage::PollBackgroundCommands { reply } => {
                let _ = reply.send(extension.poll_background_commands());
            }
            SidebarWorkerMessage::Shutdown => {}
        }

        set_worker_busy(
            &stats,
            &request,
            false,
            Some(started_at.elapsed().as_millis()),
        );
        decrement_worker_queue_depth(&stats);
    }
    extension_log(&id, "worker thread stopped");
}