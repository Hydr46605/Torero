//! Async, unofficial Rust SDK for Matador bots.
//!
//! Use [`Client`] for HTTP calls and [`Gateway`] for streamed events.
//! The default `runtime` feature adds command routing and managed reply deadlines.
//! Disable default features to drive the two transports yourself.
//!
//! This library does not set a tracing subscriber, load `.env` or register commands
//! on startup. The application chooses what to publish and when to stop.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

pub mod client;
pub mod commands;
pub mod components;
mod error;
pub mod events;
pub mod gateway;
mod gateway_shard;
mod gateway_state;
pub mod ids;
pub mod interactions;
pub mod messages;
mod origin;
pub mod profile;
mod rate_limit;
pub mod resources;
mod response;
#[cfg(feature = "runtime")]
pub mod runtime;
mod token;

pub use client::Client;
pub use commands::{Command, Scope};
pub use error::{Error, Result};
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

/// Common types for writing a bot. No executor or macros are imported.
pub mod prelude {
    pub use crate::commands::{CommandKind, CommandOption, CommandOptionKind, PermissionMask};
    pub use crate::components::{
        Button, ButtonColor, Card, ComponentId, Form, FormField, Menu, MenuChoice,
    };
    pub use crate::events::{GatewayEvent, InteractionKind};
    pub use crate::ids::{MatadorId, ServerId};
    pub use crate::messages::{Message, MessagePage, MessagePayload};
    pub use crate::profile::{Avatar, ProfilePatch};
    #[cfg(feature = "runtime")]
    pub use crate::{Bot, Context, Router};
    pub use crate::{
        BotToken, Client, Command, Error, Gateway, GatewayShard, Reply, Result, Scope,
    };
}
