use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, accept_async};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::events::MAX_INTERACTION_BYTES;
use crate::prelude::*;
use crate::runtime::RuntimeMetrics;

type Socket = WebSocketStream<TcpStream>;

// Split the origin only inside this fixture so wiremock can own the HTTP listener.
async fn fixture(router: Router) -> (Bot, MockServer, TcpListener) {
    let http = MockServer::start().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws_origin = format!("http://{}", listener.local_addr().unwrap());
    let token = || BotToken::parse("loopback-only").unwrap();
    let bot = Bot {
        client: Client::with_origin(http.uri().parse().unwrap(), token()).unwrap(),
        gateway: Gateway::with_origin(ws_origin.parse().unwrap(), token()).unwrap(),
        router,
        events: None,
        limits: Default::default(),
    };
    (bot, http, listener)
}

async fn connected(listener: &TcpListener) -> Socket {
    let (stream, _) = listener.accept().await.unwrap();
    accept_async(stream).await.unwrap()
}

async fn ready(socket: &mut Socket) {
    socket
        .send(Message::text(r#"{"t":"READY","d":{"servers":[]}}"#))
        .await
        .unwrap();
}

async fn command(socket: &mut Socket, id: &str, name: &str) {
    let frame = json!({"t":"INTERACTION","d":{
        "kind":"chat", "name":name, "id":id, "token":"loopback"
    }});
    socket.send(Message::text(frame.to_string())).await.unwrap();
}

#[tokio::test]
async fn commands_read_updated_cache_even_when_activity_is_not_delivered() {
    for observe in [false, true] {
        let cache = ServerCache::with_limit(2);
        let reader = cache.clone();
        let mut router = Router::new();
        router
            .chat("count", "Visible channels", move |_| {
                let cache = reader.clone();
                async move {
                    let id = ServerId::parse("1")?;
                    let count = cache
                        .server(&id)
                        .and_then(|s| s.channel_ids().map(|ids| ids.len()));
                    Ok(Reply::public_message(format!("{count:?}")))
                }
            })
            .unwrap();
        let (bot, http, listener) = fixture(router).await;
        let (tx, _stalled) = tokio::sync::mpsc::channel(1);
        let bot = if observe { bot.with_events(tx) } else { bot };
        let scenario = async {
            let mut socket = connected(&listener).await;
            socket
                .send(Message::text(
                    r#"{"t":"READY","d":{"servers":[{"id":"1","channels":[]}]}}"#,
                ))
                .await
                .unwrap();
            for (id, content) in [("2", "Some(1)"), ("3", "None")] {
                let change = json!({"t":"CHANNEL_CREATE","d":{"server_id":"1","id":id}});
                socket
                    .send(Message::text(change.to_string()))
                    .await
                    .unwrap();
                let reply = expected_reply(&http, id, json!({"content":content})).await;
                command(&mut socket, id, "count").await;
                reply.wait_until_satisfied().await;
            }
            assert_eq!(cache.status(), CacheStatus::LimitExceeded);
        };
        timeout(
            Duration::from_secs(5),
            bot.with_server_cache(cache.clone()).run_until(scenario),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(cache.status(), CacheStatus::Disconnected);
    }
}

#[tokio::test]
async fn oversized_interaction_does_not_run_or_interrupt_the_next_command() {
    let mut router = Router::new();
    router
        .chat("ping", "Check", |_| async {
            Ok(Reply::public_message("Pong"))
        })
        .unwrap();
    let (bot, http, listener) = fixture(router).await;
    let scenario = async {
        let mut socket = connected(&listener).await;
        ready(&mut socket).await;
        let pong = expected_reply(&http, "2", json!({"content":"Pong"})).await;
        let frame = json!({"t":"INTERACTION","d":{"kind":"chat","name":"ping",
            "id":"1","token":"loopback","values":["x".repeat(MAX_INTERACTION_BYTES)]}});
        socket.send(Message::text(frame.to_string())).await.unwrap();
        command(&mut socket, "2", "ping").await;
        pong.wait_until_satisfied().await;
    };
    timeout(Duration::from_secs(5), bot.run_until(scenario))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn invalid_limits_do_not_start_workers_or_a_gateway() {
    for (workers, queue) in [(0, 1), (1, 0), (65, 1), (1, 1025)] {
        let (bot, _, _) = fixture(Router::new()).await;
        assert!(matches!(
            bot.with_worker_limits(workers, queue),
            Err(Error::InvalidInput(_))
        ));
    }
}

#[tokio::test]
async fn required_observer_stops_on_full_or_closed_instead_of_reconnecting() {
    for closed in [false, true] {
        let (bot, http, listener) = fixture(Router::new()).await;
        let cache = ServerCache::default();
        let metrics = RuntimeMetrics::default();
        let bot = bot
            .with_server_cache(cache.clone())
            .with_metrics(metrics.clone());
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        if closed {
            rx.close();
        }
        let peer = async {
            let mut socket = connected(&listener).await;
            ready(&mut socket).await;
            if !closed {
                socket
                    .send(Message::text(
                        r#"{"t":"TYPING_START","d":{"channel_id":"1","user_id":"2"}}"#,
                    ))
                    .await
                    .unwrap();
            }
            std::future::pending::<()>().await
        };
        let result = timeout(
            Duration::from_secs(4),
            bot.with_required_events(tx).run_until(peer),
        )
        .await
        .unwrap();
        assert_eq!(cache.status(), CacheStatus::Disconnected);
        assert_eq!(metrics.snapshot().observer_full, u64::from(!closed));
        assert_eq!(metrics.snapshot().observer_closed, u64::from(closed));
        if closed {
            assert!(matches!(result, Err(Error::EventReceiverClosed)));
        } else {
            assert!(matches!(result, Err(Error::EventQueueFull)));
            assert!(matches!(rx.try_recv(), Ok(GatewayEvent::Ready(_))));
        }
        assert!(http.received_requests().await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn filtering_a_burst_preserves_ready_member_events_and_command_delivery() {
    let mut router = Router::new();
    router
        .chat("ping", "Check", |_| async {
            Ok(Reply::public_message("Pong"))
        })
        .unwrap();
    let (bot, http, listener) = fixture(router).await;
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    let bot = bot
        .with_required_events(tx)
        .with_activity_filter(|name| name == "MEMBER_JOIN");
    let peer = async {
        let mut socket = connected(&listener).await;
        ready(&mut socket).await;
        for _ in 0..256 {
            socket
                .send(Message::text(
                    r#"{"t":"MESSAGE_CREATE","d":{"channel_id":"1","id":"2","content":"ignored"}}"#,
                ))
                .await
                .unwrap();
        }
        socket
            .send(Message::text(
                r#"{"t":"MEMBER_JOIN","d":{"server_id":"1","user_id":"2"}}"#,
            ))
            .await
            .unwrap();
        let pong = expected_reply(&http, "9", json!({"content":"Pong"})).await;
        command(&mut socket, "9", "ping").await;
        pong.wait_until_satisfied().await;
        assert!(matches!(rx.try_recv(), Ok(GatewayEvent::Ready(_))));
        assert!(matches!(rx.try_recv(), Ok(GatewayEvent::MemberJoined(_))));
    };
    timeout(Duration::from_secs(6), bot.run_until(peer))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn stalled_observer_cannot_block_a_command_or_receive_its_token() {
    let mut router = Router::new();
    router
        .command(Command::chat("ping", "Check"), |_| async {
            Ok(Reply::public_message("Pong"))
        })
        .unwrap();
    let (bot, http, listener) = fixture(router).await;
    let metrics = RuntimeMetrics::default();
    let bot = bot
        .with_metrics(metrics.clone())
        .with_worker_limits(1, 1)
        .unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let scenario = async {
        let mut socket = connected(&listener).await;
        ready(&mut socket).await;
        let frame = r#"{"t":"VOICE_MOVE","d":{"channel_id":"2"}}"#;
        socket.send(Message::text(frame)).await.unwrap();
        command(&mut socket, "2", "unbound").await;
        let pong = expected_reply(&http, "1", json!({"content":"Pong"})).await;
        command(&mut socket, "1", "ping").await;
        pong.wait_until_satisfied().await;
        assert!(matches!(rx.recv().await, Some(GatewayEvent::Ready(_))));
        socket.send(Message::text(frame)).await.unwrap();
        assert!(matches!(rx.recv().await, Some(GatewayEvent::Voice(_))));
    };
    timeout(
        Duration::from_secs(5),
        bot.with_events(tx).run_until(scenario),
    )
    .await
    .unwrap()
    .unwrap();
    let stats = metrics.snapshot();
    assert_eq!(
        (
            stats.accepted,
            stats.unmatched,
            stats.answered,
            stats.observer_full
        ),
        (2, 1, 1, 1)
    );
}

#[tokio::test]
async fn opt_in_snapshots_are_replaced_after_reconnection() {
    let (bot, http, listener) = fixture(Router::new()).await;
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    let bot = bot.with_server_snapshots().with_events(tx);
    let scenario = async {
        for permissions in ["32", "0"] {
            let mut socket = connected(&listener).await;
            let frame = json!({"t":"READY","d":{"servers":[{"id":"1",
                "roles":[{"id":"3","permissions":permissions}],
                "members":[{"user":{"id":"2"},"roles":["3"]}]}]}});
            socket.send(Message::text(frame.to_string())).await.unwrap();
            let Some(GatewayEvent::Ready(ready)) = rx.recv().await else {
                panic!()
            };
            let snapshot = ready.server(&ServerId::parse("1").unwrap()).unwrap();
            assert_eq!(
                snapshot.listed_role_bits(&MatadorId::parse("2").unwrap()),
                Some(PermissionMask::parse(permissions).unwrap())
            );
            socket.close(None).await.unwrap();
        }
    };
    timeout(Duration::from_secs(8), bot.run_until(scenario))
        .await
        .unwrap()
        .unwrap();
    assert!(http.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn probe_only_reads_identity_and_closes_on_ready() {
    let (bot, http, listener) = fixture(Router::new()).await;
    Mock::given(method("GET"))
        .and(path("/api/v1/bot"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"1"})))
        .expect(1)
        .mount(&http)
        .await;
    let scenario = async {
        let mut socket = connected(&listener).await;
        command(&mut socket, "1", "ping").await;
        ready(&mut socket).await;
        assert!(matches!(socket.next().await, Some(Ok(Message::Close(_)))));
    };
    let (result, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(bot.probe(), scenario)
    })
    .await
    .unwrap();
    result.unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn reconnect_preserves_handlers_without_registering_or_leaking_errors() {
    let mut router = Router::new();
    router
        .command(Command::chat("ping", "Check"), |_| async {
            Ok(Reply::public_message("Pong"))
        })
        .unwrap();
    router
        .command(Command::chat("fail", "Fail"), |_| async {
            Err(Error::InvalidBotToken)
        })
        .unwrap();
    let (bot, http, listener) = fixture(router).await;
    let scenario = async {
        let mut socket = connected(&listener).await;
        command(&mut socket, "1", "ping").await;
        ready(&mut socket).await;
        socket
            .send(Message::text(r#"{"t":"INTERACTION","d":{}}"#))
            .await
            .unwrap();
        let pong = expected_reply(&http, "2", json!({"content":"Pong"})).await;
        command(&mut socket, "2", "ping").await;
        pong.wait_until_satisfied().await;
        socket.close(None).await.unwrap();
        check_failure_after_reconnect(&http, &listener).await;
    };
    timeout(Duration::from_secs(8), bot.run_until(scenario))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}

async fn check_failure_after_reconnect(http: &MockServer, listener: &TcpListener) {
    let mut socket = connected(listener).await;
    ready(&mut socket).await;
    let body = json!({"private":true, "content":"Could not complete this request."});
    let failure = expected_reply(http, "3", body).await;
    command(&mut socket, "3", "fail").await;
    failure.wait_until_satisfied().await;
}

async fn expected_reply(
    http: &MockServer,
    id: &str,
    body: serde_json::Value,
) -> wiremock::MockGuard {
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/interactions/{id}/loopback")))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount_as_scoped(http)
        .await
}
