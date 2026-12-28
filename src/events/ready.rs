use std::collections::HashSet;

use serde::Deserialize;

use crate::error::Result;
use crate::ids::{MatadorId, ServerId};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadyEvent {
    server_ids: HashSet<ServerId>,
    bot: Option<MatadorId>,
    dms: HashSet<MatadorId>,
}

impl ReadyEvent {
    pub fn bot_id(&self) -> Option<&MatadorId> {
        self.bot.as_ref()
    }

    pub fn dm_ids(&self) -> &HashSet<MatadorId> {
        &self.dms
    }

    pub fn server_ids(&self) -> &HashSet<ServerId> {
        &self.server_ids
    }

    pub fn into_server_ids(self) -> HashSet<ServerId> {
        self.server_ids
    }
}

#[derive(Deserialize)]
struct Identity {
    id: MatadorId,
}

#[derive(Deserialize)]
struct ReadyWire {
    servers: Vec<ReadyServerWire>,
    me: Option<Identity>,
    dms: Option<Vec<Identity>>,
}

#[derive(Deserialize)]
struct ReadyServerWire {
    id: ServerId,
}

pub(crate) fn parse_ready_event(text: &str) -> Result<ReadyEvent> {
    let payload: ReadyWire = serde_json::from_str(text)?;
    let server_ids = payload
        .servers
        .into_iter()
        .map(|server| server.id)
        .collect();
    let bot = payload.me.map(|user| user.id);
    let dms = payload
        .dms
        .unwrap_or_default()
        .into_iter()
        .map(|dm| dm.id)
        .collect();
    Ok(ReadyEvent {
        server_ids,
        bot,
        dms,
    })
}
