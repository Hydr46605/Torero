use serde::Deserialize;

use super::options::InteractionOptions;
use crate::ids::{MatadorId, ServerId};
use crate::interactions::InteractionToken;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "InteractionWire")]
pub struct InteractionEvent {
    pub id: MatadorId,
    pub token: InteractionToken,
    #[serde(default)]
    pub kind: Option<InteractionKind>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub options: InteractionOptions,
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub context: InteractionContextIds,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InteractionContextIds {
    pub channel_id: Option<MatadorId>,
    pub server_id: Option<ServerId>,
    pub person_id: Option<MatadorId>,
    pub message_id: Option<MatadorId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InteractionKind {
    Chat,
    Message,
    Person,
    Button,
    Menu,
    Form,
    Suggest,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize)]
struct InteractionWire {
    id: MatadorId,
    token: InteractionToken,
    #[serde(default)]
    kind: Option<InteractionKind>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    options: InteractionOptions,
    #[serde(default)]
    values: Vec<String>,
    #[serde(flatten)]
    context: ContextWire,
}

impl From<InteractionWire> for InteractionEvent {
    fn from(wire: InteractionWire) -> Self {
        Self {
            id: wire.id,
            token: wire.token,
            kind: wire.kind,
            name: wire.name,
            options: wire.options,
            values: wire.values,
            context: InteractionContextIds::from(wire.context),
        }
    }
}

#[derive(Default, Deserialize)]
struct ContextWire {
    channel_id: Option<serde_json::Value>,
    channel: Option<serde_json::Value>,
    server_id: Option<serde_json::Value>,
    server: Option<serde_json::Value>,
    person_id: Option<serde_json::Value>,
    person: Option<serde_json::Value>,
    user_id: Option<serde_json::Value>,
    user: Option<serde_json::Value>,
    message_id: Option<serde_json::Value>,
    message: Option<serde_json::Value>,
}

impl From<ContextWire> for InteractionContextIds {
    fn from(wire: ContextWire) -> Self {
        Self {
            channel_id: consistent_id([wire.channel_id, wire.channel]),
            server_id: consistent_id([wire.server_id, wire.server]).map(ServerId::from_matador_id),
            person_id: consistent_id([wire.person_id, wire.person, wire.user_id, wire.user]),
            message_id: consistent_id([wire.message_id, wire.message]),
        }
    }
}

// Never authorize a privileged action by picking the first of conflicting identities.
fn consistent_id<const N: usize>(sources: [Option<serde_json::Value>; N]) -> Option<MatadorId> {
    let mut values = sources.iter().flatten().map(id_from_context_value);
    let first = values.next()??;
    values
        .all(|id| id.as_ref() == Some(&first))
        .then_some(first)
}

fn id_from_context_value(value: &serde_json::Value) -> Option<MatadorId> {
    match value {
        serde_json::Value::String(id) => MatadorId::parse(id).ok(),
        serde_json::Value::Object(fields) => fields
            .get("id")
            .and_then(serde_json::Value::as_str)
            .and_then(|id| MatadorId::parse(id).ok()),
        _ => None,
    }
}
