use serde_json::{Value, json};
use torero::Error;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, json_error, json_response, matador_id, server_id};

#[tokio::test]
async fn reads_stay_in_scope_and_decode_only_the_callers_projection() {
    let http = MockServer::start().await;
    for name in ["audit", "apps", "bans", "reports", "filters"] {
        Mock::given(method("GET"))
            .and(path(format!("/api/v1/servers/12/{name}")))
            .respond_with(json_response(200, json!([name])))
            .expect(1)
            .mount(&http)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/api/v1/channels/34/commands"))
        .respond_with(json_response(200, json!(["ping"])))
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/servers/12/reports/56"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let server = server_id("12");
    let scope = client.server(&server);
    assert_eq!(scope.audit_log::<Vec<String>>().await.unwrap(), ["audit"]);
    assert_eq!(scope.apps::<Value>().await.unwrap(), json!(["apps"]));
    assert_eq!(scope.bans::<Value>().await.unwrap(), json!(["bans"]));
    assert_eq!(scope.reports::<Value>().await.unwrap(), json!(["reports"]));
    assert_eq!(scope.filters::<Value>().await.unwrap(), json!(["filters"]));
    assert_eq!(
        client
            .channel(&matador_id("34"))
            .commands::<Vec<String>>()
            .await
            .unwrap(),
        ["ping"]
    );
    scope.close_report(&matador_id("56")).await.unwrap();
}

#[tokio::test]
async fn private_reads_never_retry_or_echo_a_report() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/servers/12345/reports"))
        .respond_with(json_error(429, "private-code", "private-body"))
        .expect(1)
        .mount(&http)
        .await;
    let error = contract_client(&http)
        .server(&server_id("12345"))
        .reports::<Value>()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::MatadorApi { status: 429, .. }));
    let diagnostic = format!("{error} {error:?}");
    assert!(!diagnostic.contains("private-") && !diagnostic.contains("12345"));
}
