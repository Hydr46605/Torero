use serde_json::json;
use torero::prelude::*;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, json_response, matador_id, server_id};

fn request(verb: &'static str, route: &str) -> wiremock::MockBuilder {
    Mock::given(method(verb)).and(path(format!("/api/v1{route}")))
}

async fn accept(server: &MockServer, request: wiremock::MockBuilder) {
    request
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn polls_preserve_order_and_zero_based_votes() {
    let http = MockServer::start().await;
    let poll = Poll::new("Next?", &["Talk", "Break"], 1).unwrap();
    let payload = MessagePayload::default().with_poll(poll);
    accept(
        &http,
        request("POST", "/channels/9/messages").and(body_json(json!(
            {"poll":{"question":"Next?","choices":["Talk","Break"],"hours":1}}
        ))),
    )
    .await;
    accept(
        &http,
        request("PUT", "/channels/9/messages/2/votes").and(body_json(json!({"choices":[0]}))),
    )
    .await;
    let client = contract_client(&http);
    let channel = matador_id("9");
    client.send_message(&channel, &payload).await.unwrap();
    client
        .channel(&channel)
        .vote(&matador_id("2"), &[0])
        .await
        .unwrap();
}

#[tokio::test]
async fn ambiguous_selection_and_destination_lists_do_not_get_sent() {
    let http = MockServer::start().await;
    let client = contract_client(&http);
    let duplicate = [matador_id("3"), matador_id("3")];
    let channel = client.channel(&duplicate[0]);
    assert!(Poll::new("Name", &["A", " A"], 1).is_err());
    assert!(Poll::new("Name", &["A", "B"], 0).is_err());
    assert!(channel.vote(&duplicate[0], &[0, 0]).await.is_err());
    assert!(channel.forward(&duplicate[0], &duplicate).await.is_err());
    assert!(channel.follow_into(&duplicate[0]).await.is_err());
    assert!(client.open_dm(&[]).await.is_err());
    assert!(client.open_dm(&duplicate).await.is_err());
    assert!(channel.search(" ", None).await.is_err());
    assert!(http.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn search_encodes_query_in_one_channel_and_preserves_cursor() {
    let http = MockServer::start().await;
    request("GET", "/search")
        .and(query_param("q", "a & b?"))
        .and(query_param("channel", "3"))
        .and(query_param("before", "9"))
        .respond_with(json_response(
            200,
            json!([
                {"channel_id":"3","id":"6"}
            ]),
        ))
        .expect(1)
        .mount(&http)
        .await;
    accept(
        &http,
        request("POST", "/channels/3/messages/6/forward").and(body_json(json!({"to":["7","8"]}))),
    )
    .await;
    accept(
        &http,
        request("POST", "/channels/3/follow").and(body_json(json!({"target":"7"}))),
    )
    .await;
    let client = contract_client(&http);
    let id = matador_id("3");
    let channel = client.channel(&id);
    let page = channel
        .search("a & b?", Some(&matador_id("9")))
        .await
        .unwrap();
    channel
        .forward(&page[0].id, &[matador_id("7"), matador_id("8")])
        .await
        .unwrap();
    channel.follow_into(&matador_id("7")).await.unwrap();
}

#[tokio::test]
async fn group_membership_never_rings_or_messages_people() {
    let http = MockServer::start().await;
    request("POST", "/dms")
        .and(body_json(json!({"users":["1","2"]})))
        .respond_with(json_response(201, json!({"id":"3"})))
        .expect(1)
        .mount(&http)
        .await;
    for verb in ["PUT", "DELETE"] {
        accept(&http, request(verb, "/dms/3/users/4")).await;
    }
    accept(&http, request("DELETE", "/dms/3")).await;
    let client = contract_client(&http);
    let id = client
        .open_dm(&[matador_id("1"), matador_id("2")])
        .await
        .unwrap();
    let dm = client.dm(&id);
    dm.add_person(&matador_id("4")).await.unwrap();
    dm.remove_person(&matador_id("4")).await.unwrap();
    dm.leave().await.unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn invites_redact_codes_and_reflected_error_bodies() {
    let http = MockServer::start().await;
    let fixture = json!({"code":"fixture-invite"});
    request("GET", "/servers/2/invites")
        .respond_with(json_response(200, json!([fixture])))
        .expect(1)
        .mount(&http)
        .await;
    request("POST", "/servers/2/invites")
        .respond_with(json_response(201, fixture))
        .expect(1)
        .mount(&http)
        .await;
    request("DELETE", "/invites/fixture-invite")
        .respond_with(json_response(
            403,
            json!({
                "message":"fixture-invite","code":"fixture-invite"
            }),
        ))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let id = server_id("2");
    let scope = client.server(&id);
    let invites = scope.invites().await.unwrap();
    let invite = scope.create_invite().await.unwrap();
    assert_eq!(invite.code(), invites[0].code());
    let error = client.revoke_invite(&invite).await.unwrap_err();
    assert!(!format!("{invite:?}{error}{error:?}").contains(invite.code()));
}

#[tokio::test]
async fn malformed_invite_codes_cannot_be_used_as_path_segments() {
    for code in ["", ".", "..", "line\nbreak"] {
        assert!(serde_json::from_value::<torero::resources::Invite>(json!({"code":code})).is_err());
    }
}

#[tokio::test]
async fn hook_metadata_does_not_retain_secrets() {
    let http = MockServer::start().await;
    request("GET", "/servers/2/hooks")
        .respond_with(json_response(
            200,
            json!([
                {"name":"News","id":"9","channel_id":"3","key":"private-value"}
            ]),
        ))
        .expect(1)
        .mount(&http)
        .await;
    let hooks = contract_client(&http)
        .server(&server_id("2"))
        .hooks()
        .await
        .unwrap();
    assert_eq!(hooks[0].channel_id.as_str(), "3");
    assert!(!format!("{hooks:?}").contains("private-value"));
}

#[tokio::test]
async fn emoji_use_uploaded_media_without_changing_profile() {
    let http = MockServer::start().await;
    request("POST", "/media")
        .respond_with(json_response(201, json!("picture")))
        .expect(1)
        .mount(&http)
        .await;
    accept(
        &http,
        request("POST", "/servers/1/emoji")
            .and(body_json(json!({"name":"hello","picture":"picture"}))),
    )
    .await;
    accept(&http, request("DELETE", "/servers/1/emoji/3")).await;
    let client = contract_client(&http);
    let id = server_id("1");
    let server = client.server(&id);
    let picture = client
        .upload_avatar(b"GIF89a-example".to_vec())
        .await
        .unwrap();
    server.add_emoji("hello", &picture).await.unwrap();
    server.delete_emoji(&matador_id("3")).await.unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 3);
}
