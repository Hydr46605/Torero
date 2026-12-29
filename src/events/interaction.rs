use std::fmt;

use serde::{Deserialize, Deserializer};

use super::options::InteractionOptions;
use crate::ids::{MatadorId, ServerId};
use crate::interactions::InteractionToken;

#[derive(Clone, PartialEq, Deserialize)]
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

impl fmt::Debug for InteractionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InteractionEvent")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("option_count", &self.options.len())
            .field("selection_count", &self.values.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InteractionContextIds {
    /// Literal top-level mask sent on this event. Never synthesized from roles.
    #[cfg(feature = "interaction-permissions")]
    pub permissions: Option<crate::commands::PermissionMask>,
    pub channel_id: Option<MatadorId>,
    pub server_id: Option<ServerId>,
    pub person_id: Option<MatadorId>,
    pub message_id: Option<MatadorId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InteractionKind {
    #[serde(alias = "command")]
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
    #[cfg(feature = "interaction-permissions")]
    #[serde(default, deserialize_with = "interaction_permissions")]
    permissions: Option<crate::commands::PermissionMask>,
    id: MatadorId,
    token: InteractionToken,
    #[serde(default)]
    kind: Option<InteractionKind>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    options: InteractionOptions,
    #[serde(default, deserialize_with = "selections")]
    values: Vec<String>,
    channel_id: Option<Identity>,
    channel: Option<Identity>,
    server_id: Option<Identity>,
    server: Option<Identity>,
    person_id: Option<Identity>,
    person: Option<Identity>,
    user_id: Option<Identity>,
    user: Option<Identity>,
    message_id: Option<Identity>,
    message: Option<Identity>,
}

#[cfg(feature = "interaction-permissions")]
fn interaction_permissions<'de, D: Deserializer<'de>>(
    decoder: D,
) -> Result<Option<crate::commands::PermissionMask>, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
    Ok(serde_json::from_str(raw.get()).ok())
}

fn selections<'de, D: Deserializer<'de>>(decoder: D) -> Result<Vec<String>, D::Error> {
    struct Selections;

    impl<'de> serde::de::Visitor<'de> for Selections {
        type Value = Vec<String>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a bounded list of menu selections")
        }

        fn visit_seq<S: serde::de::SeqAccess<'de>>(
            self,
            mut seq: S,
        ) -> Result<Self::Value, S::Error> {
            let mut values = Vec::new();
            while let Some(value) = seq.next_element()? {
                if values.len() == super::MAX_INTERACTION_ITEMS {
                    return Err(serde::de::Error::custom("too many menu selections"));
                }
                values.push(value);
            }
            Ok(values)
        }
    }
    decoder.deserialize_seq(Selections)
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
            context: InteractionContextIds {
                #[cfg(feature = "interaction-permissions")]
                permissions: wire.permissions,
                channel_id: consistent_id([wire.channel_id, wire.channel]),
                server_id: consistent_id([wire.server_id, wire.server])
                    .map(ServerId::from_matador_id),
                person_id: consistent_id([wire.person_id, wire.person, wire.user_id, wire.user]),
                message_id: consistent_id([wire.message_id, wire.message]),
            },
        }
    }
}

// Never authorize a privileged action by picking the first of conflicting identities.
fn consistent_id<const N: usize>(sources: [Option<Identity>; N]) -> Option<MatadorId> {
    let mut values = sources.into_iter().flatten().map(|value| value.0);
    let first = values.next()??;
    values
        .all(|id| id.as_ref() == Some(&first))
        .then_some(first)
}

// A malformed source invalidates the identity, not the rest of the interaction.
struct Identity(Option<MatadorId>);

impl<'de> Deserialize<'de> for Identity {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(IdentityVisitor { nested: false })
    }
}

struct IdentityVisitor {
    nested: bool,
}

impl<'de> serde::de::DeserializeSeed<'de> for IdentityVisitor {
    type Value = Identity;

    fn deserialize<D: Deserializer<'de>>(self, decoder: D) -> Result<Identity, D::Error> {
        decoder.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for IdentityVisitor {
    type Value = Identity;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a decimal ID or an object containing id")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Identity, E> {
        Ok(Identity(MatadorId::parse(text).ok()))
    }

    fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<Identity, M::Error> {
        let mut seen = false;
        let mut id = None;
        while let Some(key) = map.next_key::<IdentityField>()? {
            if !self.nested && matches!(key, IdentityField::Id) {
                let item = map.next_value_seed(IdentityVisitor { nested: true })?;
                id = if seen { None } else { item.0 };
                seen = true;
            } else {
                map.next_value::<serde::de::IgnoredAny>()?;
            }
        }
        Ok(Identity(id))
    }

    fn visit_seq<S: serde::de::SeqAccess<'de>>(self, mut seq: S) -> Result<Identity, S::Error> {
        while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
        Ok(Identity(None))
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Identity, E> {
        Ok(Identity(None))
    }
    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Identity, E> {
        Ok(Identity(None))
    }
    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Identity, E> {
        Ok(Identity(None))
    }
    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Identity, E> {
        Ok(Identity(None))
    }
    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Identity, E> {
        Ok(Identity(None))
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum IdentityField {
    Id,
    #[serde(other)]
    Other,
}
