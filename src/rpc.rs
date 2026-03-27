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
