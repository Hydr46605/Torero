use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id as id, server_id};

#[tokio::test]
async fn hook_management_checks_scope_and_redacts_delivery_paths() {
    let http = MockServer::start().await;
    let hook = json!({"id":"6","channel_id":"3","name":"News"});
    Mock::given(method("POST"))
        .and(path("/api/v1/servers/2/hooks"))
        .and(body_json(json!({"channel_id":"3","name":"News"})))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"hook":hook,"path":"/fixture/private-marker"})),
        )
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/api/v1/hooks/6"))
        .and(body_json(json!({"name":"Release"})))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id":"6","channel_id":"3","name":"Release"})),
        )
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/hooks/6/key"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"hook":{"id":"7","channel_id":"3"},"path":"private-marker"})),
        )
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/hooks/6"))
        .respond_with(ResponseTemplate::new(429).set_body_string("private-marker"))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let receipt = client
        .server(&server_id("2"))
        .create_hook(&id("3"), "News")
        .await
        .unwrap();
    assert_eq!(receipt.expose_path(), "/fixture/private-marker");
    assert!(!format!("{receipt:?}").contains("private-marker"));
    let updated = client.rename_hook(receipt.hook(), "Release").await.unwrap();
    assert_eq!(updated.name.as_deref(), Some("Release"));
    let mismatch = client.rotate_hook_key(&updated).await.unwrap_err();
    let refusal = client.delete_hook(&updated).await.unwrap_err();
    assert!(!format!("{mismatch:?} {refusal}").contains("private-marker"));
    assert_eq!(http.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn home_reads_one_page_without_marking_anything_seen() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/feed"))
        .and(query_param("after", "a&b"))
        .and(query_param("view", "fixture"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"items":[],"next":"another"})),
        )
        .expect(1)
        .mount(&http)
        .await;
    for (route, response) in [
        (
            "posts/1",
            json!({"post":{"id":"1","content":"private-marker"},"replies":[]}),
        ),
        ("posts/2", json!({"post":{"id":"1"},"replies":[]})),
        ("posts/1/likes", json!([])),
        ("activity", json!([])),
        ("activity/unread", json!(4)),
        ("servers/3/listing", json!({"shown":false})),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/api/v1/{route}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(response))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let home = client.home();
    assert_eq!(
        home.feed::<Value>(Some("fixture"), Some("a&b"))
            .await
            .unwrap()["next"],
        "another"
    );
    let thread = home.post(&id("1")).await.unwrap();
    assert_eq!(thread.post.content.as_deref(), Some("private-marker"));
    assert!(!format!("{thread:?}").contains("private-marker"));
    assert!(home.post(&id("2")).await.is_err());
    assert_eq!(home.likes::<Value>(&id("1")).await.unwrap(), json!([]));
    assert_eq!(home.activity::<Value>(None).await.unwrap(), json!([]));
    assert_eq!(home.unread::<u64>().await.unwrap(), 4);
    assert_eq!(
        client
            .server(&server_id("3"))
            .listing::<Value>()
            .await
            .unwrap()["shown"],
        false
    );
    assert_eq!(http.received_requests().await.unwrap().len(), 7);
}
