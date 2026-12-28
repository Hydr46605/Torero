use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use super::fixtures::{contract_client, json_error, json_response};

#[tokio::test]
async fn rate_limited_requests_are_retried() {
    let server = MockServer::start().await;
    let responder = RateLimitThenSuccess::default();
    Mock::given(method("GET"))
        .and(path("/api/v1/bot"))
        .respond_with(responder)
        .expect(2)
        .mount(&server)
        .await;

    let application = contract_client(&server)
        .fetch_bot_application()
        .await
        .expect("request succeeds after one retry");

    assert_eq!(application.id.as_str(), "123");
}

#[tokio::test]
async fn non_finite_retry_after_values_fall_back_to_the_bounded_default_delay() {
    let server = MockServer::start().await;
    let responder = RateLimitThenSuccess {
        retry_after: "NaN",
        ..RateLimitThenSuccess::default()
    };
    Mock::given(method("GET"))
        .and(path("/api/v1/bot"))
        .respond_with(responder)
        .expect(2)
        .mount(&server)
        .await;

    let application = contract_client(&server)
        .fetch_bot_application()
        .await
        .expect("request succeeds after the bounded fallback delay");

    assert_eq!(application.id.as_str(), "123");
}

struct RateLimitThenSuccess {
    attempts: AtomicUsize,
    retry_after: &'static str,
}

impl Default for RateLimitThenSuccess {
    fn default() -> Self {
        Self {
            attempts: AtomicUsize::new(0),
            retry_after: "0.1",
        }
    }
}

impl Respond for RateLimitThenSuccess {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        if self.attempts.fetch_add(1, Ordering::SeqCst) == 0 {
            json_error(429, "slow_down", "Slow down").insert_header("retry-after", self.retry_after)
        } else {
            json_response(200, json!({ "id": "123" }))
        }
    }
}
