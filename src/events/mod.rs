mod interaction;
mod options;
mod ready;
mod server_lifecycle;

pub use interaction::{InteractionContextIds, InteractionEvent, InteractionKind};
pub use options::{InteractionOptionValue, InteractionOptions};
pub use ready::ReadyEvent;

use serde::Deserialize;

use crate::error::Result;
use crate::ids::ServerId;
use crate::messages::Message;

#[derive(Clone, Debug, PartialEq)]
pub enum GatewayEvent {
    Ready(ReadyEvent),
    MessageCreated(Message),
    MessageUpdated(Message),
    ServerCreated(ServerId),
    ServerDeleted(ServerId),
    Interaction(Box<InteractionEvent>),
    Ignored,
}

#[derive(Deserialize)]
struct GatewayEventType {
    #[serde(rename = "t")]
    event_type: String,
}

#[derive(Deserialize)]
struct InteractionEnvelope {
    #[serde(rename = "d")]
    payload: InteractionEvent,
}

#[derive(Deserialize)]
struct MessageEnvelope {
    d: Message,
}

pub fn parse_gateway_event(text: &str) -> Result<GatewayEvent> {
    let event_type: GatewayEventType = serde_json::from_str(text)?;
    decode_event(&event_type.event_type, text)
}

pub(super) fn session_event(text: &str) -> Result<GatewayEvent> {
    let event_type: GatewayEventType = serde_json::from_str(text)?;
    match decode_event(&event_type.event_type, text) {
        Err(error) if event_type.event_type == "INTERACTION" => {
            tracing::warn!(%error, "discarding malformed interaction");
            Ok(GatewayEvent::Ignored)
        }
        result => result,
    }
}

fn decode_event(event_type: &str, text: &str) -> Result<GatewayEvent> {
    match event_type {
        "READY" => ready::parse_ready_event(text).map(GatewayEvent::Ready),
        "SERVER_CREATE" => server_lifecycle_event(text, GatewayEvent::ServerCreated),
        "SERVER_DELETE" => server_lifecycle_event(text, GatewayEvent::ServerDeleted),
        "INTERACTION" => parse_interaction_event(text),
        "MESSAGE_CREATE" | "MESSAGE_UPDATE" => {
            // A partial update without both ids cannot be acted on safely.
            let Ok(payload) = serde_json::from_str::<MessageEnvelope>(text) else {
                return Ok(GatewayEvent::Ignored);
            };
            Ok(if event_type == "MESSAGE_CREATE" {
                GatewayEvent::MessageCreated(payload.d)
            } else {
                GatewayEvent::MessageUpdated(payload.d)
            })
        }
        _ => Ok(GatewayEvent::Ignored),
    }
}

fn server_lifecycle_event(
    text: &str,
    event_for: impl FnOnce(ServerId) -> GatewayEvent,
) -> Result<GatewayEvent> {
    let server_id = server_lifecycle::parse_server_lifecycle_id(text)?;
    Ok(server_id.map_or(GatewayEvent::Ignored, event_for))
}

fn parse_interaction_event(text: &str) -> Result<GatewayEvent> {
    let envelope: InteractionEnvelope = serde_json::from_str(text)?;
    Ok(GatewayEvent::Interaction(Box::new(envelope.payload)))
}
