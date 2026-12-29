use std::future::Future;
use std::sync::Arc;

use tokio::sync::mpsc;

use super::Router;
use super::workers::InteractionWorkers;
use crate::commands::CommandKind;
use crate::events::GatewayEvent;
use crate::{Client, Error, Gateway, GatewayShard, Result, Scope};

#[cfg(test)]
mod tests;

/// A single gateway shard with bounded interaction workers.
/// Constructing and running a bot never changes the registered command list.
pub struct Bot {
    client: Client,
    gateway: Gateway,
    router: Router,
    events: Option<mpsc::Sender<GatewayEvent>>,
}

impl Bot {
    pub fn new(client: Client, router: Router) -> Self {
        Self {
            gateway: client.gateway(),
            client,
            router,
            events: None,
        }
    }

    /// Use the process bot token without registering commands.
    pub fn from_env(router: Router) -> Result<Self> {
        Ok(Self::new(
            Client::new(crate::BotToken::from_env()?)?,
            router,
        ))
    }

    /// Observe non-interaction events without delaying replies. If the supplied
    /// bounded channel fills, the newest observation is dropped with a warning.
    #[must_use]
    pub fn with_events(mut self, events: mpsc::Sender<GatewayEvent>) -> Self {
        self.events = Some(events);
        self
    }

    #[must_use]
    /// Include server snapshots in observed READY events. No live cache is maintained.
    pub fn with_server_snapshots(mut self) -> Self {
        self.gateway = self.gateway.with_server_snapshots();
        self
    }

    #[must_use]
    pub fn with_shard(mut self, shard: GatewayShard) -> Self {
        self.gateway = self.gateway.with_shard(shard);
        self
    }

    /// Verify identity and READY without registering or replying to anything.
    pub async fn probe(&self) -> Result<()> {
        self.client.probe_identity().await?;
        self.gateway.probe_ready().await
    }

    /// Add one command from this router without replacing others. Select by both
    /// kind and name. A missing route fails before HTTP; creation is not retried.
    pub async fn create_command(&self, kind: CommandKind, name: &str, scope: Scope) -> Result<()> {
        let command = self
            .router
            .commands()
            .iter()
            .find(|command| command.kind() == kind && command.name() == name)
            .ok_or(Error::InvalidInput("command not found in this router"))?;
        let app = self.client.fetch_bot_application().await?;
        self.client.create_command(&app.id, command, &scope).await
    }

    /// Replace every command in the selected scope. Use one deployment job,
    /// not every shard, to perform this operation.
    pub async fn replace_commands(&self, scope: Scope) -> Result<()> {
        let definitions = self.router.commands();
        if definitions.is_empty() {
            return Err(Error::EmptyCatalog);
        }
        let app = self.client.fetch_bot_application().await?;
        self.client
            .replace_commands(&app.id, definitions, &scope)
            .await
    }

    /// Listen until a permanent error or the reconnect limit is reached.
    pub async fn run(self) -> Result<()> {
        self.run_until(std::future::pending()).await
    }

    /// Stop polling the gateway when `shutdown` resolves, then allow a second
    /// for in-flight handlers. Cancellation drops futures; avoid blocking calls.
    pub async fn run_until(self, shutdown: impl Future<Output = ()>) -> Result<()> {
        let workers = InteractionWorkers::new(self.client, Arc::new(self.router));
        let result = tokio::select! {
            biased;
            () = shutdown => Ok(()),
            result = self.gateway.listen(|event| dispatch(&workers, self.events.as_ref(), event)) => result,
        };
        workers.shutdown().await;
        result
    }
}

async fn dispatch(
    workers: &InteractionWorkers,
    events: Option<&mpsc::Sender<GatewayEvent>>,
    event: GatewayEvent,
) {
    if let GatewayEvent::Interaction(event) = event {
        if let Err(error) = workers.submit(event).await {
            tracing::warn!(%error, "dropping an interaction");
        }
    } else if let Some(events) = events
        && let Err(mpsc::error::TrySendError::Full(_)) = events.try_send(event)
    {
        tracing::warn!("event observation queue full");
    }
}
