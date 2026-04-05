mod app;
pub mod config;
pub mod extensions;
mod input;
mod layout;
pub mod neovim;
mod state;

use std::env;
use std::io::BufRead;

use anyhow::Result;

use app::App;

fn extension_worker_id(args: &[String]) -> Option<&str> {
    match args {
        [_, flag, worker_id, ..] if flag == "--extension-worker" => Some(worker_id.as_str()),
        _ => None,
    }
}

fn drain_extension_worker_stdin(reader: &mut impl BufRead) -> Result<()> {
    let mut buf = String::new();

    while reader.read_line(&mut buf)? != 0 {
        buf.clear();
    }

    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    if let Some(_id) = extension_worker_id(&args) {
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();
        drain_extension_worker_stdin(&mut handle)?;
        return Ok(());
    }

    let cwd = env::current_dir()?;
    let mut app = App::new(&cwd)?;
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn extension_worker_id_detects_worker_mode() {
        let args = vec![
            "vimai".to_string(),
            "--extension-worker".to_string(),
            "git".to_string(),
        ];
        assert_eq!(extension_worker_id(&args), Some("git"));
        assert_eq!(extension_worker_id(&["vimai".to_string()]), None);
    }

    #[test]
    fn drain_extension_worker_stdin_reads_until_eof() {
        let input = b"first line\nsecond line\n";
        let mut cursor = Cursor::new(input.as_slice());
        drain_extension_worker_stdin(&mut cursor).expect("stdin drain should succeed");
        assert_eq!(cursor.position(), input.len() as u64);
    }
}

pub mod rpc {
    use serde::{Deserialize, Serialize};
    use serde_json::Value;

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(untagged)]
    pub enum RpcMessage {
        Request(RpcRequest),
        Response(RpcResponse),
        Notification(RpcNotification),
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RpcRequest {
        pub jsonrpc: String,
        pub id: Value,
        pub method: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub params: Option<Value>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RpcResponse {
        pub jsonrpc: String,
        pub id: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub result: Option<Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub error: Option<RpcError>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RpcError {
        pub code: i32,
        pub message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub data: Option<Value>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RpcNotification {
        pub jsonrpc: String,
        pub method: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub params: Option<Value>,
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn rpc_request_and_notification_serialize_deserialize() {
            let req = RpcRequest {
                jsonrpc: "2.0".to_string(),
                id: json!(1),
                method: "m".to_string(),
                params: Some(json!({"a":1})),
            };
            let s = serde_json::to_string(&req).expect("serialize");
            let parsed: RpcMessage = serde_json::from_str(&s).expect("deserialize");
            match parsed {
                RpcMessage::Request(r) => assert_eq!(r.method, "m"),
                _ => panic!("expected request"),
            }

            let notif = RpcNotification {
                jsonrpc: "2.0".to_string(),
                method: "n".to_string(),
                params: Some(json!({"b":2})),
            };
            let s2 = serde_json::to_string(&notif).expect("serialize notif");
            let parsed2: RpcMessage = serde_json::from_str(&s2).expect("deserialize notif");
            match parsed2 {
                RpcMessage::Notification(n) => assert_eq!(n.method, "n"),
                _ => panic!("expected notification"),
            }

            let resp = RpcResponse {
                jsonrpc: "2.0".to_string(),
                id: json!(1),
                result: Some(json!("ok")),
                error: None,
            };
            let s3 = serde_json::to_string(&resp).expect("serialize resp");
            let parsed3: RpcMessage = serde_json::from_str(&s3).expect("deserialize resp");
            match parsed3 {
                RpcMessage::Response(r) => assert_eq!(r.result, Some(json!("ok"))),
                _ => panic!("expected response"),
            }
        }
    }
}

mod ui {
    use ratatui::{layout::Rect, prelude::Position};

    pub(crate) fn contains_point(area: Rect, column: u16, row: u16) -> bool {
        let max_x = area.x.saturating_add(area.width);
        let max_y = area.y.saturating_add(area.height);
        column >= area.x && column < max_x && row >= area.y && row < max_y
    }

    pub(crate) fn cursor_position_in_area(
        area: Rect,
        column: usize,
        row: usize,
        scroll: usize,
    ) -> Option<Position> {
        if area.width == 0 || area.height == 0 || row < scroll {
            return None;
        }

        let visible_row = row - scroll;
        if visible_row >= area.height as usize {
            return None;
        }

        let max_column = area.width.saturating_sub(1) as usize;
        Some(Position::new(
            area.x.saturating_add(column.min(max_column) as u16),
            area.y.saturating_add(visible_row as u16),
        ))
    }

    pub(crate) fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
        let popup_width = width.min(area.width.saturating_sub(2));
        let popup_height = height.min(area.height.saturating_sub(2));
        let x = area.x + area.width.saturating_sub(popup_width) / 2;
        let y = area.y + area.height.saturating_sub(popup_height) / 2;
        Rect::new(x, y, popup_width, popup_height)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn contains_point_respects_area_edges() {
            let area = Rect::new(5, 3, 4, 2);
            assert!(contains_point(area, 5, 3));
            assert!(contains_point(area, 8, 4));
            assert!(!contains_point(area, 9, 4));
            assert!(!contains_point(area, 8, 5));
        }

        #[test]
        fn cursor_position_in_area_clamps_columns() {
            let area = Rect::new(10, 4, 3, 3);
            let position = cursor_position_in_area(area, 99, 1, 0).expect("position should exist");
            assert_eq!(position, Position::new(12, 5));
        }

        #[test]
        fn centered_rect_keeps_requested_size_when_possible() {
            let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
            assert_eq!(rect, Rect::new(40, 15, 20, 10));
        }
    }
}
