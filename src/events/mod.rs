mod activity;
mod cache;
mod interaction;
mod options;
mod permissions;
mod ready;
mod server_lifecycle;
mod snapshot;

pub use activity::{ChannelEvent, MemberEvent, MessageKey, ReactionEvent, TypingEvent, VoiceEvent};
pub use cache::{CacheStatus, CacheUsage, ServerCache};
pub use interaction::{InteractionContextIds, InteractionEvent, InteractionKind};
pub use options::{InteractionOptionValue, InteractionOptions};
pub use permissions::{ChannelBits, InteractionRoles, PermissionGap, RoleEvidence};
pub use ready::ReadyEvent;
pub use snapshot::{ChannelDescription, ServerSnapshot};

use std::borrow::Cow;

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::error::Result;
use crate::ids::{MatadorId, ServerId};
use crate::messages::Message;

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum GatewayEvent {
    Ready(ReadyEvent),
    MessageCreated(Message),
    MessageUpdated(Message),
    MessageDeleted(MessageKey),
    ReactionAdded(ReactionEvent),
    ReactionRemoved(ReactionEvent),
    ChannelCreated(ChannelEvent),
    ChannelDeleted(ChannelEvent),
    MemberJoined(MemberEvent),
    MemberUpdated(MemberEvent),
    MemberLeft(MemberEvent),
    DmCreated(MatadorId),
    DmDeleted(MatadorId),
    UserUpdated(MatadorId),
    ProfileUpdated(MatadorId),
    TypingStarted(TypingEvent),
    Voice(VoiceEvent),
    ServerCreated(ServerId),
    ServerUpdated(ServerId),
    ServerDeleted(ServerId),
    Interaction(Box<InteractionEvent>),
    Ignored,
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    t: Cow<'a, str>,
    #[serde(borrow, default)]
    d: Option<&'a RawValue>,
}

/// Local limit on the `d` object of an interaction, including options and selections.
pub const MAX_INTERACTION_BYTES: usize = 256 * 1024;

/// Per collection, including null options. Bounds heap growth from many tiny entries.
pub const MAX_INTERACTION_ITEMS: usize = 1024;

/// Decode a JSON object. Unknown event names need no owned JSON tree.
pub fn parse_gateway_event(text: &str) -> Result<GatewayEvent> {
    let frame = envelope(text)?;
    decode(&frame, false)
}

/// Like [`parse_gateway_event`], but retain visible role, member and channel IDs on READY.
pub fn parse_with_snapshots(text: &str) -> Result<GatewayEvent> {
    decode(&envelope(text)?, true)
}

/// Skip unwanted activity before allocating its typed payload. `READY` and
/// `INTERACTION` always pass through. The predicate receives a wire event name.
pub fn parse_with_activity_filter(text: &str, accept: fn(&str) -> bool) -> Result<GatewayEvent> {
    filtered(&envelope(text)?, false, Some(accept))
}

fn filtered(
    frame: &Envelope<'_>,
    snapshots: bool,
    accept: Option<fn(&str) -> bool>,
) -> Result<GatewayEvent> {
    if !matches!(frame.t.as_ref(), "READY" | "INTERACTION")
        && accept.is_some_and(|allow| !allow(&frame.t))
    {
        return Ok(GatewayEvent::Ignored);
    }
    decode(frame, snapshots)
}

fn envelope(text: &str) -> Result<Envelope<'_>> {
    // Serde also accepts positional arrays for structs, but a frame must name its fields.
    if !text.trim_start().starts_with('{') {
        return Err(crate::Error::InvalidInput("expected a gateway object"));
    }
    Ok(serde_json::from_str(text)?)
}

/// Role evidence from one member lookup. A hidden role list is unknown, never empty.
pub(crate) fn member_roles(
    server: &ServerId,
    person: &MatadorId,
    raw: &RawValue,
) -> Result<Vec<MatadorId>> {
    let parsed = snapshot::parse_member(server, raw)?;
    if parsed.id != *person {
        return Err(crate::Error::InvalidInput("unexpected member identity"));
    }
    parsed
        .roles
        .ok_or(crate::Error::InvalidInput("member roles unavailable"))
}

pub(super) fn session_event(
    text: &str,
    snapshots: bool,
    accept: Option<fn(&str) -> bool>,
    cache: Option<&ServerCache>,
) -> Result<GatewayEvent> {
    let frame = envelope(text)?;
    if let Some(event) = cache.and_then(|c| c.update(&frame.t, frame.d)) {
        return Ok(if accept.is_none_or(|filter| filter(&frame.t)) {
            event
        } else {
            GatewayEvent::Ignored
        });
    }
    match filtered(&frame, snapshots, accept) {
        Ok(GatewayEvent::Ready(ready)) => {
            if let Some(cache) = cache {
                cache.ready(frame.d.map_or("null", RawValue::get), &ready);
            }
            Ok(GatewayEvent::Ready(ready))
        }
        Err(error) if frame.t == "INTERACTION" => {
            tracing::warn!(%error, "discarding malformed interaction");
            Ok(GatewayEvent::Ignored)
        }
        result => result,
    }
}

fn decode(frame: &Envelope<'_>, snapshots: bool) -> Result<GatewayEvent> {
    let text = frame.d.map_or("null", RawValue::get);
    if matches!(frame.t.as_ref(), "INTERACTION" | "READY") && !text.starts_with('{') {
        return Err(crate::Error::InvalidInput("missing gateway payload object"));
    }
    match frame.t.as_ref() {
        "READY" => ready::parse_ready_event(text, snapshots).map(GatewayEvent::Ready),
        "SERVER_CREATE" => server_lifecycle_event(text, GatewayEvent::ServerCreated),
        "SERVER_UPDATE" => server_lifecycle_event(text, GatewayEvent::ServerUpdated),
        "SERVER_DELETE" => server_lifecycle_event(text, GatewayEvent::ServerDeleted),
        "INTERACTION" if text.len() > MAX_INTERACTION_BYTES => Err(crate::Error::InvalidInput(
            "interaction payload exceeds 256 KiB",
        )),
        "INTERACTION" => Ok(GatewayEvent::Interaction(serde_json::from_str(text)?)),
        "MESSAGE_CREATE" => Ok(optional(text, GatewayEvent::MessageCreated)),
        "MESSAGE_UPDATE" => Ok(optional(text, GatewayEvent::MessageUpdated)),
        kind => Ok(activity::decode(kind, text)),
    }
}

fn optional<T: serde::de::DeserializeOwned>(
    text: &str,
    wrap: impl FnOnce(T) -> GatewayEvent,
) -> GatewayEvent {
    if !text.starts_with('{') {
        return GatewayEvent::Ignored;
    }
    serde_json::from_str(text).map_or(GatewayEvent::Ignored, wrap)
}

fn server_lifecycle_event(
    text: &str,
    event_for: impl FnOnce(ServerId) -> GatewayEvent,
) -> Result<GatewayEvent> {
    let server_id = server_lifecycle::parse_server_lifecycle_id(text);
    Ok(server_id.map_or(GatewayEvent::Ignored, event_for))
}
