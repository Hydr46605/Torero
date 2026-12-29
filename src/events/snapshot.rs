use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::commands::PermissionMask;
use crate::ids::{MatadorId, ServerId};
use crate::{Error, Result};

/// Metadata visible to the bot at READY, not a live cache or an authorization decision.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerSnapshot {
    channels: Option<HashSet<MatadorId>>,
    roles: Option<HashMap<MatadorId, Option<PermissionMask>>>,
    members: Option<HashMap<MatadorId, Option<Vec<MatadorId>>>>,
}

impl fmt::Debug for ServerSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerSnapshot")
            .field("channels", &self.channels.as_ref().map(HashSet::len))
            .field("roles", &self.roles.as_ref().map(HashMap::len))
            .field("members", &self.members.as_ref().map(HashMap::len))
            .finish()
    }
}

impl ServerSnapshot {
    pub fn channel_ids(&self) -> Option<&HashSet<MatadorId>> {
        self.channels.as_ref()
    }

    /// A listed role may lack a permission mask.
    pub fn roles(&self) -> Option<&HashMap<MatadorId, Option<PermissionMask>>> {
        self.roles.as_ref()
    }

    /// Only visible members. `None` is not an empty list.
    pub fn members(&self) -> Option<&HashMap<MatadorId, Option<Vec<MatadorId>>>> {
        self.members.as_ref()
    }

    pub fn member_roles(&self, user: &MatadorId) -> Option<&[MatadorId]> {
        self.members()?.get(user)?.as_deref()
    }

    /// Union of explicitly listed roles. Missing membership, roles or masks yield `None`.
    /// Does not account for ownership, defaults, hierarchy or channel overwrites.
    pub fn listed_role_bits(&self, user: &MatadorId) -> Option<PermissionMask> {
        let roles = self.roles()?;
        self.member_roles(user)?
            .iter()
            .try_fold(PermissionMask::zero(), |bits, id| {
                Some(bits | (*roles.get(id)?)?)
            })
    }
}

#[derive(Deserialize)]
struct Directory<'a> {
    #[serde(borrow)]
    servers: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct Server<'a> {
    id: ServerId,
    #[serde(borrow)]
    channels: Option<Vec<&'a RawValue>>,
    roles: Option<Vec<&'a RawValue>>,
    members: Option<Vec<&'a RawValue>>,
}

#[derive(Deserialize)]
struct Identity {
    id: MatadorId,
}

#[derive(Deserialize)]
struct Role {
    id: MatadorId,
    permissions: Option<PermissionMask>,
}

#[derive(Deserialize)]
struct Member<'a> {
    #[serde(borrow)]
    user: &'a RawValue,
    user_id: Option<MatadorId>,
    roles: Option<Vec<MatadorId>>,
}

// Serde accepts positional arrays for structs; a snapshot must name every identity.
fn object<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T> {
    if !raw.get().starts_with('{') {
        return Err(Error::InvalidInput("expected a READY object"));
    }
    Ok(serde_json::from_str(raw.get())?)
}

pub(super) fn parse(text: &str) -> Result<HashMap<ServerId, ServerSnapshot>> {
    let directory: Directory<'_> = serde_json::from_str(text)?;
    let mut servers = HashMap::new();
    for raw in directory.servers {
        let server: Server<'_> = object(raw)?;
        let snapshot = ServerSnapshot {
            channels: server.channels.map(channels).transpose()?,
            roles: server.roles.map(roles).transpose()?,
            members: server.members.map(members).transpose()?,
        };
        if servers.insert(server.id, snapshot).is_some() {
            return Err(Error::InvalidInput("duplicate READY server"));
        }
    }
    Ok(servers)
}

fn channels(rows: Vec<&RawValue>) -> Result<HashSet<MatadorId>> {
    let mut ids = HashSet::new();
    for raw in rows {
        if !ids.insert(object::<Identity>(raw)?.id) {
            return Err(Error::InvalidInput("duplicate READY channel"));
        }
    }
    Ok(ids)
}

fn roles(rows: Vec<&RawValue>) -> Result<HashMap<MatadorId, Option<PermissionMask>>> {
    let mut roles = HashMap::new();
    for raw in rows {
        let role: Role = object(raw)?;
        if roles.insert(role.id, role.permissions).is_some() {
            return Err(Error::InvalidInput("duplicate READY role"));
        }
    }
    Ok(roles)
}

fn members(rows: Vec<&RawValue>) -> Result<HashMap<MatadorId, Option<Vec<MatadorId>>>> {
    let mut members = HashMap::new();
    for raw in rows {
        let member: Member<'_> = object(raw)?;
        let user = object::<Identity>(member.user)?.id;
        if member.user_id.is_some_and(|id| id != user)
            || members.insert(user, member.roles).is_some()
        {
            return Err(Error::InvalidInput("ambiguous READY member"));
        }
    }
    Ok(members)
}
