use serde_json::json;
use torero::events::parse_gateway_event;
use torero::prelude::*;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id};

#[tokio::test]
async fn page_preserves_missing_content_and_reply_target() {
    let server = MockServer::start().await;
    let client = contract_client(&server);
    let endpoint = "/api/v1/channels/42/messages";
    Mock::given(method("GET"))
        .and(path(endpoint))
        .and(query_param("before", "99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"id":"8","channel_id":"42","author":{"id":"1"}}
        ])))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .and(body_json(json!({"content":"Noted","reply_to":"8"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let page = client
        .messages(&matador_id("42"), MessagePage::Before(matador_id("99")))
        .await
        .unwrap();
    assert!(page[0].content.is_none());
    let reply = MessagePayload::new("Noted").replying_to(page[0].id.clone());
    client
        .send_message(&page[0].channel_id, &reply)
        .await
        .unwrap();
}

#[tokio::test]
async fn event_actions_use_event_ids_and_one_encoded_emoji_segment() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    let client = contract_client(&server);
    let event = parse_gateway_event(
        r#"{"t":"MESSAGE_CREATE","d":{"channel_id":"5","id":"6","content":"not logged"}}"#,
    )
    .unwrap();
    assert!(!format!("{event:?}").contains("not logged"));
    let GatewayEvent::MessageCreated(message) = event else {
        panic!("expected a new message")
    };
    assert!(client.react(&message, "..").await.is_err());
    client.react(&message, "\u{2705}").await.unwrap();
    client.unreact(&message, "\u{2705}").await.unwrap();
    client.pin(&message).await.unwrap();
    client.unpin(&message).await.unwrap();
    let requests = server.received_requests().await.unwrap();
    for r in &requests[..2] {
        assert_eq!(
            r.url.path(),
            "/api/v1/channels/5/messages/6/reactions/%E2%9C%85"
        );
    }
    for r in &requests[2..] {
        assert_eq!(r.url.path(), "/api/v1/channels/5/pins/6");
    }
}

#[tokio::test]
async fn typing_is_a_single_post() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/channels/1/typing"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    contract_client(&server)
        .typing(&matador_id("1"))
        .await
        .unwrap();
}
