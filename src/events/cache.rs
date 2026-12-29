use std::sync::{Arc, Mutex, MutexGuard};

use serde::Deserialize;
use serde_json::value::RawValue;

use super::snapshot::{self, Servers};
use super::{GatewayEvent, InteractionContextIds, InteractionRoles, MemberEvent, PermissionGap};
use super::{ReadyEvent, ServerSnapshot, server_lifecycle};
use crate::ids::{MatadorId, ServerId};
use crate::{Error, Result};

#[cfg(test)]
mod tests;

/// Availability of one gateway's observations. Only `Ready` permits reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheStatus {
    /// No active session has delivered READY.
    #[default]
    Disconnected,
    /// A READY and subsequent changes were applied. Some fields may be hidden.
    Ready,
    /// A relevant payload could not be reconciled. Wait for a new READY.
    Invalid,
    /// Retaining this directory would exceed the configured entry budget.
    LimitExceeded,
}

/// A shared read handle for one shard. Clones observe the same session.
/// The default limit is 100,000 entries. Never authorize actions from cache data.
#[derive(Clone)]
pub struct ServerCache {
    state: Arc<Mutex<State>>,
    limit: usize,
}

#[derive(Default)]
struct State {
    attached: bool,
    bot: Option<MatadorId>,
    status: CacheStatus,
    servers: Servers,
    entries: usize,
}

impl Default for ServerCache {
    fn default() -> Self {
        Self::with_limit(100_000)
    }
}

/// A consistent sample of retained state, without IDs or references to snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CacheUsage {
    pub status: CacheStatus,
    pub servers: usize,
    /// Entries, not bytes. Caller-held snapshots are outside this count.
    pub entries: usize,
    pub limit: usize,
}

impl std::fmt::Debug for ServerCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let usage = self.usage();
        f.debug_struct("ServerCache")
            .field("status", &usage.status)
            .field("servers", &usage.servers)
            .field("entries", &usage.entries)
            .field("limit", &self.limit)
            .finish()
    }
}

impl ServerCache {
    /// Check the directory budget without cloning any server or enumerating members.
    pub fn usage(&self) -> CacheUsage {
        let state = self.lock();
        CacheUsage {
            status: state.status,
            servers: state.servers.len(),
            entries: state.entries,
            limit: self.limit,
        }
    }

    /// Count each server, channel, emoji name, overwrite, role, member and role assignment once.
    /// The cap applies to retained entries, not temporary frames or caller-held snapshots.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            state: Arc::default(),
            limit,
        }
    }

    /// Check whether the most recent session still has usable observations.
    pub fn status(&self) -> CacheStatus {
        self.lock().status
    }

    /// Return an immutable view. Read again after a change or disconnect.
    pub fn server(&self, id: &ServerId) -> Option<Arc<ServerSnapshot>> {
        self.lock().servers.get(id).cloned()
    }

    /// Bot person ID from READY, if supplied. This is not the application ID.
    pub fn bot_id(&self) -> Option<MatadorId> {
        self.lock().bot.clone()
    }

    /// Read both subjects from one cache generation. No effective authorization is implied.
    pub fn interaction_roles(
        &self,
        ids: &InteractionContextIds,
    ) -> std::result::Result<InteractionRoles, PermissionGap> {
        let id = ids.server_id.as_ref().ok_or(PermissionGap::Server)?;
        let (server, bot) = {
            let state = self.lock();
            if state.status != CacheStatus::Ready {
                return Err(PermissionGap::Directory);
            }
            (
                state
                    .servers
                    .get(id)
                    .cloned()
                    .ok_or(PermissionGap::Server)?,
                state.bot.clone(),
            )
        };
        server.interaction_roles(ids, bot.as_ref())
    }

    /// `Some([])` means no visible servers. `None` means the directory is unavailable.
    pub fn server_ids(&self) -> Option<Vec<ServerId>> {
        let state = self.lock();
        (state.status == CacheStatus::Ready).then(|| state.servers.keys().cloned().collect())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("server cache lock poisoned")
    }

    pub(crate) fn attach(&self) -> Result<CacheSession<'_>> {
        let mut state = self.lock();
        if state.attached {
            return Err(Error::GatewayConfiguration(
                "use a separate server cache per listener".into(),
            ));
        }
        state.attached = true;
        Ok(CacheSession(self))
    }

    pub(super) fn ready(&self, text: &str, ready: &ReadyEvent) {
        let servers = match &ready.snapshots {
            Some(servers) => servers.as_ref().clone(),
            None => match snapshot::parse(text) {
                Ok(servers) => servers,
                Err(_) => return self.lock().clear(CacheStatus::Invalid),
            },
        };
        let entries = servers.values().map(|server| server.entries()).sum();
        let mut state = self.lock();
        if entries > self.limit {
            state.clear(CacheStatus::LimitExceeded);
        } else {
            state.entries = entries;
            state.bot = ready.bot_id().cloned();
            state.servers = servers;
            state.status = CacheStatus::Ready;
        }
    }

    pub(super) fn update(&self, kind: &str, data: Option<&RawValue>) -> Option<GatewayEvent> {
        let change = Change::decode(kind, data)?;
        let mut state = self.lock();
        let Ok(change) = change else {
            if state.status == CacheStatus::Ready {
                state.clear(CacheStatus::Invalid);
            }
            return None;
        };
        let event = change.event(kind, &state.servers);
        if state.status == CacheStatus::Ready {
            state.apply(change);
            if state.entries > self.limit {
                state.clear(CacheStatus::LimitExceeded);
            }
        }
        Some(event)
    }
}

// Keep the lease across reconnect delays, but never keep the previous session's data.
pub(crate) struct CacheSession<'a>(&'a ServerCache);

impl CacheSession<'_> {
    pub(crate) fn disconnected(&self) {
        self.0.lock().clear(CacheStatus::Disconnected);
    }
}

impl Drop for CacheSession<'_> {
    fn drop(&mut self) {
        *self.0.lock() = State::default();
    }
}

enum Change {
    Server(ServerId, ServerSnapshot, bool),
    Delete(ServerId),
    Channel(snapshot::ChannelChange, bool),
    Member(ServerId, snapshot::ParsedMember, bool),
}

#[derive(Deserialize)]
struct Membership<'a> {
    server_id: ServerId,
    user_id: Option<MatadorId>,
    #[serde(borrow)]
    member: Option<&'a RawValue>,
}

impl Change {
    fn event(&self, kind: &str, servers: &Servers) -> GatewayEvent {
        use GatewayEvent as G;
        match self {
            Self::Server(id, _, false) => G::ServerCreated(id.clone()),
            Self::Server(id, _, true) => G::ServerUpdated(id.clone()),
            Self::Delete(id) => G::ServerDeleted(id.clone()),
            Self::Channel(change, true) => G::ChannelCreated(change.event.clone()),
            Self::Channel(change, false) => G::ChannelDeleted(change.event.clone()),
            Self::Member(server_id, member, left) => {
                let event = MemberEvent {
                    server_id: server_id.clone(),
                    user_id: member.id.clone(),
                    username: member.username.clone().or_else(|| {
                        servers
                            .get(server_id)?
                            .username(&member.id)
                            .map(str::to_owned)
                    }),
                };
                if *left {
                    G::MemberLeft(event)
                } else if kind == "MEMBER_JOIN" {
                    G::MemberJoined(event)
                } else {
                    G::MemberUpdated(event)
                }
            }
        }
    }

    fn decode(kind: &str, data: Option<&RawValue>) -> Option<Result<Self>> {
        let payload = || data.ok_or(Error::InvalidInput("missing server update"));
        Some(match kind {
            "SERVER_CREATE" | "SERVER_UPDATE" | "SERVER_DELETE" => {
                payload().and_then(|raw| Self::server(kind, raw))
            }
            "CHANNEL_CREATE" | "CHANNEL_DELETE" => payload()
                .and_then(snapshot::channel_change)
                .map(|change| Self::Channel(change, kind == "CHANNEL_CREATE")),
            "MEMBER_JOIN" | "MEMBER_UPDATE" | "MEMBER_LEAVE" => {
                payload().and_then(|raw| Self::member(raw, kind == "MEMBER_LEAVE"))
            }
            _ => return None,
        })
    }

    fn server(kind: &str, raw: &RawValue) -> Result<Self> {
        let id = server_lifecycle::parse_server_lifecycle_id(raw.get())
            .ok_or(Error::InvalidInput("ambiguous server update"))?;
        if kind == "SERVER_DELETE" {
            return Ok(Self::Delete(id));
        }
        let (_, server) = snapshot::parse_server(raw)?;
        Ok(Self::Server(id, server, kind == "SERVER_UPDATE"))
    }

    fn member(raw: &RawValue, left: bool) -> Result<Self> {
        let event: Membership<'_> = snapshot::object(raw)?;
        let id = event.server_id;
        let member = match event.member {
            Some(raw) => {
                let member = snapshot::parse_member(&id, raw)?;
                if event.user_id.is_some_and(|outer| outer != member.id) {
                    return Err(Error::InvalidInput("ambiguous member update"));
                }
                member
            }
            None => snapshot::ParsedMember {
                bot: None,
                id: event
                    .user_id
                    .ok_or(Error::InvalidInput("missing member ID"))?,
                roles: None,
                username: None,
            },
        };
        Ok(Self::Member(id, member, left))
    }
}

impl State {
    fn clear(&mut self, status: CacheStatus) {
        self.bot = None;
        self.servers = Servers::new();
        self.entries = 0;
        self.status = status;
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Server(id, mut next, update) => {
                if let Some(old) = self.servers.remove(&id) {
                    self.entries -= old.entries();
                    // Matador sends member changes separately from empty SERVER_UPDATE lists.
                    if update && next.members().is_none_or(|rows| rows.is_empty()) {
                        next.members = old.members.clone();
                        next.usernames = old.usernames.clone();
                    }
                    if update && next.name.is_none() {
                        next.name = old.name.clone();
                    }
                } else if update {
                    return;
                }
                self.entries += next.entries();
                self.servers.insert(id, Arc::new(next));
            }
            Change::Delete(id) => {
                if let Some(old) = self.servers.remove(&id) {
                    self.entries -= old.entries();
                }
            }
            Change::Channel(change, created) => {
                let snapshot::ChannelChange {
                    event,
                    description,
                    rules,
                    text_name,
                } = change;
                let Some(server) = self.servers.get_mut(&event.server_id) else {
                    return;
                };
                if !server
                    .channel_ids()
                    .is_some_and(|ids| created || ids.contains(&event.id))
                {
                    return;
                }
                let server = Arc::make_mut(server);
                let Some(channels) = &mut server.channels else {
                    return;
                };
                let channels = Arc::make_mut(channels);
                let names = Arc::make_mut(&mut server.text_channels);
                let descriptions = Arc::make_mut(&mut server.descriptions);
                if let Some(desc) = description.filter(|_| created) {
                    descriptions.insert(event.id.clone(), desc);
                } else {
                    descriptions.remove(&event.id);
                }
                if let Some(name) = text_name.filter(|_| created) {
                    names.insert(event.id.clone(), name);
                } else {
                    names.remove(&event.id);
                }
                self.entries -= server.rule_count;
                if server.rules.contains_key(&event.id)
                    && let Some(old) = Arc::make_mut(&mut server.rules).remove(&event.id)
                {
                    server.rule_count -= old.len();
                }
                if created {
                    if let Some(rules) = rules {
                        server.rule_count += rules.len();
                        Arc::make_mut(&mut server.rules).insert(event.id.clone(), Arc::new(rules));
                    }
                    self.entries += usize::from(channels.insert(event.id));
                } else {
                    self.entries -= usize::from(channels.remove(&event.id));
                    if channels.capacity() > 4 * channels.len().max(16) {
                        channels.shrink_to_fit();
                    }
                }
                self.entries += server.rule_count;
            }
            Change::Member(
                id,
                snapshot::ParsedMember {
                    id: user,
                    bot,
                    roles,
                    username,
                },
                left,
            ) => {
                let Some(server) = self.servers.get_mut(&id) else {
                    return;
                };
                // Without a member list each observed name consumes its own cache entry.
                if (left && server.username(&user).is_some())
                    || (!left
                        && username.is_some()
                        && server.username(&user) != username.as_deref())
                {
                    let server = Arc::make_mut(server);
                    let names = Arc::make_mut(&mut server.usernames);
                    if left {
                        names.remove(&user);
                        if names.capacity() > 4 * names.len().max(16) {
                            names.shrink_to_fit();
                        }
                        if server.members.is_none() {
                            self.entries -= 1;
                        }
                    } else if let Some(name) = username
                        && names.insert(user.clone(), name).is_none()
                        && server.members.is_none()
                    {
                        self.entries += 1;
                    }
                }
                // Avoid copying a retained directory for presence-only or repeated updates.
                let Some(existing) = &server.members else {
                    return;
                };
                if (Arc::strong_count(server) > 1 || Arc::strong_count(existing) > 1)
                    && existing.rows.get(&user) == (!left).then_some(&roles)
                    && existing.bots.get(&user).copied() == bot.filter(|_| !left)
                {
                    return;
                }
                let Some(members) = &mut Arc::make_mut(server).members else {
                    return;
                };
                let members = Arc::make_mut(members);
                if let Some(flag) = bot.filter(|_| !left) {
                    members.bots.insert(user.clone(), flag);
                } else {
                    members.bots.remove(&user);
                }
                self.entries -= members.entries;
                let old = if left {
                    members.rows.remove(&user)
                } else {
                    members.entries += 1 + roles.as_ref().map_or(0, Vec::len);
                    members.rows.insert(user, roles)
                };
                if let Some(old) = old {
                    members.entries -= 1 + old.as_ref().map_or(0, Vec::len);
                }
                if left && members.rows.capacity() > 4 * members.rows.len().max(16) {
                    members.rows.shrink_to_fit();
                }
                self.entries += members.entries;
            }
        }
    }
}
