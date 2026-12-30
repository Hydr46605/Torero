//! Inputs and responses for scoped server, channel and thread operations.

use serde::{Deserialize, Serialize};

use crate::commands::PermissionMask;
use crate::ids::MatadorId;
use crate::{Error, Result};

/// An ordered channel entry. `None` explicitly moves it to the top level.
#[derive(Clone, Debug, Serialize)]
pub struct ChannelPlacement {
    pub id: MatadorId,
    pub parent_id: Option<MatadorId>,
}

/// Only supplied fields are patched. A supplied permission mask replaces all bits.
#[derive(Default, Serialize)]
pub struct RolePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<PermissionMask>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mentionable: Option<bool>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ChannelKind {
    Text,
    Voice,
    Category,
    Announcement,
    Forum,
    Stage,
}

/// Accept both the ID returned by role creation and resource objects with an ID.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Created {
    Id(MatadorId),
    Resource { id: MatadorId },
}

impl Created {
    pub(crate) fn id(self) -> MatadorId {
        match self {
            Self::Id(id) | Self::Resource { id } => id,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct ThreadSummary {
    pub id: MatadorId,
    pub name: Option<String>,
}

/// Only metadata is retained, even if the server includes a webhook secret.
#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Hook {
    pub id: MatadorId,
    pub channel_id: MatadorId,
    pub name: Option<String>,
}

#[derive(Deserialize)]
#[serde(try_from = "InviteWire")]
pub struct Invite(String);

#[derive(Deserialize)]
struct InviteWire {
    code: String,
}

impl TryFrom<InviteWire> for Invite {
    type Error = Error;
    fn try_from(wire: InviteWire) -> Result<Self> {
        Self::parse(wire.code)
    }
}

impl Invite {
    pub fn parse(code: impl Into<String>) -> Result<Self> {
        let code = code.into();
        if matches!(code.as_str(), "" | "." | "..") || code.chars().any(char::is_control) {
            return Err(Error::InvalidInput("invalid invite code"));
        }
        Ok(Self(code))
    }

    /// Treat the code as a credential. Do not log it or publish it by accident.
    pub fn code(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Invite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Invite(<redacted>)")
    }
}

/// Explicit member/role choice prevents a role ID being sent as a member overwrite.
#[derive(Clone, Debug)]
pub enum Target {
    Member(MatadorId),
    Role(MatadorId),
}

#[derive(Clone, Debug, Serialize)]
pub struct Overwrite {
    pub(crate) target: MatadorId,
    pub(crate) member: bool,
    pub(crate) allow: PermissionMask,
    pub(crate) deny: PermissionMask,
}

impl Overwrite {
    pub fn new(target: Target, allow: PermissionMask, deny: PermissionMask) -> Result<Self> {
        if allow.bits() & deny.bits() != 0 {
            return Err(Error::InvalidInput("overlapping allow and deny masks"));
        }
        let (member, target) = match target {
            Target::Member(id) => (true, id),
            Target::Role(id) => (false, id),
        };
        Ok(Self {
            target,
            member,
            allow,
            deny,
        })
    }
}

/// A complete scheduled event. Times are Unix seconds, not milliseconds.
#[derive(Clone, Debug, Serialize)]
pub struct ScheduledEvent {
    name: String,
    place: String,
    starts: u64,
    ends: u64,
}

impl ScheduledEvent {
    pub fn new(name: &str, place: &str, seconds: std::ops::Range<u64>) -> Result<Self> {
        if seconds.is_empty() {
            return Err(Error::InvalidInput("event must end after its start"));
        }
        Ok(Self {
            name: checked_name(name)?.to_owned(),
            place: place.to_owned(),
            starts: seconds.start,
            ends: seconds.end,
        })
    }
}

pub(crate) fn checked_name(name: &str) -> Result<&str> {
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err(Error::InvalidInput("missing or malformed resource name"));
    }
    Ok(name)
}
