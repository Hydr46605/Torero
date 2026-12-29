use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::value::RawValue;

use super::permissions::{self, Rules};
use crate::commands::PermissionMask;
use crate::ids::{MatadorId, ServerId};
use crate::{Error, Result};

pub(super) type Servers = HashMap<ServerId, Arc<ServerSnapshot>>;
type MemberMap = HashMap<MatadorId, Option<Vec<MatadorId>>>;
type RoleMap = HashMap<MatadorId, Option<PermissionMask>>;

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Members {
    pub(super) rows: MemberMap,
    pub(super) bots: HashMap<MatadorId, bool>,
    pub(super) entries: usize,
}

/// Point-in-time metadata visible to the bot, never an authorization decision.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerSnapshot {
    pub(super) name: Option<String>,
    pub(super) usernames: Arc<HashMap<MatadorId, String>>,
    pub(super) owner: Option<MatadorId>,
    pub(super) positions: Arc<HashMap<MatadorId, i64>>,
    pub(super) rules: Arc<HashMap<MatadorId, Arc<Rules>>>,
    pub(super) rule_count: usize,
    pub(super) channels: Option<Arc<HashSet<MatadorId>>>,
    pub(super) text_channels: Arc<HashMap<MatadorId, String>>,
    pub(super) descriptions: Arc<HashMap<MatadorId, ChannelDescription>>,
    role_names: Arc<HashMap<MatadorId, String>>,
    emoji: Option<Arc<HashSet<String>>>,
    roles: Option<Arc<RoleMap>>,
    pub(super) members: Option<Arc<Members>>,
}

impl fmt::Debug for ServerSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerSnapshot")
            .field("channels", &self.channel_ids().map(HashSet::len))
            .field("roles", &self.roles().map(HashMap::len))
            .field("members", &self.members().map(HashMap::len))
            .finish()
    }
}

impl ServerSnapshot {
    pub fn role_name(&self, id: &MatadorId) -> Option<&str> {
        self.role_names.get(id).map(String::as_str)
    }

    /// None means Matador omitted the account flag or membership.
    pub fn member_is_bot(&self, user: &MatadorId) -> Option<bool> {
        self.members.as_ref()?.bots.get(user).copied()
    }

    pub fn channel_description(&self, id: &MatadorId) -> Option<&ChannelDescription> {
        self.descriptions.get(id)
    }

    /// Unknown is distinct from a channel explicitly reporting no overwrites.
    pub fn channel_has_overwrites(&self, id: &MatadorId) -> Option<bool> {
        Some(!self.rules.get(id)?.is_empty())
    }

    /// Checks only visible channels. Hidden overwrite lists yield None.
    pub fn role_has_overwrites(&self, id: &MatadorId) -> Option<bool> {
        self.roles()?.get(id)?;
        let key = (false, id.clone());
        let mut found = false;
        for channel in self.channel_ids()? {
            found |= self.rules.get(channel)?.contains_key(&key);
        }
        Some(found)
    }

    /// A display hint from the server snapshot, never an identifier.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The username last observed for this member, not their server nickname.
    pub fn username(&self, user: &MatadorId) -> Option<&str> {
        self.usernames.get(user).map(String::as_str)
    }
    /// Reported owner ID, not proof of authority for a later interaction.
    pub fn owner_id(&self) -> Option<&MatadorId> {
        self.owner.as_ref()
    }

    /// Named text and announcement channels visible in this snapshot.
    pub fn text_channels(&self) -> &HashMap<MatadorId, String> {
        &self.text_channels
    }

    /// Names from the last server snapshot. Missing or malformed lists are
    /// unknown, not empty. This is neither an ownership nor a permission check.
    pub fn emoji_names(&self) -> Option<&HashSet<String>> {
        self.emoji.as_deref()
    }

    pub(super) fn entries(&self) -> usize {
        1 + self.rule_count
            + self.emoji_names().map_or(0, HashSet::len)
            + self.channel_ids().map_or(0, HashSet::len)
            + self.roles().map_or(0, HashMap::len)
            + self.members.as_ref().map_or(0, |members| members.entries)
            + if self.members.is_none() {
                self.usernames.len()
            } else {
                0
            }
    }

    /// Channel IDs listed by Matador, or `None` if the list was unavailable.
    pub fn channel_ids(&self) -> Option<&HashSet<MatadorId>> {
        self.channels.as_deref()
    }

    /// A listed role may lack a permission mask.
    pub fn roles(&self) -> Option<&HashMap<MatadorId, Option<PermissionMask>>> {
        self.roles.as_deref()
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
    name: Option<&'a RawValue>,
    owner_id: Option<MatadorId>,
    server_id: Option<ServerId>,
    #[serde(borrow)]
    channels: Option<Vec<&'a RawValue>>,
    emoji: Option<&'a RawValue>,
    roles: Option<Vec<&'a RawValue>>,
    members: Option<Vec<&'a RawValue>>,
}

#[derive(Deserialize)]
struct Identity<'a> {
    id: MatadorId,
    bot: Option<bool>,
    #[serde(borrow)]
    username: Option<&'a RawValue>,
}

pub(super) fn display_name(raw: &RawValue) -> Option<String> {
    let text: String = serde_json::from_str(raw.get()).ok()?;
    (!text.trim().is_empty() && text.len() <= 256 && !text.chars().any(char::is_control))
        .then_some(text)
}

#[derive(Deserialize)]
struct Emoji {
    name: String,
    server_id: Option<ServerId>,
}

fn emoji_names(raw: &RawValue, server: &ServerId) -> Option<HashSet<String>> {
    let rows: Vec<&RawValue> = serde_json::from_str(raw.get()).ok()?;
    rows.into_iter()
        .map(|row| {
            let emoji: Emoji = object(row).ok()?;
            check_scope(server, emoji.server_id.as_ref()).ok()?;
            let name = emoji.name;
            (!name.trim().is_empty() && name.len() <= 256 && !name.chars().any(char::is_control))
                .then_some(name)
        })
        .collect()
}

#[derive(Deserialize)]
struct Channel<'a> {
    id: MatadorId,
    parent_id: Option<MatadorId>,
    server_id: Option<ServerId>,
    name: Option<&'a RawValue>,
    kind: Option<&'a RawValue>,
    #[serde(borrow)]
    overwrites: Option<Vec<&'a RawValue>>,
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChannelDescription {
    pub name: String,
    pub kind: String,
    pub parent_id: Option<MatadorId>,
}

impl Channel<'_> {
    fn description(&self) -> Option<ChannelDescription> {
        Some(ChannelDescription {
            name: display_name(self.name?)?,
            kind: display_name(self.kind?)?,
            parent_id: self.parent_id.clone(),
        })
    }

    fn text_name(&self) -> Option<String> {
        if !matches!(self.kind?.get(), "\"text\"" | "\"announcement\"") {
            return None;
        }
        let name: String = serde_json::from_str(self.name?.get()).ok()?;
        (!name.trim().is_empty() && name.len() <= 256 && !name.chars().any(char::is_control))
            .then_some(name)
    }
}

#[derive(Deserialize)]
struct Role<'a> {
    id: MatadorId,
    #[serde(borrow)]
    name: Option<&'a RawValue>,
    position: Option<i64>,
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
    let mut rules = HashMap::new();
    let mut text_channels = HashMap::new();
    let mut positions = HashMap::new();
    let mut descriptions = HashMap::new();
    let mut role_names = HashMap::new();
    let channels = server
        .channels
        .map(|rows| channels(&id, rows, &mut rules, &mut text_channels, &mut descriptions))
        .transpose()?;
    let roles = server
        .roles
        .map(|rows| roles(&id, rows, &mut positions, &mut role_names))
        .transpose()?;
    let mut usernames = HashMap::new();
    let members = server
        .members
        .map(|rows| members(&id, rows, &mut usernames))
        .transpose()?;
    let snapshot = ServerSnapshot {
        name: server.name.and_then(display_name),
        usernames: Arc::new(usernames),
        owner: server.owner_id,
        emoji: server
            .emoji
            .and_then(|raw| emoji_names(raw, &id))
            .map(Arc::new),
        rule_count: rules.values().map(|rules| rules.len()).sum(),
        rules: Arc::new(rules),
        positions: Arc::new(positions),
        role_names: Arc::new(role_names),
        descriptions: Arc::new(descriptions),
        channels: channels.map(Arc::new),
        text_channels: Arc::new(text_channels),
        roles: roles.map(Arc::new),
        members,
    };
    Ok((id, snapshot))
}

pub(super) struct ChannelChange {
    pub description: Option<ChannelDescription>,
    pub event: super::ChannelEvent,
    pub rules: Option<Rules>,
    pub text_name: Option<String>,
}

pub(super) fn channel_change(raw: &RawValue) -> Result<ChannelChange> {
    let channel: Channel<'_> = object(raw)?;
    let text_name = channel.text_name();
    let description = channel.description();
    let server_id = channel
        .server_id
        .ok_or(Error::InvalidInput("missing channel server"))?;
    let rules = channel.overwrites.map(permissions::rules).transpose()?;
    Ok(ChannelChange {
        description,
        event: super::ChannelEvent {
            server_id,
            id: channel.id,
        },
        rules,
        text_name,
    })
}

fn channels(
    server: &ServerId,
    rows: Vec<&RawValue>,
    rules: &mut HashMap<MatadorId, Arc<Rules>>,
    names: &mut HashMap<MatadorId, String>,
    descriptions: &mut HashMap<MatadorId, ChannelDescription>,
) -> Result<HashSet<MatadorId>> {
    let mut ids = HashSet::new();
    for raw in rows {
        let row = object::<Channel<'_>>(raw)?;
        check_scope(server, row.server_id.as_ref())?;
        if let Some(desc) = row.description() {
            descriptions.insert(row.id.clone(), desc);
        }
        if let Some(name) = row.text_name() {
            names.insert(row.id.clone(), name);
        }
        if let Some(items) = row.overwrites {
            rules.insert(row.id.clone(), Arc::new(permissions::rules(items)?));
        }
        if !ids.insert(row.id) {
            return Err(Error::InvalidInput("duplicate READY channel"));
        }
    }
    Ok(ids)
}

fn roles(
    server: &ServerId,
    rows: Vec<&RawValue>,
    positions: &mut HashMap<MatadorId, i64>,
    names: &mut HashMap<MatadorId, String>,
) -> Result<HashMap<MatadorId, Option<PermissionMask>>> {
    let mut roles = HashMap::new();
    for raw in rows {
        let role: Role = object(raw)?;
        check_scope(server, role.server_id.as_ref())?;
        if let Some(name) = role.name.and_then(display_name) {
            names.insert(role.id.clone(), name);
        }
        if let Some(position) = role.position {
            positions.insert(role.id.clone(), position);
        }
        if roles.insert(role.id, role.permissions).is_some() {
            return Err(Error::InvalidInput("duplicate READY role"));
        }
    }
    Ok(roles)
}

pub(super) struct ParsedMember {
    pub id: MatadorId,
    pub bot: Option<bool>,
    pub roles: Option<Vec<MatadorId>>,
    pub username: Option<String>,
}

pub(super) fn parse_member(server: &ServerId, raw: &RawValue) -> Result<ParsedMember> {
    let member: Member<'_> = object(raw)?;
    check_scope(server, member.server_id.as_ref())?;
    let identity = object::<Identity<'_>>(member.user)?;
    let user = identity.id;
    if member.user_id.is_some_and(|id| id != user) {
        return Err(Error::InvalidInput("conflicting member IDs"));
    }
    if let Some(roles) = &member.roles
        && roles.len() > 1
    {
        let mut seen = HashSet::new();
        if roles.iter().any(|role| !seen.insert(role)) {
            return Err(Error::InvalidInput("duplicate member role"));
        }
    }
    Ok(ParsedMember {
        id: user,
        bot: identity.bot,
        roles: member.roles,
        username: identity.username.and_then(display_name),
    })
}

fn members(
    server: &ServerId,
    rows: Vec<&RawValue>,
    usernames: &mut HashMap<MatadorId, String>,
) -> Result<Arc<Members>> {
    let mut members = Members::default();
    for raw in rows {
        let ParsedMember {
            id: user,
            bot,
            roles,
            username,
        } = parse_member(server, raw)?;
        if let Some(flag) = bot {
            members.bots.insert(user.clone(), flag);
        }
        if let Some(name) = username {
            usernames.insert(user.clone(), name);
        }
        members.entries += 1 + roles.as_ref().map_or(0, Vec::len);
        if members.rows.insert(user, roles).is_some() {
            return Err(Error::InvalidInput("ambiguous READY member"));
        }
    }
    Ok(Arc::new(members))
}
