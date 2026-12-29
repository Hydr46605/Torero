use serde_json::json;
use torero::events::parse_gateway_event;
use torero::prelude::*;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id};

#[tokio::test]
async fn channel_reads_accept_nested_search_hits_and_thread_summaries() {
    let server = MockServer::start().await;
    for (route, body) in [
        (
            "/search",
            json!([{"message":{"id":"9","channel_id":"42","content":"found"},"channel_id":"42","channel":"general"}]),
        ),
        (
            "/channels/42/threads",
            json!([{"channel":{"id":"7","name":"Help","parent_id":"42"},"count":1,"first":{"id":"8","channel_id":"7"}}]),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/api/v1{route}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = contract_client(&server);
    let id = matador_id("42");
    let channel = client.channel(&id);
    let hits = channel.search("found", None).await.unwrap();
    assert_eq!(hits[0].id, matador_id("9"));
    assert_eq!(hits[0].content.as_deref(), Some("found"));
    let threads = channel.threads().await.unwrap();
    assert_eq!(threads[0].id, matador_id("7"));
    assert_eq!(threads[0].name.as_deref(), Some("Help"));
}

#[tokio::test]
async fn channel_reads_reject_the_whole_page_on_a_scope_mismatch() {
    let server = MockServer::start().await;
    let mixed = json!([{"id":"1","channel_id":"42"},{"id":"2","channel_id":"99","content":"private-marker"}]);
    for (route, body) in [
        ("/channels/42/messages", mixed.clone()),
        ("/channels/42/pins", mixed.clone()),
        ("/search", mixed),
        (
            "/channels/42/threads",
            json!([{"id":"3","name":"flat","channel":{"id":"4","parent_id":"42"}}]),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/api/v1{route}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = contract_client(&server);
    let id = matador_id("42");
    let channel = client.channel(&id);
    for result in [
        client.messages(&id, MessagePage::Latest).await,
        channel.pins().await,
        channel.search("x", None).await,
    ] {
        let err = result.unwrap_err();
        assert!(!format!("{err} {err:?}").contains("private-marker"));
    }
    assert!(channel.threads().await.is_err());
}

#[tokio::test]
async fn outer_ids_cannot_override_nested_channel_references() {
    let server = MockServer::start().await;
    for (route, body) in [
        (
            "/search",
            json!([{"channel_id":"99","message":{"id":"4","channel_id":"42"}}]),
        ),
        (
            "/channels/42/threads",
            json!([{"channel":{"id":"7","parent_id":"99"}}]),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/api/v1{route}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = contract_client(&server);
    let id = matador_id("42");
    let channel = client.channel(&id);
    assert!(channel.search("x", None).await.is_err());
    assert!(channel.threads().await.is_err());
}

#[tokio::test]
async fn channel_writes_return_scoped_receipts_and_only_clear_selected_fields() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/channels/42/messages"))
        .and(body_json(json!({"content":"hello"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"9","channel_id":"42"})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/api/v1/channels/42/messages/9"))
        .and(body_json(json!({"buttons":[],"cards":[]})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let client = contract_client(&server);
    let id = matador_id("42");
    let channel = client.channel(&id);
    let sent = channel
        .send(&MessagePayload::new("hello"))
        .await
        .unwrap()
        .unwrap();
    let edit = MessagePayload::default().clear_buttons().clear_cards();
    assert!(
        channel
            .edit_message(&sent.id, &edit)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        json!(MessagePayload::default().clear_menus()),
        json!({"menus":[]})
    );
}

#[tokio::test]
async fn wrong_receipts_do_not_trigger_a_second_write() {
    for receipt in [
        json!({"id":"9","channel_id":"8"}),
        json!({"id":"8","channel_id":"42"}),
        json!(["9", "42", null, null]),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .respond_with(ResponseTemplate::new(200).set_body_json(receipt))
            .expect(1)
            .mount(&server)
            .await;
        let result = contract_client(&server)
            .channel(&matador_id("42"))
            .edit_message(&matador_id("9"), &MessagePayload::new("hello"))
            .await;
        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }
}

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
