use std::time::{Duration, SystemTime};

use bytes::Bytes;
use reqwest::header::RETRY_AFTER;
use reqwest::{Method, Response, StatusCode};
use serde::Serialize;

use crate::error::Result;
use crate::ids::MatadorId;
use crate::interactions::InteractionToken;

pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const INTERACTION_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
pub(crate) struct RequestPolicy {
    pub(crate) timeout: Duration,
    pub(crate) rate_limit_retries: usize,
    pub(crate) response_limit: usize,
}

pub(crate) const DEFAULT_POLICY: RequestPolicy = RequestPolicy {
    timeout: DEFAULT_TIMEOUT,
    rate_limit_retries: MAX_RATE_LIMIT_RETRIES,
    response_limit: crate::response::MAX_RESPONSE_BYTES,
};
const INTERACTION_POLICY: RequestPolicy = RequestPolicy {
    timeout: INTERACTION_TIMEOUT,
    rate_limit_retries: 0,
    response_limit: crate::response::MAX_RESPONSE_BYTES,
};

pub(crate) enum Route {
    Standard(&'static str),
    Sensitive(&'static str),
    Interaction,
}

impl Route {
    pub(crate) fn pattern(&self) -> &'static str {
        match self {
            Self::Standard(pattern) | Self::Sensitive(pattern) => pattern,
            Self::Interaction => "/interactions/{id}/{token}",
        }
    }
}

pub(super) enum InteractionAction {
    Answer,
    Edit,
    Withdraw,
}

pub(crate) struct RequestSpec {
    pub(crate) method: Method,
    pub(crate) route: Route,
    pub(crate) path: String,
    pub(crate) query: Vec<(&'static str, String)>,
    pub(super) body: Option<(&'static str, Bytes)>,
    pub(crate) policy: RequestPolicy,
}

impl RequestSpec {
    pub(super) fn private_once(mut self) -> Self {
        self.route = Route::Sensitive(self.route.pattern());
        self.policy.rate_limit_retries = 0;
        self
    }

    pub(super) fn new(method: Method, route: &'static str, path: impl Into<String>) -> Self {
        Self {
            method,
            route: Route::Standard(route),
            path: path.into(),
            query: Vec::new(),
            body: None,
            policy: DEFAULT_POLICY,
        }
    }

    pub(super) fn interaction(
        action: InteractionAction,
        id: &MatadorId,
        token: &InteractionToken,
    ) -> Self {
        let (method, policy) = match action {
            InteractionAction::Answer => (Method::POST, INTERACTION_POLICY),
            InteractionAction::Edit => (Method::PATCH, DEFAULT_POLICY),
            InteractionAction::Withdraw => (Method::DELETE, DEFAULT_POLICY),
        };
        Self {
            method,
            route: Route::Interaction,
            path: format!("/interactions/{id}/{}", encode_path_segment(token.as_str())),
            query: Vec::new(),
            body: None,
            policy,
        }
    }

    pub(crate) fn query(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.query.push((key, value.into()));
        self
    }

    pub(crate) fn json<Body>(mut self, body: &Body) -> Result<Self>
    where
        Body: Serialize + ?Sized,
    {
        self.body = Some(("application/json", serde_json::to_vec(body)?.into()));
        Ok(self)
    }
}

pub(super) fn retry_delay(
    response: &Response,
    spec: &RequestSpec,
    attempt: usize,
) -> Option<Duration> {
    if response.status() != StatusCode::TOO_MANY_REQUESTS
        || attempt >= spec.policy.rate_limit_retries
        || !spec.method.is_idempotent()
    {
        return None;
    }
    let header = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok());
    let delay = parse_delay(header.unwrap_or(""), SystemTime::now())?;
    // Return the 429 rather than retrying earlier than the server permits.
    (delay <= MAX_RETRY_AFTER).then_some(delay.max(Duration::from_millis(100)))
}

fn parse_delay(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.parse::<f64>()
        && seconds >= 0.0
    {
        return Duration::try_from_secs_f64(seconds).ok();
    }
    let delay = httpdate::parse_http_date(value)
        .map(|date| date.duration_since(now).unwrap_or_default())
        .unwrap_or(Duration::from_secs(1));
    Some(delay)
}

pub(super) fn encode_path_segment(value: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 15) as usize] as char);
        }
    }
    encoded
}
