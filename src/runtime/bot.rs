use std::future::Future;
use std::sync::Arc;

use super::Router;
use super::workers::InteractionWorkers;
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
}

impl Bot {
    pub fn new(client: Client, router: Router) -> Self {
        Self {
            gateway: client.gateway(),
            client,
            router,
        }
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
            result = self.gateway.listen(|event| dispatch(&workers, event)) => result,
        };
        workers.shutdown().await;
        result
    }
}

async fn dispatch(workers: &InteractionWorkers, event: GatewayEvent) {
    if let GatewayEvent::Interaction(event) = event
        && let Err(error) = workers.submit(event).await
    {
        tracing::warn!(%error, "dropping an interaction");
    }
}
