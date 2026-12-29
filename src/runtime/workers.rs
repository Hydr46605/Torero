use std::sync::Arc;

use futures_util::FutureExt;
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinSet;
use tokio::time::{Duration, Instant};

use super::metrics::count;
use super::{Router, RuntimeMetrics};
use crate::client::Client;
use crate::events::InteractionEvent;
use crate::interactions::Reply;

const WORKER_COUNT: usize = 8;
const QUEUE_CAPACITY: usize = 64;
const TOTAL_INTERACTION_BUDGET: Duration = Duration::from_millis(4_500);
const ANSWER_RESERVE: Duration = Duration::from_secs(1);
const HANDLER_BUDGET: Duration = TOTAL_INTERACTION_BUDGET.saturating_sub(ANSWER_RESERVE);
const SHUTDOWN_GRACE: Duration = Duration::from_secs(1);

type SharedReceiver = Arc<Mutex<mpsc::Receiver<InteractionJob>>>;

struct InteractionJob {
    interaction: Box<InteractionEvent>,
    arrived_at: Instant,
}

struct InteractionBudget {
    handler_deadline: Instant,
    answer_deadline: Instant,
}

pub(super) struct WorkerLimits {
    worker_count: usize,
    queue_capacity: usize,
    pub(super) metrics: Option<RuntimeMetrics>,
}

impl WorkerLimits {
    fn new(worker_count: usize, queue_capacity: usize) -> Self {
        Self {
            worker_count,
            queue_capacity,
            metrics: None,
        }
    }

    pub(super) fn configure(&mut self, workers: usize, queue: usize) -> crate::Result<()> {
        if !(1..=64).contains(&workers) || !(1..=1024).contains(&queue) {
            return Err(crate::Error::InvalidInput(
                "worker or queue limit out of range",
            ));
        }
        self.worker_count = workers;
        self.queue_capacity = queue;
        Ok(())
    }
}

impl Default for WorkerLimits {
    fn default() -> Self {
        Self::new(WORKER_COUNT, QUEUE_CAPACITY)
    }
}

pub struct InteractionWorkers {
    sender: mpsc::Sender<InteractionJob>,
    tasks: JoinSet<()>,
    pub(super) metrics: Option<RuntimeMetrics>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SubmissionError {
    #[error("interaction workers are closed")]
    Closed,
    #[error("interaction expired waiting for queue space")]
    Expired,
}

impl InteractionWorkers {
    pub(super) fn with_limits(client: Client, router: Arc<Router>, limits: WorkerLimits) -> Self {
        let (sender, receiver) = mpsc::channel(limits.queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let mut tasks = JoinSet::new();
        for _ in 0..limits.worker_count {
            tasks.spawn(run_worker(
                receiver.clone(),
                client.clone(),
                router.clone(),
                limits.metrics.clone(),
            ));
        }
        Self {
            sender,
            tasks,
            metrics: limits.metrics,
        }
    }

    pub async fn submit(&self, interaction: Box<InteractionEvent>) -> Result<(), SubmissionError> {
        let result = self.enqueue(interaction).await;
        count(self.metrics.as_ref(), |c| {
            if result.is_ok() {
                &c.accepted
            } else {
                &c.rejected
            }
        });
        result
    }

    async fn enqueue(&self, interaction: Box<InteractionEvent>) -> Result<(), SubmissionError> {
        let arrived_at = Instant::now();
        let deadline = arrived_at + HANDLER_BUDGET;
        let slot = tokio::time::timeout_at(deadline, self.sender.reserve())
            .await
            .map_err(|_| SubmissionError::Expired)?
            .map_err(|_| SubmissionError::Closed)?;
        if Instant::now() >= deadline {
            return Err(SubmissionError::Expired);
        }
        slot.send(InteractionJob {
            interaction,
            arrived_at,
        });
        Ok(())
    }

    pub async fn shutdown(self) {
        let Self {
            sender, mut tasks, ..
        } = self;
        drop(sender);
        let draining = drain_workers(&mut tasks);
        if tokio::time::timeout(SHUTDOWN_GRACE, draining)
            .await
            .is_err()
        {
            abort_workers(&mut tasks).await;
        }
    }
}

async fn drain_workers(tasks: &mut JoinSet<()>) {
    while let Some(outcome) = tasks.join_next().await {
        if let Err(error) = outcome {
            tracing::warn!(error = %error, "interaction worker failed");
        }
    }
}

async fn abort_workers(tasks: &mut JoinSet<()>) {
    tracing::warn!("interaction worker shutdown timed out; aborting remaining work");
    tasks.abort_all();
    while let Some(outcome) = tasks.join_next().await {
        if let Err(error) = outcome
            && !error.is_cancelled()
        {
            tracing::warn!(error = %error, "interaction worker failed during abort");
        }
    }
}

async fn run_worker(
    receiver: SharedReceiver,
    client: Client,
    router: Arc<Router>,
    metrics: Option<RuntimeMetrics>,
) {
    while let Some(job) = receive_job(&receiver).await {
        let outcome = std::panic::AssertUnwindSafe(process_interaction_job(
            job,
            &client,
            &router,
            metrics.as_ref(),
        ))
        .catch_unwind()
        .await;
        if outcome.is_err() {
            count(metrics.as_ref(), |c| &c.panics);
            tracing::error!("interaction job panicked; worker continues with the next interaction");
        }
    }
}

async fn receive_job(receiver: &SharedReceiver) -> Option<InteractionJob> {
    let mut receiver = receiver.lock().await;
    receiver.recv().await
}

async fn process_interaction_job(
    job: InteractionJob,
    client: &Client,
    router: &Router,
    metrics: Option<&RuntimeMetrics>,
) {
    let Some(budget) = interaction_budget(job.arrived_at, Instant::now()) else {
        count(metrics, |c| &c.expired);
        tracing::warn!("interaction expired before its handler could start");
        return;
    };
    let interaction: Arc<InteractionEvent> = job.interaction.into();
    let Some(response) = route_within_budget(interaction.clone(), router, &budget, metrics).await
    else {
        return;
    };
    let sent = answer_within_budget(&interaction, client, &response, &budget).await;
    count(
        metrics,
        |c| if sent { &c.answered } else { &c.answer_errors },
    );
}

async fn route_within_budget(
    interaction: Arc<InteractionEvent>,
    router: &Router,
    budget: &InteractionBudget,
    metrics: Option<&RuntimeMetrics>,
) -> Option<Reply> {
    let routing = router.route_shared(interaction);
    match tokio::time::timeout_at(budget.handler_deadline, routing).await {
        Ok(result) if Instant::now() < budget.handler_deadline => match result {
            Ok(reply) => {
                if reply.is_none() {
                    count(metrics, |c| &c.unmatched);
                }
                reply
            }
            Err(_) => {
                count(metrics, |c| &c.handler_errors);
                tracing::warn!("interaction handler failed");
                Some(Reply::private_message("Could not complete this request."))
            }
        },
        Ok(_) | Err(_) => {
            count(metrics, |c| &c.expired);
            tracing::warn!("interaction handler exceeded its deadline");
            None
        }
    }
}

async fn answer_within_budget(
    interaction: &InteractionEvent,
    client: &Client,
    response: &Reply,
    budget: &InteractionBudget,
) -> bool {
    let answering = client.answer_interaction(&interaction.id, &interaction.token, response);
    match tokio::time::timeout_at(budget.answer_deadline, answering).await {
        Ok(Ok(())) => return true,
        Ok(Err(error)) => tracing::warn!(
            error = %error,
            "could not answer the interaction"
        ),
        Err(_) => tracing::warn!("interaction answer exceeded its deadline"),
    }
    false
}

fn interaction_budget(arrived_at: Instant, now: Instant) -> Option<InteractionBudget> {
    let handler_deadline = arrived_at + HANDLER_BUDGET;
    if now >= handler_deadline {
        return None;
    }
    Some(InteractionBudget {
        handler_deadline,
        answer_deadline: arrived_at + TOTAL_INTERACTION_BUDGET,
    })
}

#[cfg(test)]
mod tests;
