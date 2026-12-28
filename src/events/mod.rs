mod activity;
mod interaction;
mod options;
mod ready;
mod server_lifecycle;

pub use activity::{ChannelEvent, MemberEvent, MessageKey, ReactionEvent, TypingEvent, VoiceEvent};
pub use interaction::{InteractionContextIds, InteractionEvent, InteractionKind};
pub use options::{InteractionOptionValue, InteractionOptions};
pub use ready::ReadyEvent;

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

/// Decode the payload in place. Unknown event names need no owned JSON tree.
pub fn parse_gateway_event(text: &str) -> Result<GatewayEvent> {
    let frame: Envelope<'_> = serde_json::from_str(text)?;
    decode(&frame)
}

pub(super) fn session_event(text: &str) -> Result<GatewayEvent> {
    let frame: Envelope<'_> = serde_json::from_str(text)?;
    match decode(&frame) {
        Err(error) if frame.t == "INTERACTION" => {
            tracing::warn!(%error, "discarding malformed interaction");
            Ok(GatewayEvent::Ignored)
        }
        result => result,
    }
}

fn decode(frame: &Envelope<'_>) -> Result<GatewayEvent> {
    let text = frame.d.map_or("null", RawValue::get);
    if matches!(frame.t.as_ref(), "INTERACTION" | "READY") && !text.starts_with('{') {
        return Err(crate::Error::InvalidInput("missing gateway payload object"));
    }
    match frame.t.as_ref() {
        "READY" => ready::parse_ready_event(text).map(GatewayEvent::Ready),
        "SERVER_CREATE" => server_lifecycle_event(text, GatewayEvent::ServerCreated),
        "SERVER_UPDATE" => server_lifecycle_event(text, GatewayEvent::ServerUpdated),
        "SERVER_DELETE" => server_lifecycle_event(text, GatewayEvent::ServerDeleted),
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
