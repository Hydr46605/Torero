use serde::Deserialize;
use serde_json::value::RawValue;

use crate::ids::ServerId;

const MAX_SERVER_NESTING_DEPTH: usize = 2;

#[derive(Deserialize)]
struct ServerWire<'a> {
    #[serde(borrow)]
    id: Option<&'a RawValue>,
    server_id: Option<ServerId>,
    server: Option<&'a RawValue>,
}

pub(super) fn parse_server_lifecycle_id(text: &str) -> Option<ServerId> {
    resolve(text, 0)
}

fn resolve(text: &str, depth: usize) -> Option<ServerId> {
    if depth > MAX_SERVER_NESTING_DEPTH {
        return None;
    }
    if text.starts_with('"') {
        return serde_json::from_str(text).ok();
    }
    if !text.starts_with('{') {
        return None;
    }
    let ServerWire {
        id,
        server_id,
        server,
    } = serde_json::from_str::<ServerWire<'_>>(text).ok()?;
    // Some snapshots carry a boolean id alongside the actual server_id.
    let id = id.and_then(|value| serde_json::from_str::<ServerId>(value.get()).ok());
    let nested = match server {
        Some(value) => Some(resolve(value.get(), depth + 1)?),
        None => None,
    };
    let mut ids = [id, server_id, nested].into_iter().flatten();
    let first = ids.next()?;
    ids.all(|id| id == first).then_some(first)
}
