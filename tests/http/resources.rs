use serde_json::{Value, json};
use torero::prelude::*;
use torero::resources::{ChannelKind, Overwrite, ScheduledEvent, Target};
use wiremock::matchers::{body_bytes, body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id, server_id};

fn route(verb: &'static str, endpoint: &str) -> wiremock::MockBuilder {
    Mock::given(method(verb))
        .and(path(format!("/api/v1{endpoint}")))
        .and(header("authorization", "Bot contract-token"))
}

async fn empty(server: &MockServer, verb: &'static str, endpoint: &str) {
    route(verb, endpoint)
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(server)
        .await;
}

async fn post(server: &MockServer, endpoint: &str, body: Value) {
    route("POST", endpoint)
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id":"42"})))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn create_and_manage_voice_channel() {
    let http = MockServer::start().await;
    post(
        &http,
        "/servers/1/channels",
        json!({"kind":"voice","name":"Studio"}),
    )
    .await;
    route("PATCH", "/channels/42")
        .and(body_json(json!({"topic":"On air"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/channels/42").await;
    let client = contract_client(&http);
    let id = client
        .server(&server_id("1"))
        .create_channel("Studio", ChannelKind::Voice)
        .await
        .unwrap();
    client.channel(&id).set_topic("On air").await.unwrap();
    client.channel(&id).delete().await.unwrap();
}

#[tokio::test]
async fn role_membership_stays_in_scope_and_serializes_large_masks_as_text() {
    let http = MockServer::start().await;
    post(
        &http,
        "/servers/9/roles",
        json!({"name":"Host","permissions":u64::MAX.to_string()}),
    )
    .await;
    for verb in ["PUT", "DELETE"] {
        empty(&http, verb, "/servers/9/members/1/roles/42").await;
    }
    route("PATCH", "/servers/9/roles/42")
        .and(body_json(json!({"name":"Guest"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/servers/9/roles/42").await;
    let client = contract_client(&http);
    let id = server_id("9");
    let server = client.server(&id);
    let role = server
        .create_role("Host", PermissionMask::from_bits(u64::MAX))
        .await
        .unwrap();
    let person = server.member(matador_id("1"));
    person.grant_role(&role).await.unwrap();
    person.revoke_role(&role).await.unwrap();
    server.rename_role(&role, "Guest").await.unwrap();
    server.delete_role(&role).await.unwrap();
}

#[tokio::test]
async fn moderation_endpoints_distinguish_kick_from_ban() {
    let http = MockServer::start().await;
    empty(&http, "DELETE", "/servers/1/members/8").await;
    empty(&http, "PUT", "/servers/1/bans/8").await;
    empty(&http, "DELETE", "/servers/1/bans/8").await;
    let client = contract_client(&http);
    let id = server_id("1");
    let server = client.server(&id);
    let member = server.member(matador_id("8"));
    member.kick().await.unwrap();
    member.ban().await.unwrap();
    member.unban().await.unwrap();
}

#[tokio::test]
async fn channel_permissions_require_non_overlapping_masks() {
    let http = MockServer::start().await;
    let who = Target::Member(matador_id("8"));
    let mask = PermissionMask::from_bits(4);
    assert!(Overwrite::new(who.clone(), mask, mask).is_err());
    let rule = Overwrite::new(who, mask, PermissionMask::zero()).unwrap();
    route("PUT", "/channels/7/overwrites/8")
        .and(body_json(
            json!({"target":"8","member":true,"allow":"4","deny":"0"}),
        ))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/channels/7/overwrites/8").await;
    let client = contract_client(&http);
    let id = matador_id("7");
    client.channel(&id).set_overwrite(&rule).await.unwrap();
    client
        .channel(&id)
        .delete_overwrite(&matador_id("8"))
        .await
        .unwrap();
}

#[tokio::test]
async fn event_schedule_uses_unix_seconds_and_explicit_attendance() {
    let http = MockServer::start().await;
    let body = json!({"name":"Show","place":"Studio","starts":100,"ends":200});
    post(&http, "/servers/1/events", body.clone()).await;
    route("PUT", "/servers/1/events/2")
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/servers/1/events/2").await;
    for verb in ["PUT", "DELETE"] {
        empty(&http, verb, "/servers/1/events/2/going").await;
    }
    let client = contract_client(&http);
    let id = server_id("1");
    let server = client.server(&id);
    let event = ScheduledEvent::new("Show", "Studio", 100..200).unwrap();
    server.schedule(&event).await.unwrap();
    let event_id = matador_id("2");
    server.replace_event(&event_id, &event).await.unwrap();
    for going in [true, false] {
        server.set_attendance(&event_id, going).await.unwrap();
    }
    server.cancel_event(&event_id).await.unwrap();
}

#[tokio::test]
async fn thread_sources_use_distinct_payloads() {
    let http = MockServer::start().await;
    post(
        &http,
        "/channels/1/threads",
        json!({"name":"Topic","first":{"content":"Hi"}}),
    )
    .await;
    post(
        &http,
        "/channels/1/messages/3/thread",
        json!({"name":"Discuss"}),
    )
    .await;
    route("GET", "/channels/1/threads")
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{"id":"42","name":"Topic"}])))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let id = matador_id("1");
    let channel = client.channel(&id);
    let thread = channel
        .start_thread("Topic", &MessagePayload::new("Hi"))
        .await
        .unwrap();
    assert_eq!(thread, channel.threads().await.unwrap()[0].id);
    channel
        .thread_from_message(&matador_id("3"), "Discuss")
        .await
        .unwrap();
}

#[tokio::test]
async fn leaving_a_thread_does_not_delete_it() {
    let http = MockServer::start().await;
    for verb in ["PUT", "DELETE"] {
        empty(&http, verb, "/threads/9/me").await;
    }
    route("PATCH", "/threads/9")
        .and(body_json(json!({"name":"News"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/threads/9").await;
    let client = contract_client(&http);
    let id = matador_id("9");
    let thread = client.thread(&id);
    thread.join().await.unwrap();
    thread.rename("News").await.unwrap();
    thread.leave().await.unwrap();
    thread.delete().await.unwrap();
}

#[tokio::test]
async fn audio_uploads_are_bound_to_the_destination_channel() {
    let http = MockServer::start().await;
    route("POST", "/channels/5/files")
        .and(header("content-type", "audio/ogg"))
        .and(query_param("name", "test & 1.ogg"))
        .and(body_bytes(b"OggS".as_slice()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"8"})))
        .expect(1)
        .mount(&http)
        .await;
    post(&http, "/channels/5/messages", json!({"files":["8"]})).await;
    let client = contract_client(&http);
    let id = matador_id("5");
    let file = client
        .channel(&id)
        .upload("test & 1.ogg", b"OggS".to_vec())
        .await
        .unwrap();
    let message = MessagePayload::default().with_file(file);
    assert!(matches!(
        client.edit_message(&id, &matador_id("7"), &message).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        client.send_message(&matador_id("6"), &message).await,
        Err(Error::InvalidInput(_))
    ));
    client.send_message(&id, &message).await.unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn malformed_resources_fail_without_a_request() {
    let http = MockServer::start().await;
    let client = contract_client(&http);
    assert!(
        client
            .channel(&matador_id("1"))
            .upload("../private", vec![1])
            .await
            .is_err()
    );
    assert!(
        client
            .channel(&matador_id("1"))
            .upload("empty.wav", vec![])
            .await
            .is_err()
    );
    assert!(
        client
            .server(&server_id("1"))
            .create_channel(" ", ChannelKind::Text)
            .await
            .is_err()
    );
    assert!(ScheduledEvent::new("A", "B", 1..1).is_err());
    assert!(http.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn pinned_announcement_can_be_published_without_its_previews() {
    let http = MockServer::start().await;
    route("GET", "/channels/1/pins")
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!([{"channel_id":"1","id":"7"}])),
        )
        .expect(1)
        .mount(&http)
        .await;
    empty(&http, "DELETE", "/channels/1/messages/7/previews").await;
    empty(&http, "POST", "/channels/1/messages/7/publish").await;
    let client = contract_client(&http);
    let id = matador_id("1");
    let channel = client.channel(&id);
    let pins = channel.pins().await.unwrap();
    channel.remove_previews(&pins[0].id).await.unwrap();
    channel.publish(&pins[0].id).await.unwrap();
}

#[tokio::test]
async fn adding_one_command_never_replaces_the_catalog() {
    let http = MockServer::start().await;
    route("POST", "/apps/1/commands")
        .and(query_param("server", "3"))
        .and(body_json(json!({"name":"check","about":"Test"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    contract_client(&http)
        .create_command(
            &matador_id("1"),
            &Command::chat("check", "Test"),
            &Scope::Server(server_id("3")),
        )
        .await
        .unwrap();
}
