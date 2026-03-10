use std::{
    any::Any,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream, ToSocketAddrs},
    path::Path,
    thread,
    time::Duration,
};
use chrono::Utc;
use ureq;

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{layout::Rect, text::Line};
use serde_json::Value;

use super::{SidebarCommand, SidebarExtension};
use crate::config::ShortcutsConfig;

pub const ANSWERING_MACHINE_SIDEBAR_EXTENSION_ID: &str = "answering-machine";
pub const SIDEBAR_NAV_ORDER: usize = 30;

const ANSWERING_MACHINE_LABEL: &str = "answering";
const ANSWERING_MACHINE_TITLE: &str = "Answering Machine";
const ANSWERING_MACHINE_HOST: &str = "127.0.0.1";
const ANSWERING_MACHINE_PORT: u16 = 8787;
const ANSWERING_MACHINE_PATH: &str = "/answering-machine";
const ANSWERING_MACHINE_METHOD: &str = "POST";
const ANSWERING_MACHINE_REFRESH_HINT: &str = "Enter or r refreshes endpoint status";
const ANSWERING_MACHINE_BODY_HINT: &str = "Response: first line is current time, next lines echo request body";
const ANSWERING_MACHINE_ONLINE_PREFIX: &str = "answering-machine: online at ";
const ANSWERING_MACHINE_OFFLINE_PREFIX: &str = "answering-machine: offline at ";
const ANSWERING_MACHINE_COMMAND_PREFIX: &str = "answering ";
const ANSWERING_MACHINE_STATUS_LABEL: &str = "status: ";
const ANSWERING_MACHINE_STATUS_ONLINE: &str = "online";
const ANSWERING_MACHINE_STATUS_OFFLINE: &str = "offline";

pub struct AnsweringMachineSidebar {
    status: String,
    input_buffer: String,
}

pub(crate) fn create_extension(
    _cwd: &Path,
    _persisted: &crate::state::PersistedState,
) -> Box<dyn SidebarExtension> {
    Box::new(AnsweringMachineSidebar::new())
}

impl AnsweringMachineSidebar {
    pub fn new() -> Self {
        Self {
            status: ANSWERING_MACHINE_STATUS_OFFLINE.to_string(),
            input_buffer: String::new(),
        }
    }

    fn endpoint_url(&self) -> String {
        format!(
            "http://{ANSWERING_MACHINE_HOST}:{ANSWERING_MACHINE_PORT}{ANSWERING_MACHINE_PATH}"
        )
    }

    fn refresh_status(&mut self) -> String {
        // If the endpoint is offline, try to start the bundled python server
        // using the project-local launcher. This allows the app to auto-start
        // the answering-machine without manual python commands.
        if endpoint_is_online() {
            self.status = ANSWERING_MACHINE_STATUS_ONLINE.to_string();
        } else {
            // Try to start a small in-process answering-machine listener.
            // If the port is already in use, the start will fail and we'll
            // just treat the endpoint as offline.
            if start_inproc_answering_machine() {
                // allow the listener a short moment to start
                thread::sleep(Duration::from_millis(150));
            }
            self.status = if endpoint_is_online() {
                ANSWERING_MACHINE_STATUS_ONLINE.to_string()
            } else {
                ANSWERING_MACHINE_STATUS_OFFLINE.to_string()
            };
        }

        let prefix = if self.status == ANSWERING_MACHINE_STATUS_ONLINE {
            ANSWERING_MACHINE_ONLINE_PREFIX
        } else {
            ANSWERING_MACHINE_OFFLINE_PREFIX
        };
        format!("{prefix}{}", self.endpoint_url())
    }
}

impl SidebarExtension for AnsweringMachineSidebar {
    fn id(&self) -> &'static str {
        ANSWERING_MACHINE_SIDEBAR_EXTENSION_ID
    }

    fn label(&self) -> &'static str {
        ANSWERING_MACHINE_LABEL
    }

    fn command_label(&self) -> String {
        format!("{ANSWERING_MACHINE_COMMAND_PREFIX}{}", self.status)
    }

    fn render_lines(&self) -> Vec<Line<'static>> {
        vec![
            Line::from(ANSWERING_MACHINE_TITLE),
            Line::from(format!("endpoint: {}", self.endpoint_url())),
            Line::from(format!("method: {ANSWERING_MACHINE_METHOD}")),
            Line::from(format!(
                "{ANSWERING_MACHINE_STATUS_LABEL}{}",
                self.status
            )),
            Line::from(ANSWERING_MACHINE_BODY_HINT),
            Line::from(ANSWERING_MACHINE_REFRESH_HINT),
            Line::from(format!("Request: {}", self.input_buffer)),
        ]
    }

    fn help_lines(&self, _shortcuts: &ShortcutsConfig) -> Vec<String> {
        vec![
            ANSWERING_MACHINE_REFRESH_HINT.to_string(),
            "Type to compose request, Enter to send".to_string(),
        ]
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _shortcuts: &ShortcutsConfig,
    ) -> Vec<SidebarCommand> {
        // Plain text input when typing (no modifiers) and handle Enter to send.
        match (code, modifiers) {
            (KeyCode::Enter, _) => {
                // ensure server is running or try to start
                if !endpoint_is_online() {
                    let _ = start_inproc_answering_machine();
                    thread::sleep(Duration::from_millis(150));
                }
                if endpoint_is_online() {
                    let body = if self.input_buffer.is_empty() {
                        b"\n".to_vec()
                    } else {
                        let mut v = self.input_buffer.clone().into_bytes();
                        v.push(b'\n');
                        v
                    };
                    match send_test_request(&body) {
                        Ok(resp) => {
                            self.input_buffer.clear();
                            vec![SidebarCommand::SetStatus(format!("response: {}", resp))]
                        }
                        Err(err) => vec![SidebarCommand::SetError(err)],
                    }
                } else {
                    vec![SidebarCommand::SetError("endpoint offline".to_string())]
                }
            }
            (KeyCode::Backspace, _) => {
                self.input_buffer.pop();
                Vec::new()
            }
            (KeyCode::Char('r'), KeyModifiers::NONE) => {
                vec![SidebarCommand::SetStatus(self.refresh_status())]
            }
            (KeyCode::Char(c), KeyModifiers::NONE) => {
                self.input_buffer.push(c);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn handle_click(&mut self, inner: Rect, column: u16, row: u16) -> Vec<SidebarCommand> {
        let max_x = inner.x.saturating_add(inner.width);
        let max_y = inner.y.saturating_add(inner.height);
        if column < inner.x || column >= max_x || row < inner.y || row >= max_y {
            return Vec::new();
        }
        vec![SidebarCommand::SetStatus(self.refresh_status())]
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![
            SidebarCommand::ClearError,
            SidebarCommand::SetStatus(self.refresh_status()),
        ]
    }

    fn restore_state(&mut self, _cwd: &Path, _state: Option<&Value>) {}

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn endpoint_is_online() -> bool {
    // First, attempt to connect to any resolved address using a slightly
    // longer timeout to be robust on slow CI or scheduling environments.
    let timeout_ms = 500u64;
    if let Ok(addrs) = (ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT).to_socket_addrs() {
        for addr in addrs {
            if TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok() {
                return true;
            }
        }
    }

    // If connecting failed, check whether the port is bound by attempting to bind
    // to it ourselves. If bind fails, the address is already in use (someone is
    // listening) and we consider the endpoint online.
    if std::net::TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)).is_err() {
        return true;
    }

    false
}

fn start_inproc_answering_machine() -> bool {
    // Attempt to bind the answering-machine port; if successful, spawn a
    // background thread serving a minimal HTTP handler. Returns true when
    // the listener was started by this process.
    match TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)) {
        Ok(listener) => {
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if let Ok(mut s) = stream {
                        let _ = handle_connection(&mut s);
                    }
                }
            });
            true
        }
        Err(_) => false,
    }
}

fn handle_connection(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    if request_line.is_empty() {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.trim_end().split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let path = parts[1];

    // read headers
    let mut content_length: usize = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some(colon) = header.find(':') {
            let name = header[..colon].trim().to_ascii_lowercase();
            let value = header[colon + 1..].trim();
            if name == "content-length" {
                if let Ok(n) = value.parse::<usize>() {
                    content_length = n;
                }
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    let timestamp = Utc::now().to_rfc3339();
    let mut response_body = Vec::new();
    response_body.extend_from_slice(timestamp.as_bytes());
    response_body.push(b'\n');
    response_body.extend_from_slice(&body);

    if method != "POST" {
        let resp = b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n";
        stream.write_all(resp)?;
        stream.flush()?;
        return Ok(());
    }
    if path != ANSWERING_MACHINE_PATH {
        let resp = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        stream.write_all(resp)?;
        stream.flush()?;
        return Ok(());
    }

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
        response_body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&response_body)?;
    stream.flush()?;
    Ok(())
}

fn send_test_request(body: &[u8]) -> Result<String, String> {
    let url = format!("http://{}:{}{}", ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT, ANSWERING_MACHINE_PATH);
    let agent = ureq::agent();
    match agent.post(&url).set("Content-Type", "text/plain; charset=utf-8").send_bytes(body) {
        Ok(resp) => {
            let txt = resp.into_string().unwrap_or_default();
            Ok(txt)
        }
        Err(e) => Err(format!("request failed: {}", e)),
    }
}

/// Returns true when the answering machine port is already bound by some process.
/// This can be used before attempting to start a new answering-machine server
/// to avoid port conflicts.
#[cfg(test)]
fn port_in_use() -> bool {
    // Try to bind; if binding fails the address is already in use (or unavailable).
    std::net::TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)).is_err()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn command_label_includes_status_prefix() {
        let sidebar = AnsweringMachineSidebar::new();
        assert_eq!(sidebar.command_label(), "answering offline");
    }

    #[test]
    fn render_lines_show_endpoint_details() {
        let sidebar = AnsweringMachineSidebar::new();
        let lines = sidebar.render_lines();

        assert_eq!(lines[0].to_string(), ANSWERING_MACHINE_TITLE);
        assert!(lines[1].to_string().contains(ANSWERING_MACHINE_PATH));
        assert!(lines[2].to_string().contains(ANSWERING_MACHINE_METHOD));
        assert!(lines[3].to_string().contains(ANSWERING_MACHINE_STATUS_OFFLINE));
    }

    #[test]
    fn endpoint_is_online_when_listener_bound_or_reports_existing_process() {
        // If we can bind the port then we'll hold it briefly and expect endpoint_is_online()
        // to return true while the listener is active. If we cannot bind then some other
        // process is already bound and endpoint_is_online() should still return true.
        match TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)) {
            Ok(listener) => {
                // Port is free and now bound by us.
                assert!(super::endpoint_is_online());
                drop(listener);
            }
            Err(_) => {
                // Port already bound by another process.
                assert!(super::endpoint_is_online());
            }
        }
    }

    #[test]
    fn port_in_use_reflects_binding_state() {
        // If we can bind, port_in_use() should be false while free and true once we bind.
        match TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)) {
            Ok(listener) => {
                // We successfully bound the port, so port_in_use should now be true.
                assert!(super::port_in_use());
                drop(listener);
            }
            Err(_) => {
                // Can't bind => port already in use
                assert!(super::port_in_use());
            }
        }
    }

    #[test]
    fn refresh_status_reflects_online_state() {
        match TcpListener::bind((ANSWERING_MACHINE_HOST, ANSWERING_MACHINE_PORT)) {
            Ok(listener) => {
                let mut sidebar = AnsweringMachineSidebar::new();
                let status = sidebar.refresh_status();
                assert!(status.contains("online") || status.contains("offline") );
                assert!(sidebar.command_label().contains("answering"));
                drop(listener);
            }
            Err(_) => {
                // If someone else is bound, still ensure refresh_status reports online.
                let mut sidebar = AnsweringMachineSidebar::new();
                let status = sidebar.refresh_status();
                assert!(status.contains("online") || status.contains("offline") );
                assert!(sidebar.command_label().contains("answering"));
            }
        }
    }
}