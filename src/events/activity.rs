use serde::Deserialize;

use super::{GatewayEvent, optional};
use crate::ids::{MatadorId, ServerId};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct MessageKey {
    pub channel_id: MatadorId,
    #[serde(alias = "id")]
    pub message_id: MatadorId,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct ReactionEvent {
    pub channel_id: MatadorId,
    pub message_id: MatadorId,
    pub user_id: MatadorId,
    pub emoji: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct ChannelEvent {
    pub server_id: ServerId,
    pub id: MatadorId,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct TypingEvent {
    pub channel_id: MatadorId,
    pub user_id: MatadorId,
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MemberEvent {
    pub server_id: ServerId,
    pub user_id: MatadorId,
    /// Username reported by the event or previously observed in this server.
    pub username: Option<String>,
}

impl std::fmt::Debug for MemberEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemberEvent")
            .field("server_id", &self.server_id)
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VoiceEvent {
    State {
        channel_id: MatadorId,
        user_id: MatadorId,
    },
    End {
        channel_id: MatadorId,
        user_id: MatadorId,
    },
    /// A null destination means a moderator disconnected this bot.
    Move { channel_id: Option<MatadorId> },
}

#[derive(Deserialize)]
struct Identity {
    id: MatadorId,
}

#[derive(Deserialize)]
struct MemberUser {
    id: MatadorId,
    username: Option<Box<serde_json::value::RawValue>>,
}

#[derive(Deserialize)]
struct Member {
    user: MemberUser,
    server_id: Option<ServerId>,
    user_id: Option<MatadorId>,
}

#[derive(Deserialize)]
struct MemberWire {
    server_id: ServerId,
    member: Option<Member>,
    user_id: Option<MatadorId>,
}

fn member(text: &str, wrap: fn(MemberEvent) -> GatewayEvent) -> GatewayEvent {
    optional(text, |wire: MemberWire| {
        let username = if let Some(member) = &wire.member {
            if member
                .server_id
                .as_ref()
                .is_some_and(|s| s != &wire.server_id)
                || member
                    .user_id
                    .as_ref()
                    .is_some_and(|id| id != &member.user.id)
            {
                return GatewayEvent::Ignored;
            }
            member
                .user
                .username
                .as_deref()
                .and_then(super::snapshot::display_name)
        } else {
            None
        };
        let user_id = match (wire.user_id, wire.member.map(|m| m.user.id)) {
            (Some(id), None) | (None, Some(id)) => id,
            (Some(id), Some(nested)) if id == nested => id,
            _ => return GatewayEvent::Ignored,
        };
        wrap(MemberEvent {
            server_id: wire.server_id,
            user_id,
            username,
        })
    })
}

#[derive(Deserialize)]
struct Move {
    #[serde(deserialize_with = "Option::deserialize")]
    channel_id: Option<MatadorId>,
}

#[derive(Deserialize)]
struct Participant {
    channel_id: MatadorId,
    user_id: MatadorId,
}

fn voice(kind: &str, text: &str) -> GatewayEvent {
    if kind == "VOICE_MOVE" {
        return optional(text, |Move { channel_id }| {
            GatewayEvent::Voice(VoiceEvent::Move { channel_id })
        });
    }
    optional(
        text,
        |Participant {
             channel_id,
             user_id,
         }| {
            GatewayEvent::Voice(if kind == "VOICE_END" {
                VoiceEvent::End {
                    channel_id,
                    user_id,
                }
            } else {
                VoiceEvent::State {
                    channel_id,
                    user_id,
                }
            })
        },
    )
}

// One dispatch table keeps the accepted wire names and their projections together.
pub(super) fn decode(kind: &str, text: &str) -> GatewayEvent {
    use GatewayEvent as G;
    match kind {
        "MESSAGE_DELETE" => optional(text, G::MessageDeleted),
        "REACTION_ADD" => optional(text, G::ReactionAdded),
        "REACTION_REMOVE" => optional(text, G::ReactionRemoved),
        "MEMBER_JOIN" => member(text, G::MemberJoined),
        "MEMBER_UPDATE" => member(text, G::MemberUpdated),
        "MEMBER_LEAVE" => member(text, G::MemberLeft),
        "CHANNEL_CREATE" => optional(text, G::ChannelCreated),
        "CHANNEL_DELETE" => optional(text, G::ChannelDeleted),
        "DM_CREATE" => optional(text, |Identity { id }| G::DmCreated(id)),
        "DM_DELETE" => optional(text, |Identity { id }| G::DmDeleted(id)),
        "USER_UPDATE" => optional(text, |Identity { id }| G::UserUpdated(id)),
        "ME_UPDATE" => optional(text, |Identity { id }| G::ProfileUpdated(id)),
        "TYPING_START" => optional(text, G::TypingStarted),
        "VOICE" | "VOICE_END" | "VOICE_MOVE" => voice(kind, text),
        _ => G::Ignored,
    }
}
