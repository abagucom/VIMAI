impl ExtensionManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            extensions: HashMap::new(),
            rx,
            tx,
        }
    }

    pub fn inject_event(&self, name: &str, message: ExtensionEventMessage) {
        let _ = self.tx.send(ExtensionEvent {
            name: name.to_string(),
            message,
        });
    }

    pub fn start_extension(&mut self, name: &str, command_str: &str) -> anyhow::Result<()> {
        let parts: Vec<&str> = command_str.split_whitespace().collect();
        if parts.is_empty() {
            return Err(anyhow::anyhow!("Empty command string"));
        }

        let mut child = Command::new(parts[0])
            .args(&parts[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        if let Some(stdout) = child.stdout.take() {
            let tx = self.tx.clone();
            let name_clone = name.to_string();
            let log_name = name.to_string();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                let mut log_file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(std::path::Path::new("temp").join(format!("{}.log", log_name)))
                    .ok();
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(msg) = serde_json::from_str::<RpcMessage>(&line) {
                        let _ = tx.send(ExtensionEvent {
                            name: name_clone.clone(),
                            message: ExtensionEventMessage::Rpc(msg),
                        });
                    } else {
                        let _ = tx.send(ExtensionEvent {
                            name: name_clone.clone(),
                            message: ExtensionEventMessage::Stdout(line.clone()),
                        });
                    }
                    if let Some(file) = log_file.as_mut() {
                        let _ = writeln!(file, "{}", line);
                    }
                }
            });
        }

        if let Some(stderr) = child.stderr.take() {
            let tx = self.tx.clone();
            let name_clone = name.to_string();
            let log_name = name.to_string();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                let mut log_file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(std::path::Path::new("temp").join(format!("{}.log", log_name)))
                    .ok();
                for line in reader.lines().map_while(Result::ok) {
                    let _ = tx.send(ExtensionEvent {
                        name: name_clone.clone(),
                        message: ExtensionEventMessage::Stderr(line.clone()),
                    });
                    if let Some(file) = log_file.as_mut() {
                        let _ = writeln!(file, "[stderr] {}", line);
                    }
                }
            });
        }

        self.extensions
            .insert(name.to_string(), ExtensionProcess { child });

        Ok(())
    }

    pub fn broadcast_notification(&mut self, notification: &crate::rpc::RpcNotification) {
        if let Ok(json) = serde_json::to_string(notification) {
            let msg = format!("{}\n", json);
            for ext in self.extensions.values_mut() {
                if let Some(stdin) = ext.child.stdin.as_mut() {
                    let _ = stdin.write_all(msg.as_bytes());
                    let _ = stdin.flush();
                }
            }
        }
    }
}

