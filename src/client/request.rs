use std::time::Duration;

use bytes::Bytes;
use reqwest::header::RETRY_AFTER;
use reqwest::{Method, Response};
use serde::Serialize;

use crate::error::Result;
use crate::ids::MatadorId;
use crate::interactions::InteractionToken;

pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const INTERACTION_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const MAX_RETRY_AFTER_SECONDS: f64 = 60.0;
const DEFAULT_RATE_LIMIT_DELAY_SECONDS: f64 = 1.0;

#[derive(Clone, Copy)]
pub(crate) struct RequestPolicy {
    pub(crate) timeout: Duration,
    pub(crate) rate_limit_retries: usize,
}

pub(crate) const DEFAULT_POLICY: RequestPolicy = RequestPolicy {
    timeout: DEFAULT_TIMEOUT,
    rate_limit_retries: MAX_RATE_LIMIT_RETRIES,
};
const INTERACTION_POLICY: RequestPolicy = RequestPolicy {
    timeout: INTERACTION_TIMEOUT,
    rate_limit_retries: 0,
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

pub(crate) async fn wait_before_retry(response: &Response, route: &'static str, attempt: usize) {
    let delay = calculate_rate_limit_delay(response);
    tracing::warn!(
        route,
        attempt = attempt + 1,
        delay_ms = delay.as_millis(),
        "Matador rate limited the request; retrying"
    );
    tokio::time::sleep(delay).await;
}

fn calculate_rate_limit_delay(response: &Response) -> Duration {
    let seconds = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite())
        .unwrap_or(DEFAULT_RATE_LIMIT_DELAY_SECONDS);
    Duration::from_secs_f64(seconds.clamp(0.1, MAX_RETRY_AFTER_SECONDS))
}

pub(super) fn encode_path_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
