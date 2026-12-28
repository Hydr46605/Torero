use serde::Deserialize;

use crate::error::Result;
use crate::ids::ServerId;

const MAX_SERVER_NESTING_DEPTH: usize = 2;

#[derive(Deserialize)]
struct ServerLifecycleEnvelope {
    #[serde(rename = "d")]
    payload: Option<serde_json::Value>,
}

pub(crate) fn parse_server_lifecycle_id(text: &str) -> Result<Option<ServerId>> {
    let envelope: ServerLifecycleEnvelope = serde_json::from_str(text)?;
    Ok(envelope.payload.as_ref().and_then(server_id_from_payload))
}

fn server_id_from_payload(payload: &serde_json::Value) -> Option<ServerId> {
    let mut current = payload;
    for _ in 0..=MAX_SERVER_NESTING_DEPTH {
        match current {
            serde_json::Value::String(id) => return ServerId::parse(id).ok(),
            serde_json::Value::Object(fields) => {
                if let Some(id) = direct_server_id(fields) {
                    return Some(id);
                }
                current = fields.get("server")?;
            }
            _ => return None,
        }
    }
    None
}

fn direct_server_id(fields: &serde_json::Map<String, serde_json::Value>) -> Option<ServerId> {
    parse_server_id_field(fields.get("id"))
        .or_else(|| parse_server_id_field(fields.get("server_id")))
}

fn parse_server_id_field(value: Option<&serde_json::Value>) -> Option<ServerId> {
    value
        .and_then(serde_json::Value::as_str)
        .and_then(|id| ServerId::parse(id).ok())
}
