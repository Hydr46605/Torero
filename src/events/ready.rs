use std::collections::HashSet;

use serde::Deserialize;

use crate::error::Result;
use crate::ids::ServerId;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadyEvent {
    server_ids: HashSet<ServerId>,
}

impl ReadyEvent {
    pub fn server_ids(&self) -> &HashSet<ServerId> {
        &self.server_ids
    }

    pub fn into_server_ids(self) -> HashSet<ServerId> {
        self.server_ids
    }
}

#[derive(Deserialize)]
struct ReadyEnvelope {
    #[serde(rename = "d")]
    payload: ReadyWire,
}

#[derive(Deserialize)]
struct ReadyWire {
    servers: Vec<ReadyServerWire>,
}

#[derive(Deserialize)]
struct ReadyServerWire {
    id: ServerId,
}

pub(crate) fn parse_ready_event(text: &str) -> Result<ReadyEvent> {
    let envelope: ReadyEnvelope = serde_json::from_str(text)?;
    let server_ids = envelope
        .payload
        .servers
        .into_iter()
        .map(|server| server.id)
        .collect();
    Ok(ReadyEvent { server_ids })
}
