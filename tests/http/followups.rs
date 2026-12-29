use serde_json::json;
use torero::Error;
use torero::components::Card;
use torero::interactions::{InteractionToken, Reply};
use torero::messages::MessagePayload;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer};

use super::fixtures::{contract_client, json_error, json_response, matador_id};

#[tokio::test]
async fn interaction_followups_use_patch_and_delete() {
    let server = MockServer::start().await;
    let route = "/api/v1/interactions/123/interaction-token";
    Mock::given(method("PATCH"))
        .and(path(route))
        .and(header("authorization", "Bot contract-token"))
        .and(body_json(json!({ "content": "Updated." })))
        .respond_with(json_response(200, json!({})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(route))
        .and(header("authorization", "Bot contract-token"))
        .respond_with(json_response(200, json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let client = contract_client(&server);
    let interaction_id = matador_id("123");
    let token = InteractionToken::parse("interaction-token").expect("valid token");
    let response = Reply::public_message("Updated.");

    client
        .edit_interaction_answer(&interaction_id, &token, &response)
        .await
        .expect("interaction answer edited");
    client
        .withdraw_interaction_answer(&interaction_id, &token)
        .await
        .expect("interaction answer withdrawn");
}

#[tokio::test]
async fn channel_messages_use_the_documented_send_edit_and_delete_paths() {
    let server = MockServer::start().await;
    let body = json!({
        "content": "Status",
        "cards": [{ "title": "Build", "fields": [{ "name": "Result", "value": "Green" }] }]
    });
    Mock::given(method("POST"))
        .and(path("/api/v1/channels/456/messages"))
        .and(header("authorization", "Bot contract-token"))
        .and(body_json(body.clone()))
        .respond_with(json_response(200, json!({})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/api/v1/channels/456/messages/789"))
        .and(header("authorization", "Bot contract-token"))
        .and(body_json(body.clone()))
        .respond_with(json_response(200, json!({})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/channels/456/messages/789"))
        .and(header("authorization", "Bot contract-token"))
        .respond_with(json_response(200, json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let client = contract_client(&server);
    let channel_id = matador_id("456");
    let message_id = matador_id("789");
    let payload = message_payload();

    client
        .send_message(&channel_id, &payload)
        .await
        .expect("message sent");
    client
        .edit_message(&channel_id, &message_id, &payload)
        .await
        .expect("message edited");
    client
        .delete_message(&channel_id, &message_id)
        .await
        .expect("message deleted");
}

#[tokio::test]
async fn onboarding_writes_are_single_attempt() {
    let http = MockServer::start().await;
    for (verb, route) in [
        ("PUT", "members/20/roles/3"),
        ("DELETE", "members/20/roles/3"),
        ("POST", "channels"),
        ("POST", "roles"),
    ] {
        Mock::given(method(verb))
            .and(path(format!("/api/v1/servers/10/{route}")))
            .respond_with(json_error(429, "slow_down", "private-marker"))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let id = torero::ids::ServerId::parse("10").unwrap();
    let server = client.server(&id);
    let member = server.member(matador_id("20"));
    let role = matador_id("3");
    assert!(member.grant_role(&role).await.is_err());
    assert!(member.revoke_role(&role).await.is_err());
    assert!(
        server
            .create_channel("chat", torero::resources::ChannelKind::Text)
            .await
            .is_err()
    );
    assert!(
        server
            .create_role("Member", torero::commands::PermissionMask::zero())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn moderation_writes_do_not_replay_or_echo_server_text() {
    let server = MockServer::start().await;
    for (verb, route) in [("DELETE", "members"), ("PUT", "bans"), ("DELETE", "bans")] {
        Mock::given(method(verb))
            .and(path(format!("/api/v1/servers/10/{route}/20")))
            .respond_with(json_error(429, "slow_down", "private-marker"))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = contract_client(&server);
    let server_id = torero::ids::ServerId::parse("10").unwrap();
    let server = client.server(&server_id);
    let member = server.member(matador_id("20"));
    for result in [
        member.kick().await,
        member.ban().await,
        member.unban().await,
    ] {
        assert!(!format!("{:?}", result.unwrap_err()).contains("private-marker"));
    }
}

#[tokio::test]
async fn channel_deletion_never_replays_after_rate_limiting() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/channels/456/messages/789"))
        .respond_with(json_error(429, "slow_down", "private-marker"))
        .expect(1)
        .mount(&server)
        .await;
    let error = contract_client(&server)
        .delete_message(&matador_id("456"), &matador_id("789"))
        .await
        .unwrap_err();
    assert!(!format!("{error:?}").contains("private-marker"));
}

#[tokio::test]
async fn message_creation_does_not_retry_a_non_idempotent_post_after_rate_limiting() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/channels/456/messages"))
        .respond_with(json_error(429, "slow_down", "Slow down"))
        .expect(1)
        .mount(&server)
        .await;

    let error = contract_client(&server)
        .send_message(&matador_id("456"), &message_payload())
        .await
        .expect_err("rate-limited message creation fails without a blind retry");

    assert!(matches!(error, Error::MatadorApi { status: 429, .. }));
}

#[tokio::test]
async fn reflected_message_data_stays_out_of_write_errors() {
    let server = MockServer::start().await;
    for verb in ["POST", "PATCH"] {
        Mock::given(method(verb))
            .respond_with(json_error(403, "private-marker", "message private-marker"))
            .expect(1)
            .mount(&server)
            .await;
    }
    let message = MessagePayload::new("private-marker");
    let client = contract_client(&server);
    let channel = matador_id("3");
    for error in [
        client.send_message(&channel, &message).await.unwrap_err(),
        client
            .edit_message(&channel, &matador_id("2"), &message)
            .await
            .unwrap_err(),
    ] {
        assert!(matches!(error, Error::MatadorApi { status: 403, .. }));
        assert!(!format!("{error} {error:?}").contains("private-marker"));
    }
}

#[tokio::test]
async fn invalid_message_payloads_are_rejected_before_transport() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(json_response(200, json!({})))
        .expect(0)
        .mount(&server)
        .await;
    let mut payload = MessagePayload::new("too many cards");
    for _ in 0..11 {
        payload = payload.with_card(Card::new().title("card"));
    }

    let error = contract_client(&server)
        .send_message(&matador_id("456"), &payload)
        .await
        .expect_err("component ceiling is enforced locally");

    assert!(matches!(
        error,
        Error::InteractionComponentLimit {
            component: "cards",
            ..
        }
    ));
}

fn message_payload() -> MessagePayload {
    MessagePayload::new("Status").with_card(Card::new().title("Build").field("Result", "Green"))
}
