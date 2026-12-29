use std::future::Future;
use std::sync::Arc;

use tokio::sync::mpsc;

use super::metrics::count;
use super::workers::{InteractionWorkers, WorkerLimits};
use super::{Router, RuntimeMetrics};
use crate::commands::CommandKind;
use crate::events::{GatewayEvent, ServerCache};
use crate::{Client, Error, Gateway, GatewayShard, Result, Scope};

#[cfg(test)]
mod tests;

/// A single gateway shard with bounded interaction workers.
/// Constructing and running a bot never changes the registered command list.
pub struct Bot {
    client: Client,
    gateway: Gateway,
    router: Router,
    events: Option<Observer>,
    limits: WorkerLimits,
}

struct Observer {
    sender: mpsc::Sender<GatewayEvent>,
    required: bool,
}

impl Bot {
    pub fn new(client: Client, router: Router) -> Self {
        Self {
            gateway: client.gateway(),
            client,
            router,
            events: None,
            limits: WorkerLimits::default(),
        }
    }

    /// Use the process bot token without registering commands.
    pub fn from_env(router: Router) -> Result<Self> {
        Ok(Self::new(
            Client::new(crate::BotToken::from_env()?)?,
            router,
        ))
    }

    /// Collect counters only. No IDs, payloads or handler names are retained.
    #[must_use]
    pub fn with_metrics(mut self, metrics: RuntimeMetrics) -> Self {
        self.limits.metrics = Some(metrics);
        self
    }

    /// Configure 1..=64 workers and 1..=1024 pending jobs per shard (defaults: 8, 64).
    /// Queue time still consumes the handler budget. Prefer small queues for slow work.
    pub fn with_worker_limits(mut self, workers: usize, queue: usize) -> Result<Self> {
        self.limits.configure(workers, queue)?;
        Ok(self)
    }

    /// Observe non-interaction events without delaying replies. If the supplied
    /// bounded channel fills, the newest observation is dropped with a warning.
    #[must_use]
    pub fn with_events(mut self, events: mpsc::Sender<GatewayEvent>) -> Self {
        self.events = Some(Observer {
            sender: events,
            required: false,
        });
        self
    }

    /// Stop on the first failed observation instead of silently losing state.
    /// The rejected event is not replayed. Rebuild state before restarting.
    /// Replaces any previous observer configured with `with_events`.
    #[must_use]
    pub fn with_required_events(mut self, events: mpsc::Sender<GatewayEvent>) -> Self {
        self.events = Some(Observer {
            sender: events,
            required: true,
        });
        self
    }

    /// Filter observer delivery independently of server cache updates.
    /// READY and interactions cannot be filtered.
    #[must_use]
    pub fn with_activity_filter(mut self, accept: fn(&str) -> bool) -> Self {
        self.gateway = self.gateway.with_activity_filter(accept);
        self
    }

    /// Maintain per-shard server data even without an observer. Clone the handle for handlers.
    /// This setting is independent of the snapshot included in observed READY events.
    #[must_use]
    pub fn with_server_cache(mut self, cache: ServerCache) -> Self {
        self.gateway = self.gateway.with_server_cache(cache);
        self
    }

    /// Include point-in-time snapshots in observed READY events.
    #[must_use]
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
        let workers =
            InteractionWorkers::with_limits(self.client, Arc::new(self.router), self.limits);
        let gateway = if self.events.is_some() {
            self.gateway
        } else {
            self.gateway.with_activity_filter(|_| false)
        };
        let result = tokio::select! {
            biased;
            () = shutdown => Ok(()),
            result = gateway.listen_checked(|event| dispatch(&workers, self.events.as_ref(), event)) => result,
        };
        workers.shutdown().await;
        result
    }
}

async fn dispatch(
    workers: &InteractionWorkers,
    events: Option<&Observer>,
    event: GatewayEvent,
) -> Result<()> {
    if let GatewayEvent::Interaction(event) = event {
        if let Err(error) = workers.submit(event).await {
            tracing::warn!(%error, "dropping an interaction");
        }
    } else if let Some(observer) = events {
        match observer.sender.try_send(event) {
            Err(mpsc::error::TrySendError::Full(_)) => {
                count(workers.metrics.as_ref(), |c| &c.observer_full);
                if observer.required {
                    return Err(Error::EventQueueFull);
                }
                tracing::warn!("event observation queue full")
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                count(workers.metrics.as_ref(), |c| &c.observer_closed);
                if observer.required {
                    return Err(Error::EventReceiverClosed);
                }
            }
            Ok(()) => {}
        }
    }
    Ok(())
}
