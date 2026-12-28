use std::sync::Arc;

use futures_util::FutureExt;
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinSet;
use tokio::time::{Duration, Instant};

use super::Router;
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

struct WorkerLimits {
    worker_count: usize,
    queue_capacity: usize,
}

impl WorkerLimits {
    fn new(worker_count: usize, queue_capacity: usize) -> Self {
        Self {
            worker_count,
            queue_capacity,
        }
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
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SubmissionError {
    #[error("interaction workers are closed")]
    Closed,
    #[error("interaction expired waiting for queue space")]
    Expired,
}

impl InteractionWorkers {
    pub fn new(client: Client, router: Arc<Router>) -> Self {
        Self::with_limits(client, router, WorkerLimits::default())
    }

    fn with_limits(client: Client, router: Arc<Router>, limits: WorkerLimits) -> Self {
        let (sender, receiver) = mpsc::channel(limits.queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let mut tasks = JoinSet::new();
        for _ in 0..limits.worker_count {
            tasks.spawn(run_worker(receiver.clone(), client.clone(), router.clone()));
        }
        Self { sender, tasks }
    }

    pub async fn submit(&self, interaction: Box<InteractionEvent>) -> Result<(), SubmissionError> {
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
        let Self { sender, mut tasks } = self;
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

async fn run_worker(receiver: SharedReceiver, client: Client, router: Arc<Router>) {
    while let Some(job) = receive_job(&receiver).await {
        process_job_isolated(job, &client, &router).await;
    }
}

async fn receive_job(receiver: &SharedReceiver) -> Option<InteractionJob> {
    let mut receiver = receiver.lock().await;
    receiver.recv().await
}

async fn process_job_isolated(job: InteractionJob, client: &Client, router: &Router) {
    let outcome = std::panic::AssertUnwindSafe(process_interaction_job(job, client, router))
        .catch_unwind()
        .await;
    if outcome.is_err() {
        tracing::error!("interaction job panicked; worker continues with the next interaction");
    }
}

async fn process_interaction_job(job: InteractionJob, client: &Client, router: &Router) {
    let Some(budget) = interaction_budget(job.arrived_at, Instant::now()) else {
        tracing::warn!("interaction expired before its handler could start");
        return;
    };
    let interaction: Arc<InteractionEvent> = job.interaction.into();
    let Some(response) = route_within_budget(interaction.clone(), router, &budget).await else {
        return;
    };
    answer_within_budget(&interaction, client, &response, &budget).await;
}

async fn route_within_budget(
    interaction: Arc<InteractionEvent>,
    router: &Router,
    budget: &InteractionBudget,
) -> Option<Reply> {
    let routing = router.route_shared(interaction);
    match tokio::time::timeout_at(budget.handler_deadline, routing).await {
        Ok(result) if Instant::now() < budget.handler_deadline => match result {
            Ok(reply) => reply,
            Err(_) => {
                tracing::warn!("interaction handler failed");
                Some(Reply::private_message("Could not complete this request."))
            }
        },
        Ok(_) | Err(_) => {
            tracing::warn!("interaction handler exceeded its deadline");
            None
        }
    }
}

// 4 parameters: interaction identity, transport, payload, and deadline are independent parts of one answer attempt.
async fn answer_within_budget(
    interaction: &InteractionEvent,
    client: &Client,
    response: &Reply,
    budget: &InteractionBudget,
) {
    let answering = client.answer_interaction(&interaction.id, &interaction.token, response);
    match tokio::time::timeout_at(budget.answer_deadline, answering).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(
            error = %error,
            "could not answer the interaction"
        ),
        Err(_) => tracing::warn!("interaction answer exceeded its deadline"),
    }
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
