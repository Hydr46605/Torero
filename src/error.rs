use tokio_tungstenite::tungstenite::Error as WebSocketError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("voice: {0}")]
    Voice(&'static str),
    #[error("invalid Matador input: {0}")]
    InvalidInput(&'static str),
    #[cfg(feature = "runtime")]
    #[error("duplicate {kind:?} route: {name}")]
    DuplicateRoute {
        kind: crate::events::InteractionKind,
        name: String,
    },
    #[cfg(feature = "runtime")]
    #[error("refusing to replace commands with an empty router")]
    EmptyCatalog,
    #[error("command and option names must be nonblank and unique within their scope")]
    InvalidCommand,
    #[error("profile update must specify at least one field")]
    EmptyProfilePatch,
    #[error("expected a Matador avatar name, not a URL or file path")]
    InvalidAvatar,
    #[error("expected a PNG, JPEG, GIF or WebP file of at most 25 MB")]
    InvalidMedia,
    #[error("invalid reaction: expected a nonempty emoji or name")]
    InvalidReaction,
    #[error("MATADOR_TOKEN is missing or is not valid UTF-8")]
    MissingBotToken,
    #[error("invalid Matador id: ids must be base-10 unsigned 64-bit integers")]
    InvalidMatadorId,
    #[error("expected a decimal unsigned 64-bit Matador permission mask")]
    InvalidPermissionMask,
    #[error("invalid bot token: tokens must be printable ASCII without whitespace")]
    InvalidBotToken,
    #[error(
        "invalid interaction token: expected a nonempty, non-dot path segment without controls"
    )]
    InvalidInteractionToken,
    #[error("invalid component id: ids must not be empty or contain control characters")]
    InvalidComponentId,
    #[error("invalid component label: labels must not be empty or contain control characters")]
    InvalidComponentLabel,
    #[error("invalid card color: colours look like #fc2673")]
    InvalidCardColor,
    #[error("invalid link URL: only absolute http or https URLs without credentials are allowed")]
    InvalidLinkUrl,
    #[error("interaction response contains {count} {component}; Matador allows at most {limit}")]
    InteractionComponentLimit {
        component: &'static str,
        count: usize,
        limit: usize,
    },
    #[error("invalid card: cards need a title, text, picture, or fields")]
    InvalidCard,
    #[error("invalid card picture: pictures must not be empty or contain control characters")]
    InvalidCardPicture,
    #[error("invalid menu: menus need 1 to 25 choices")]
    InvalidMenuChoices,
    #[error("invalid form: forms need a title and at least one field")]
    InvalidForm,
    #[error("invalid Matador origin: {0}")]
    InvalidOrigin(&'static str),
    #[error("Matador API {method} {route} failed with status {status} ({code}): {message}")]
    MatadorApi {
        method: String,
        route: &'static str,
        status: u16,
        code: String,
        message: String,
    },
    #[error("Matador response body exceeded {limit} bytes")]
    ResponseBodyTooLarge { limit: usize },
    #[error("HTTP transport failed: {0}")]
    HttpTransport(#[from] reqwest::Error),
    #[error("invalid JSON payload at line {line}, column {column}")]
    Json { line: usize, column: usize },
    #[error("gateway handshake failed with HTTP status {status}")]
    GatewayHandshake { status: u16 },
    #[error("gateway closed before READY")]
    GatewayClosedBeforeReady,
    #[cfg(feature = "runtime")]
    #[error("required event queue is full; resynchronize before restarting")]
    EventQueueFull,
    #[cfg(feature = "runtime")]
    #[error("required event receiver closed")]
    EventReceiverClosed,
    #[error("WebSocket transport failed: {0}")]
    WebSocketTransport(&'static str),
    #[error("gateway configuration is invalid: {0}")]
    GatewayConfiguration(String),
    #[error("gateway {operation} timed out after {timeout_ms} ms")]
    GatewayTimeout {
        operation: &'static str,
        timeout_ms: u128,
    },
    #[error("gateway reconnection stopped after {attempts} consecutive failures")]
    GatewayReconnectsExhausted { attempts: u32 },
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json {
            line: error.line(),
            column: error.column(),
        }
    }
}

impl From<tokio_tungstenite::tungstenite::Error> for Error {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        match error {
            WebSocketError::Http(response) => Self::GatewayHandshake {
                status: response.status().as_u16(),
            },
            WebSocketError::Io(_) => Self::WebSocketTransport("I/O error"),
            WebSocketError::Tls(_) => Self::WebSocketTransport("TLS error"),
            WebSocketError::Capacity(_) => Self::WebSocketTransport("size limit exceeded"),
            _ => Self::WebSocketTransport("connection or protocol error"),
        }
    }
}
