mod config;
#[cfg(test)]
mod tests;
use config::{gateway_url_for, gateway_websocket_config};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{FutureExt, SinkExt, StreamExt};
use reqwest::Url;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Bytes, Error as WebSocketError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};

use crate::error::{Error, Result};
use crate::events::{GatewayEvent, ServerCache, session_event};
use crate::gateway_shard::GatewayShard;
use crate::gateway_state::{
    GatewayReadState, GatewaySessionReadiness, READ_TIMEOUT, READY_TIMEOUT, ReconnectState,
};
use crate::origin::{official_origin, validate_origin};
use crate::token::BotToken;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PING_WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_GATEWAY_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_GATEWAY_FRAME_BYTES: usize = 2 * 1024 * 1024;
const MAX_GATEWAY_WRITE_BUFFER_BYTES: usize = 256 * 1024;

type MatadorSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// One Matador WebSocket, optionally scoped to a zero-based shard.
pub struct Gateway {
    base_url: Url,
    token: Arc<BotToken>,
    shard: Option<GatewayShard>,
    snapshots: bool,
    cache: Option<ServerCache>,
    activity_filter: Option<fn(&str) -> bool>,
}

struct SessionOutcome {
    readiness: GatewaySessionReadiness,
    result: Result<()>,
}

enum SocketRead {
    Message(std::result::Result<Message, WebSocketError>),
    Ended,
    PingSent,
}

enum MessageDisposition {
    Continue,
    ConnectionClosed,
}

impl Gateway {
    pub fn new(token: BotToken) -> Self {
        Self::from_client(official_origin(), Arc::new(token))
    }

    /// Connect to a trusted custom origin, independently of the HTTP client.
    pub fn with_origin(base_url: Url, token: impl Into<Arc<BotToken>>) -> Result<Self> {
        validate_origin(&base_url).map_err(Error::InvalidOrigin)?;
        Ok(Self::from_client(base_url, token.into()))
    }

    pub(crate) fn from_client(base_url: Url, token: Arc<BotToken>) -> Self {
        Self {
            base_url,
            token,
            shard: None,
            snapshots: false,
            cache: None,
            activity_filter: None,
        }
    }

    /// Filter delivery by wire name after any cache update. READY and INTERACTION
    /// always pass through. This does not change the bot's portal permissions.
    #[must_use]
    pub fn with_activity_filter(mut self, accept: fn(&str) -> bool) -> Self {
        self.activity_filter = Some(accept);
        self
    }

    /// Maintain this shard's cache before filtering events. Use a fresh cache per listener.
    /// Disconnect and cancellation invalidate the cache. `probe_ready` never populates it.
    #[must_use]
    pub fn with_server_cache(mut self, cache: ServerCache) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Retain visible role masks, member roles and channel IDs for each READY.
    #[must_use]
    pub fn with_server_snapshots(mut self) -> Self {
        self.snapshots = true;
        self
    }

    #[must_use]
    pub fn with_shard(mut self, shard: GatewayShard) -> Self {
        self.shard = Some(shard);
        self
    }

    /// Check one handshake and READY without reconnecting or dispatching interactions.
    pub async fn probe_ready(&self) -> Result<()> {
        let mut socket = self.connect().await?;
        let mut state = GatewayReadState::new();
        let mut discard = |_: GatewayEvent| std::future::ready(Ok(()));
        while !state.is_ready() {
            let SocketRead::Message(message) = next_socket_message(&mut socket, &mut state).await?
            else {
                return Err(Error::GatewayClosedBeforeReady);
            };
            let outcome = handle_socket_message(message, &mut discard, &mut state).await?;
            if matches!(outcome, MessageDisposition::ConnectionClosed) {
                return Err(Error::GatewayClosedBeforeReady);
            }
        }
        tokio::time::timeout(PING_WRITE_TIMEOUT, socket.close(None))
            .await
            .map_err(|_| gateway_timeout_error("close", PING_WRITE_TIMEOUT))??;
        Ok(())
    }

    /// Deliver events in order after READY. The handler backpressures the socket;
    /// enqueue long-running work rather than waiting for it here.
    pub async fn listen<HandleEvent, EventFuture>(&self, mut on_event: HandleEvent) -> Result<()>
    where
        HandleEvent: FnMut(GatewayEvent) -> EventFuture,
        EventFuture: Future<Output = ()>,
    {
        self.listen_checked(|event| on_event(event).map(Ok)).await
    }

    pub(crate) async fn listen_checked<HandleEvent, EventFuture>(
        &self,
        mut on_event: HandleEvent,
    ) -> Result<()>
    where
        HandleEvent: FnMut(GatewayEvent) -> EventFuture,
        EventFuture: Future<Output = Result<()>>,
    {
        let session = self.cache.as_ref().map(ServerCache::attach).transpose()?;
        let mut reconnect = ReconnectState::new();
        loop {
            let outcome = self.receive_events(&mut on_event).await;
            if let Some(session) = &session {
                session.disconnected();
            }
            let result = match outcome.result {
                Err(error) if is_permanent_failure(&error) => return Err(error),
                result => result,
            };
            reconnect.record_connection_end(outcome.readiness)?;
            log_session_result(&result, &reconnect);
            reconnect.wait().await;
        }
    }

    async fn receive_events<HandleEvent, EventFuture>(
        &self,
        on_event: &mut HandleEvent,
    ) -> SessionOutcome
    where
        HandleEvent: FnMut(GatewayEvent) -> EventFuture,
        EventFuture: Future<Output = Result<()>>,
    {
        let mut socket = match self.connect().await {
            Ok(socket) => socket,
            Err(error) => {
                return SessionOutcome {
                    readiness: GatewaySessionReadiness::NotReady,
                    result: Err(error),
                };
            }
        };
        let mut state = GatewayReadState::new();
        state.snapshots = self.snapshots;
        state.cache = self.cache.clone();
        state.activity_filter = self.activity_filter;
        let result = read_messages(&mut socket, on_event, &mut state).await;
        let readiness = if state.is_ready() {
            GatewaySessionReadiness::Ready
        } else {
            GatewaySessionReadiness::NotReady
        };
        SessionOutcome { readiness, result }
    }

    async fn connect(&self) -> Result<MatadorSocket> {
        let request = self.connect_request()?;
        let connect = connect_async_with_config(request, Some(gateway_websocket_config()), false);
        let (socket, _) = tokio::time::timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(|_| gateway_timeout_error("connect", CONNECT_TIMEOUT))??;
        Ok(socket)
    }

    fn connect_request(&self) -> Result<Request> {
        let url = gateway_url_for(&self.base_url, self.shard)?;
        let mut request = url.as_str().into_client_request()?;
        request
            .headers_mut()
            .insert("authorization", self.token.authorization()?);
        Ok(request)
    }
}

async fn read_messages<HandleEvent, EventFuture>(
    socket: &mut MatadorSocket,
    on_event: &mut HandleEvent,
    state: &mut GatewayReadState,
) -> Result<()>
where
    HandleEvent: FnMut(GatewayEvent) -> EventFuture,
    EventFuture: Future<Output = Result<()>>,
{
    loop {
        let disposition = match next_socket_message(socket, state).await? {
            SocketRead::Ended => return Ok(()),
            SocketRead::PingSent => continue,
            SocketRead::Message(message) => handle_socket_message(message, on_event, state).await?,
        };
        if matches!(disposition, MessageDisposition::ConnectionClosed) {
            return Ok(());
        }
    }
}

async fn next_socket_message(
    socket: &mut MatadorSocket,
    state: &mut GatewayReadState,
) -> Result<SocketRead> {
    let read_timeout = state.read_timeout();
    if read_timeout.is_zero() {
        return Err(gateway_timeout_error("ready", READY_TIMEOUT));
    }
    match tokio::time::timeout(read_timeout, socket.next()).await {
        Ok(Some(message)) => {
            state.message_arrived();
            Ok(SocketRead::Message(message))
        }
        Ok(None) => Ok(SocketRead::Ended),
        Err(_) => send_keepalive_ping(socket, state).await,
    }
}

async fn send_keepalive_ping(
    socket: &mut MatadorSocket,
    state: &mut GatewayReadState,
) -> Result<SocketRead> {
    if !state.is_ready() {
        return Err(gateway_timeout_error("ready", READY_TIMEOUT));
    }
    if state.is_waiting_for_pong() {
        return Err(gateway_timeout_error("pong response", READ_TIMEOUT));
    }
    tracing::debug!("gateway read timed out; sending a ping");
    tokio::time::timeout(PING_WRITE_TIMEOUT, socket.send(Message::Ping(Bytes::new())))
        .await
        .map_err(|_| gateway_timeout_error("ping write", PING_WRITE_TIMEOUT))??;
    state.expect_pong();
    Ok(SocketRead::PingSent)
}

async fn handle_socket_message<HandleEvent, EventFuture>(
    message: std::result::Result<Message, WebSocketError>,
    on_event: &mut HandleEvent,
    state: &mut GatewayReadState,
) -> Result<MessageDisposition>
where
    HandleEvent: FnMut(GatewayEvent) -> EventFuture,
    EventFuture: Future<Output = Result<()>>,
{
    match message {
        Ok(Message::Text(text)) => process_text_event(text.as_str(), on_event, state).await,
        Ok(Message::Close(frame)) => Ok(disposition_after_close(frame.as_ref())),
        Ok(Message::Binary(_))
        | Ok(Message::Ping(_))
        | Ok(Message::Pong(_))
        | Ok(Message::Frame(_)) => Ok(MessageDisposition::Continue),
        Err(WebSocketError::ConnectionClosed) => Ok(MessageDisposition::ConnectionClosed),
        Err(error) => Err(error.into()),
    }
}

async fn process_text_event<HandleEvent, EventFuture>(
    text: &str,
    on_event: &mut HandleEvent,
    state: &mut GatewayReadState,
) -> Result<MessageDisposition>
where
    HandleEvent: FnMut(GatewayEvent) -> EventFuture,
    EventFuture: Future<Output = Result<()>>,
{
    let event = session_event(
        text,
        state.snapshots,
        state.activity_filter,
        state.cache.as_ref(),
    )?;
    if matches!(event, GatewayEvent::Ready(_)) {
        state.mark_ready();
    }
    if state.is_ready() && !matches!(event, GatewayEvent::Ignored) {
        on_event(event).await?;
    }
    Ok(MessageDisposition::Continue)
}

fn disposition_after_close(frame: Option<&CloseFrame>) -> MessageDisposition {
    log_close_frame(frame);
    MessageDisposition::ConnectionClosed
}

fn log_close_frame(frame: Option<&CloseFrame>) {
    tracing::info!(
        close_code = ?frame.map(|close| close.code),
        reason_bytes = frame.map(|close| close.reason.len()).unwrap_or(0),
        "gateway closed the connection"
    );
}

fn log_session_result(result: &Result<()>, reconnect: &ReconnectState) {
    match result {
        Ok(()) => tracing::warn!(
            consecutive_failures = reconnect.consecutive_failures(),
            "gateway connection closed; reconnecting"
        ),
        Err(error) => tracing::warn!(
            error = %error,
            delay_ms = reconnect.delay().as_millis(),
            consecutive_failures = reconnect.consecutive_failures(),
            "gateway connection failed; reconnecting"
        ),
    }
}

fn gateway_timeout_error(operation: &'static str, timeout: Duration) -> Error {
    Error::GatewayTimeout {
        operation,
        timeout_ms: timeout.as_millis(),
    }
}

fn is_permanent_failure(error: &Error) -> bool {
    match error {
        #[cfg(feature = "runtime")]
        Error::EventQueueFull | Error::EventReceiverClosed => true,
        Error::GatewayHandshake { status } => {
            (300..500).contains(status) && !matches!(status, 408 | 429)
        }
        Error::GatewayConfiguration(_) | Error::InvalidOrigin(_) | Error::InvalidBotToken => true,
        _ => false,
    }
}
