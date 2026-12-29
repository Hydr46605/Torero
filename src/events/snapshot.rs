use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::commands::PermissionMask;
use crate::ids::{MatadorId, ServerId};
use crate::{Error, Result};

pub(super) type Servers = HashMap<ServerId, Arc<ServerSnapshot>>;
type MemberMap = HashMap<MatadorId, Option<Vec<MatadorId>>>;

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Members {
    pub(super) rows: MemberMap,
    pub(super) entries: usize,
}

/// Point-in-time metadata visible to the bot, never an authorization decision.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerSnapshot {
    pub(super) channels: Option<HashSet<MatadorId>>,
    roles: Option<HashMap<MatadorId, Option<PermissionMask>>>,
    pub(super) members: Option<Arc<Members>>,
}

impl fmt::Debug for ServerSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerSnapshot")
            .field("channels", &self.channels.as_ref().map(HashSet::len))
            .field("roles", &self.roles.as_ref().map(HashMap::len))
            .field("members", &self.members().map(HashMap::len))
            .finish()
    }
}

impl ServerSnapshot {
    pub(super) fn entries(&self) -> usize {
        1 + self.channels.as_ref().map_or(0, HashSet::len)
            + self.roles.as_ref().map_or(0, HashMap::len)
            + self.members.as_ref().map_or(0, |members| members.entries)
    }

    /// Channel IDs listed by Matador, or `None` if the list was unavailable.
    pub fn channel_ids(&self) -> Option<&HashSet<MatadorId>> {
        self.channels.as_ref()
    }

    /// A listed role may lack a permission mask.
    pub fn roles(&self) -> Option<&HashMap<MatadorId, Option<PermissionMask>>> {
        self.roles.as_ref()
    }

    /// Only visible members. `None` is not an empty list.
    pub fn members(&self) -> Option<&HashMap<MatadorId, Option<Vec<MatadorId>>>> {
        self.members.as_ref().map(|members| &members.rows)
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
    server_id: Option<ServerId>,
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
struct ScopedId {
    id: MatadorId,
    server_id: Option<ServerId>,
}

#[derive(Deserialize)]
struct Role {
    id: MatadorId,
    server_id: Option<ServerId>,
    permissions: Option<PermissionMask>,
}

#[derive(Deserialize)]
struct Member<'a> {
    #[serde(borrow)]
    user: &'a RawValue,
    user_id: Option<MatadorId>,
    server_id: Option<ServerId>,
    roles: Option<Vec<MatadorId>>,
}

// Serde accepts positional arrays for structs; a snapshot must name every identity.
pub(super) fn object<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T> {
    if !raw.get().starts_with('{') {
        return Err(Error::InvalidInput("expected a server data object"));
    }
    Ok(serde_json::from_str(raw.get())?)
}

pub(super) fn parse(text: &str) -> Result<Servers> {
    let directory: Directory<'_> = serde_json::from_str(text)?;
    let mut servers = HashMap::new();
    for raw in directory.servers {
        let (id, snapshot) = parse_server(raw)?;
        if servers.insert(id, Arc::new(snapshot)).is_some() {
            return Err(Error::InvalidInput("duplicate READY server"));
        }
    }
    Ok(servers)
}

fn check_scope(id: &ServerId, supplied: Option<&ServerId>) -> Result<()> {
    if supplied.is_some_and(|other| other != id) {
        return Err(Error::InvalidInput("conflicting server IDs"));
    }
    Ok(())
}

pub(super) fn parse_server(raw: &RawValue) -> Result<(ServerId, ServerSnapshot)> {
    let server: Server<'_> = object(raw)?;
    let id = server.id;
    check_scope(&id, server.server_id.as_ref())?;
    let snapshot = ServerSnapshot {
        channels: server
            .channels
            .map(|rows| channels(&id, rows))
            .transpose()?,
        roles: server.roles.map(|rows| roles(&id, rows)).transpose()?,
        members: server.members.map(|rows| members(&id, rows)).transpose()?,
    };
    Ok((id, snapshot))
}

fn channels(server: &ServerId, rows: Vec<&RawValue>) -> Result<HashSet<MatadorId>> {
    let mut ids = HashSet::new();
    for raw in rows {
        let row = object::<ScopedId>(raw)?;
        check_scope(server, row.server_id.as_ref())?;
        if !ids.insert(row.id) {
            return Err(Error::InvalidInput("duplicate READY channel"));
        }
    }
    Ok(ids)
}

fn roles(
    server: &ServerId,
    rows: Vec<&RawValue>,
) -> Result<HashMap<MatadorId, Option<PermissionMask>>> {
    let mut roles = HashMap::new();
    for raw in rows {
        let role: Role = object(raw)?;
        check_scope(server, role.server_id.as_ref())?;
        if roles.insert(role.id, role.permissions).is_some() {
            return Err(Error::InvalidInput("duplicate READY role"));
        }
    }
    Ok(roles)
}

pub(super) fn parse_member(
    server: &ServerId,
    raw: &RawValue,
) -> Result<(MatadorId, Option<Vec<MatadorId>>)> {
    let member: Member<'_> = object(raw)?;
    check_scope(server, member.server_id.as_ref())?;
    let user = object::<Identity>(member.user)?.id;
    if member.user_id.is_some_and(|id| id != user) {
        return Err(Error::InvalidInput("conflicting member IDs"));
    }
    Ok((user, member.roles))
}

fn members(server: &ServerId, rows: Vec<&RawValue>) -> Result<Arc<Members>> {
    let mut members = Members::default();
    for raw in rows {
        let (user, roles) = parse_member(server, raw)?;
        members.entries += 1 + roles.as_ref().map_or(0, Vec::len);
        if members.rows.insert(user, roles).is_some() {
            return Err(Error::InvalidInput("ambiguous READY member"));
        }
    }
    Ok(Arc::new(members))
}
