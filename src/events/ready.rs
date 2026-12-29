use std::collections::HashSet;
use std::sync::Arc;

use serde::Deserialize;

use super::snapshot::{self, ServerSnapshot};
use crate::error::Result;
use crate::ids::{MatadorId, ServerId};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ReadyEvent {
    server_ids: HashSet<ServerId>,
    bot: Option<MatadorId>,
    dms: HashSet<MatadorId>,
    pub(super) snapshots: Option<Arc<snapshot::Servers>>,
}

impl std::fmt::Debug for ReadyEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadyEvent")
            .field("servers", &self.server_ids.len())
            .field("dms", &self.dms.len())
            .finish_non_exhaustive()
    }
}

impl ReadyEvent {
    /// Absent unless requested. Never use a point-in-time observation as permission to act.
    pub fn server(&self, id: &ServerId) -> Option<&ServerSnapshot> {
        self.snapshots.as_ref()?.get(id).map(Arc::as_ref)
    }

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

pub(crate) fn parse_ready_event(text: &str, snapshots: bool) -> Result<ReadyEvent> {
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
        snapshots: snapshots
            .then(|| snapshot::parse(text).map(Arc::new))
            .transpose()?,
        server_ids,
        bot,
        dms,
    })
}
