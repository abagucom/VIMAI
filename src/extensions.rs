use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::rpc::RpcMessage;

#[path = "../extensions/search.rs"]
pub mod search;

pub struct ExtensionEvent {
    pub name: String,
    pub message: RpcMessage,
}

pub struct ExtensionManager {
    extensions: HashMap<String, ExtensionProcess>,
    pub rx: Receiver<ExtensionEvent>,
    tx: Sender<ExtensionEvent>,
}

struct ExtensionProcess {
    child: Child,
    stdin: std::process::ChildStdin,
}

impl ExtensionManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            extensions: HashMap::new(),
            rx,
            tx,
        }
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
            .spawn()?;

        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();

        let tx = self.tx.clone();
        let name_clone = name.to_string();

        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if let Ok(line_str) = line {
                    if let Ok(msg) = serde_json::from_str::<RpcMessage>(&line_str) {
                        let _ = tx.send(ExtensionEvent {
                            name: name_clone.clone(),
                            message: msg,
                        });
                    }
                }
            }
        });

        self.extensions
            .insert(name.to_string(), ExtensionProcess { child, stdin });

        Ok(())
    }

    pub fn broadcast_notification(&mut self, notification: &crate::rpc::RpcNotification) {
        if let Ok(json) = serde_json::to_string(notification) {
            let msg = format!("{}\n", json);
            for ext in self.extensions.values_mut() {
                let _ = ext.stdin.write_all(msg.as_bytes());
                let _ = ext.stdin.flush();
            }
        }
    }
}
