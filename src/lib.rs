//! # Torero
//!
//! Build [Matador](https://matador.chat) bots with Tokio. This is a community
//! library, not an official Matador SDK.
//!
//! Use [`Client`] for HTTP calls and [`Gateway`] for streamed events.
//! The default `runtime` feature adds command routing and managed reply deadlines.
//! Disable default features to drive the two transports yourself.
//!
//! This library does not set a tracing subscriber, load `.env` or register commands
//! on startup. The application chooses what to publish and when to stop.
//!
//! ## Pick an entry point
//!
//! - [Commands](commands), [components] and [interactions] describe the wire payloads.
//! - [`Client::server`], [`Client::channel`] and [`Client::thread`] scope requests by ID.
//! - [`Client::home`] reads a feed page or a post without marking activity seen.
//! - [`ServerCache::interaction_roles`] compares observed caller and bot roles.
//!   It never grants permission to act. [`ServerCache::usage`] reports retained entries.
//! - [`events::parse_gateway_event`] decodes a frame without I/O. Use [`Gateway::listen`]
//!   to receive events in order after `READY`.
//! - [`Client::voice`] handles call signaling. Enable the `voice` feature for
//!   direct UDP playback of local Ogg Opus clips and playlists.
//!
//! Use a bot credential from the developer portal. Never log raw frames, request
//! URLs or SDP. Missing permissions and absent message content are not retriable.
//!
//! ## First command
//!
//! With the default `runtime` feature, use `Bot::create_command` once on a
//! test server. On subsequent starts, just listen. The
//! [getting started guide](https://github.com/Hydr46605/Torero/blob/main/docs/getting-started.md)
//! includes a token-free preview and a connection check.
//!
//! ## Feature flags
//!
//! | Feature | Default | Adds |
//! | --- | --- | --- |
//! | `runtime` | yes | `Bot`, `Router`, `Context`, bounded workers and optional `RuntimeMetrics` |
//! | `voice` | no | `OpusClip` and send-only WebRTC playback |
//!
//! Both transports, including call signaling, work without either feature.
//! Tokio networking and timers are required for I/O in every configuration.
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

/// HTTP client and borrowed resource scopes. Clones share the transport.
pub mod client;
/// Command definitions, registration scopes and decimal permission masks.
pub mod commands;
/// Matador cards, links, buttons, menus and forms.
pub mod components;
mod error;
/// Gateway projections and normalized interaction data.
pub mod events;
/// WebSocket transport with bounded handshake, frame sizes and reconnection.
pub mod gateway;
mod gateway_shard;
mod gateway_state;
/// Validated decimal IDs that preserve their string representation.
pub mod ids;
/// Initial replies, deferred responses and redacted interaction credentials.
pub mod interactions;
/// Channel messages, replies, polls and channel-bound attachments.
pub mod messages;
mod origin;
pub mod profile;
mod rate_limit;
pub mod resources;
mod response;
#[cfg(feature = "runtime")]
pub mod runtime;
mod token;
pub mod voice;

pub use client::Client;
pub use commands::{Command, Scope};
pub use error::{Error, Result};
pub use events::{CacheStatus, ServerCache};
pub use gateway::Gateway;
pub use gateway_shard::GatewayShard;
pub use interactions::Reply;
pub use reqwest::Url;
#[cfg(feature = "runtime")]
pub use runtime::{Bot, Context, Router};
pub use token::BotToken;

#[cfg(all(doctest, feature = "runtime"))]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../docs/recipes.md")]
struct Readme;

#[cfg(all(doctest, feature = "voice"))]
#[doc = include_str!("../docs/voice.md")]
struct VoiceGuide;

/// Common types for writing a bot. No executor or macros are imported.
pub mod prelude {
    pub use crate::commands::{CommandKind, CommandOption, CommandOptionKind, PermissionMask};
    pub use crate::components::{
        Button, ButtonColor, Card, ComponentId, Form, FormField, Menu, MenuChoice,
    };
    pub use crate::events::{GatewayEvent, InteractionKind};
    pub use crate::ids::{MatadorId, ServerId};
    pub use crate::messages::{Message, MessagePage, MessagePayload, Poll};
    pub use crate::profile::{Avatar, ProfilePatch};
    #[cfg(feature = "runtime")]
    pub use crate::{Bot, Context, Router};
    pub use crate::{
        BotToken, CacheStatus, Client, Command, Error, Gateway, GatewayShard, Reply, Result, Scope,
        ServerCache,
    };
}
