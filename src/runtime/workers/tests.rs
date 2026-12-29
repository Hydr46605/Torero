use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, atomic::AtomicBool};

use futures_util::FutureExt;
use tokio::sync::Semaphore;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::ids::MatadorId;
use crate::interactions::{InteractionToken, Reply};
use crate::token::BotToken;
use reqwest::Url;

#[tokio::test]
async fn burst_exceeding_queue_capacity_delivers_each_answer_once() {
    let http = MockServer::start().await;
    const COUNT: usize = 256;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(204))
        .expect(COUNT as u64)
        .mount(&http)
        .await;
    let mut router = Router::new();
    router
        .chat("ping", "Check", |ctx| async move {
            Ok(Reply::private_message(ctx.interaction_id().as_str()))
        })
        .unwrap();
    let workers = InteractionWorkers::with_limits(
        test_client(&http),
        Arc::new(router),
        WorkerLimits::default(),
    );
    for id in 1..=COUNT {
        let mut event = interaction("ping");
        event.id = MatadorId::parse(&id.to_string()).unwrap();
        workers.submit(event).await.unwrap();
    }
    workers.shutdown().await;
    let requests = http.received_requests().await.unwrap();
    let mut ids = std::collections::HashSet::new();
    for request in requests {
        let body: serde_json::Value = request.body_json().unwrap();
        let id = body["content"].as_str().unwrap();
        assert_eq!(
            request.url.path(),
            format!("/api/v1/interactions/{id}/interaction-token")
        );
        assert!(ids.insert(id.to_owned()));
    }
    assert_eq!(ids.len(), COUNT);
}

#[tokio::test]
// 32 lines: one concurrency scenario needs explicit worker arrangement, blocking, release order, and shutdown.
async fn worker_count_bounds_concurrent_handlers() {
    let server = MockServer::start().await;
    mount_answer_success(&server).await;
    let gate = Arc::new(Semaphore::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let max_active = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(AtomicUsize::new(0));
    let router = Arc::new(gated_router(
        gate.clone(),
        active.clone(),
        max_active.clone(),
        started.clone(),
    ));
    let workers =
        InteractionWorkers::with_limits(test_client(&server), router, WorkerLimits::new(2, 4));
    for _ in 0..3 {
        workers.submit(interaction("hold")).await.unwrap();
    }
    wait_for_count(&started, 2).await;
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert_eq!(started.load(Ordering::SeqCst), 2);
    assert_eq!(active.load(Ordering::SeqCst), 2);

    gate.add_permits(1);
    wait_for_count(&started, 3).await;
    gate.add_permits(10);
    workers.shutdown().await;

    assert_eq!(max_active.load(Ordering::SeqCst), 2);
}

#[tokio::test]
// 29 lines: queue capacity is meaningful only with an occupied worker, a filled slot, and a pending third submission.
async fn full_queues_backpressure_the_gateway_submission_path() {
    let server = MockServer::start().await;
    mount_answer_success(&server).await;
    let gate = Arc::new(Semaphore::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let max_active = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(AtomicUsize::new(0));
    let router = Arc::new(gated_router(
        gate.clone(),
        active.clone(),
        max_active,
        started,
    ));
    let workers =
        InteractionWorkers::with_limits(test_client(&server), router, WorkerLimits::new(1, 1));
    workers.submit(interaction("hold")).await.unwrap();
    wait_for_count(&active, 1).await;
    workers.submit(interaction("hold")).await.unwrap();

    assert!(
        workers
            .submit(interaction("third"))
            .now_or_never()
            .is_none()
    );

    gate.add_permits(10);
    workers.shutdown().await;
}

#[tokio::test]
// 29 lines: panic isolation requires a failing job followed by an observable healthy job in one owned worker.
async fn panicking_handlers_do_not_kill_their_worker() {
    let server = MockServer::start().await;
    mount_answer_success(&server).await;
    let quick_finished = Arc::new(AtomicBool::new(false));
    let mut router = Router::new();
    router
        .command(crate::Command::chat("panic", "Worker fixture"), |_| async {
            panic!("deliberate test panic")
        })
        .unwrap();
    router
        .command(crate::Command::chat("quick", "Worker fixture"), {
            let quick_finished = quick_finished.clone();
            move |_| {
                let quick_finished = quick_finished.clone();
                async move {
                    quick_finished.store(true, Ordering::SeqCst);
                    Ok(Reply::public_message("quick"))
                }
            }
        })
        .unwrap();
    let workers = InteractionWorkers::with_limits(
        test_client(&server),
        Arc::new(router),
        WorkerLimits::new(1, 2),
    );

    workers.submit(interaction("panic")).await.unwrap();
    workers.submit(interaction("quick")).await.unwrap();
    wait_for_flag(&quick_finished).await;
    workers.shutdown().await;

    assert!(quick_finished.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
// 41 lines: deadline behavior needs distinct blocked and quick handlers plus controlled time advancement.
async fn expired_handlers_are_cancelled_and_workers_continue() {
    let server = MockServer::start().await;
    mount_answer_success(&server).await;
    let block_started = Arc::new(AtomicBool::new(false));
    let quick_finished = Arc::new(AtomicBool::new(false));
    let mut router = Router::new();
    router
        .command(crate::Command::chat("block", "Worker fixture"), {
            let block_started = block_started.clone();
            move |_| {
                let block_started = block_started.clone();
                async move {
                    block_started.store(true, Ordering::SeqCst);
                    std::future::pending::<crate::Result<Reply>>().await
                }
            }
        })
        .unwrap();
    router
        .command(crate::Command::chat("quick", "Worker fixture"), {
            let quick_finished = quick_finished.clone();
            move |_| {
                let quick_finished = quick_finished.clone();
                async move {
                    quick_finished.store(true, Ordering::SeqCst);
                    Ok(Reply::public_message("quick"))
                }
            }
        })
        .unwrap();
    let workers = InteractionWorkers::with_limits(
        test_client(&server),
        Arc::new(router),
        WorkerLimits::new(1, 2),
    );
    workers.submit(interaction("block")).await.unwrap();
    wait_for_flag(&block_started).await;

    tokio::time::advance(Duration::from_millis(3_501)).await;
    workers.submit(interaction("quick")).await.unwrap();
    wait_for_flag(&quick_finished).await;
    workers.shutdown().await;

    assert!(quick_finished.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
// 31 lines: shutdown abortion needs a hanging handler, owned shutdown task, and controlled grace-period expiry.
async fn shutdown_aborts_handlers_that_do_not_stop_inside_the_grace_period() {
    let server = MockServer::start().await;
    let block_started = Arc::new(AtomicBool::new(false));
    let mut router = Router::new();
    router
        .command(crate::Command::chat("block", "Worker fixture"), {
            let block_started = block_started.clone();
            move |_| {
                let block_started = block_started.clone();
                async move {
                    block_started.store(true, Ordering::SeqCst);
                    std::future::pending::<crate::Result<Reply>>().await
                }
            }
        })
        .unwrap();
    let workers = InteractionWorkers::with_limits(
        test_client(&server),
        Arc::new(router),
        WorkerLimits::new(1, 1),
    );
    workers.submit(interaction("block")).await.unwrap();
    wait_for_flag(&block_started).await;

    let shutdown = tokio::spawn(async move { workers.shutdown().await });
    tokio::task::yield_now().await;
    tokio::time::advance(SHUTDOWN_GRACE + Duration::from_millis(1)).await;
    tokio::task::yield_now().await;
    shutdown
        .now_or_never()
        .expect("shutdown completes after the grace period")
        .expect("shutdown task does not panic");
}

#[test]
fn interaction_budget_reserves_answer_time_inside_the_total_deadline() {
    let arrived = Instant::now();
    assert!(interaction_budget(arrived, arrived + Duration::from_millis(3_499)).is_some());
    assert!(interaction_budget(arrived, arrived + Duration::from_millis(3_500)).is_none());
}

#[tokio::test(start_paused = true)]
async fn queue_wait_expires_without_inserting_stale_work() {
    let (sender, mut receiver) = mpsc::channel(1);
    let metrics = RuntimeMetrics::default();
    let workers = InteractionWorkers {
        sender,
        tasks: JoinSet::new(),
        metrics: Some(metrics.clone()),
    };
    workers.submit(interaction("first")).await.unwrap();
    let result = workers.submit(interaction("second")).await;
    assert_eq!(result, Err(SubmissionError::Expired));
    assert_eq!(
        receiver.try_recv().unwrap().interaction.name.as_deref(),
        Some("first")
    );
    assert!(receiver.is_empty());
    drop(receiver);
    assert_eq!(
        workers.submit(interaction("third")).await,
        Err(SubmissionError::Closed)
    );
    assert_eq!(
        (metrics.snapshot().accepted, metrics.snapshot().rejected),
        (1, 2)
    );
    workers.shutdown().await;
}

#[tokio::test]
async fn handler_and_transport_failures_are_independent() {
    let http = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(403))
        .expect(1)
        .mount(&http)
        .await;
    let mut router = Router::new();
    router
        .chat("failed", "Check", |_| async {
            Err(crate::Error::InvalidInput("private-marker"))
        })
        .unwrap();
    router
        .chat("panic", "Check", |_| async { panic!("isolated") })
        .unwrap();
    let metrics = RuntimeMetrics::default();
    let limits = WorkerLimits {
        metrics: Some(metrics.clone()),
        ..WorkerLimits::new(1, 2)
    };
    let workers = InteractionWorkers::with_limits(test_client(&http), Arc::new(router), limits);
    workers.submit(interaction("panic")).await.unwrap();
    workers.submit(interaction("failed")).await.unwrap();
    workers.shutdown().await;
    let stats = metrics.snapshot();
    assert_eq!(
        (
            stats.panics,
            stats.handler_errors,
            stats.answer_errors,
            stats.answered
        ),
        (1, 1, 1, 0)
    );
    assert!(!format!("{stats:?}").contains("private-marker"));
}

// 4 parameters/23 lines: the gate and three independent counters make concurrent execution externally observable.
fn gated_router(
    gate: Arc<Semaphore>,
    active: Arc<AtomicUsize>,
    max_active: Arc<AtomicUsize>,
    started: Arc<AtomicUsize>,
) -> Router {
    let mut router = Router::new();
    router
        .command(crate::Command::chat("hold", "Worker fixture"), move |_| {
            let gate = gate.clone();
            let active = active.clone();
            let max_active = max_active.clone();
            let started = started.clone();
            async move {
                started.fetch_add(1, Ordering::SeqCst);
                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_active.fetch_max(current, Ordering::SeqCst);
                let _permit = gate.acquire_owned().await.expect("gate remains open");
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(Reply::public_message("done"))
            }
        })
        .unwrap();
    router
}

async fn mount_answer_success(server: &MockServer) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(server)
        .await;
}

async fn wait_for_count(counter: &AtomicUsize, expected: usize) {
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if counter.load(Ordering::SeqCst) == expected {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("counter did not reach {expected}"));
}

async fn wait_for_flag(flag: &AtomicBool) {
    for _ in 0..100 {
        if flag.load(Ordering::SeqCst) {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("flag was not set");
}

fn interaction(name: &str) -> Box<InteractionEvent> {
    Box::new(InteractionEvent {
        id: MatadorId::parse("123").expect("valid id"),
        token: InteractionToken::parse("interaction-token").expect("valid token"),
        kind: Some(crate::events::InteractionKind::Chat),
        name: Some(name.to_owned()),
        options: Default::default(),
        values: Vec::new(),
        context: Default::default(),
    })
}

fn test_client(server: &MockServer) -> Client {
    Client::with_origin(
        Url::parse(&server.uri()).expect("valid mock server URL"),
        Arc::new(BotToken::parse("worker-token").expect("valid token")),
    )
    .expect("valid client")
}
