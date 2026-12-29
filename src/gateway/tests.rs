use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;

use super::*;

#[test]
fn gateway_url_uses_websocket_tls_scheme() {
    let base_url = Url::parse("https://matador.chat").expect("valid URL");
    let gateway = gateway_url_for(&base_url, None).expect("valid gateway URL");
    assert_eq!(gateway.as_str(), "wss://matador.chat/api/v1/gateway");
}

#[test]
fn gateway_url_includes_the_configured_zero_based_shard_pair() {
    let base_url = Url::parse("https://matador.chat").expect("valid URL");
    let shard = GatewayShard::new(0, 4).expect("valid shard");
    let gateway = gateway_url_for(&base_url, Some(shard)).expect("valid gateway URL");

    assert_eq!(
        gateway.as_str(),
        "wss://matador.chat/api/v1/gateway?shard=0,4"
    );
}

#[test]
fn gateway_messages_have_explicit_size_ceilings() {
    let config = gateway_websocket_config();

    assert_eq!(config.max_message_size, Some(MAX_GATEWAY_MESSAGE_BYTES));
    assert_eq!(config.max_frame_size, Some(MAX_GATEWAY_FRAME_BYTES));
    assert_eq!(config.max_write_buffer_size, MAX_GATEWAY_WRITE_BUFFER_BYTES);
}

#[tokio::test]
async fn ready_events_reach_the_owned_handler() {
    let (listener, address) = local_listener().await;
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accepted connection");
        let mut socket = accept_async(stream).await.expect("WebSocket accepted");
        socket
            .send(Message::text(r#"{"t":"READY","d":{"servers":[]}}"#))
            .await
            .expect("READY sent");
        socket.close(None).await.expect("close sent");
    });
    let seen_ready = Arc::new(AtomicUsize::new(0));
    let outcome = receive_with_ready_counter(gateway_for(address), Arc::clone(&seen_ready)).await;
    server.await.expect("server task finished");

    assert_eq!(outcome.readiness, GatewaySessionReadiness::Ready);
    assert!(outcome.result.is_ok());
    assert_eq!(seen_ready.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn missing_ready_times_out_the_gateway_session() {
    let (listener, address) = local_listener().await;
    let connected = Arc::new(AtomicBool::new(false));
    let server = spawn_silent_server(listener, Arc::clone(&connected));
    let session = spawn_ignoring_session(address);
    wait_for_connection(&connected).await;
    tokio::time::advance(READY_TIMEOUT + Duration::from_secs(1)).await;

    let outcome = session.await.expect("session task finished");
    server.abort();
    assert_ready_timeout(&outcome);
}

fn spawn_ignoring_session(address: SocketAddr) -> tokio::task::JoinHandle<SessionOutcome> {
    tokio::spawn(async move {
        let mut ignore_events = |_| async { Ok(()) };
        gateway_for(address)
            .receive_events(&mut ignore_events)
            .await
    })
}

fn assert_ready_timeout(outcome: &SessionOutcome) {
    assert_eq!(outcome.readiness, GatewaySessionReadiness::NotReady);
    assert!(matches!(
        outcome.result,
        Err(Error::GatewayTimeout {
            operation: "ready",
            ..
        })
    ));
}

async fn receive_with_ready_counter(
    gateway: Gateway,
    seen_ready: Arc<AtomicUsize>,
) -> SessionOutcome {
    let mut count_ready = move |event: GatewayEvent| {
        let seen_ready = Arc::clone(&seen_ready);
        async move {
            if matches!(event, GatewayEvent::Ready(_)) {
                seen_ready.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        }
    };
    gateway.receive_events(&mut count_ready).await
}

fn spawn_silent_server(
    listener: TcpListener,
    connected: Arc<AtomicBool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accepted connection");
        let _socket = accept_async(stream).await.expect("WebSocket accepted");
        connected.store(true, Ordering::SeqCst);
        std::future::pending::<()>().await;
    })
}

async fn wait_for_connection(connected: &AtomicBool) {
    while !connected.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }
}

async fn local_listener() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener bound");
    let address = listener.local_addr().expect("listener address");
    (listener, address)
}

fn gateway_for(address: SocketAddr) -> Gateway {
    let url = Url::parse(&format!("http://{address}")).expect("valid local URL");
    let token = BotToken::parse("test-token").expect("valid token");
    Gateway::with_origin(url, token).unwrap()
}
