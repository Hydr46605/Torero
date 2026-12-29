use serde_json::json;
use torero::voice::{Seat, VoicePatch};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id};

#[tokio::test]
async fn update_call_omits_unspecified_flags_and_scopes_moderation() {
    let http = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/api/v1/voice"))
        .and(body_json(json!({"mute":false,"hand":true})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "user_id":"2","channel_id":"3","seat":17,"mute":false,"hand":true
        })))
        .expect(1)
        .mount(&http)
        .await;
    for body in [json!({"channel_id":"4"}), json!({"speaker":false})] {
        Mock::given(method("PATCH"))
            .and(path("/api/v1/channels/3/voice/2"))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let voice = client.voice();
    let channel = matador_id("3");
    let person = matador_id("2");
    assert!(voice.update(&VoicePatch::default()).await.is_err());
    assert!(
        voice
            .move_member(&channel, &person, &channel)
            .await
            .is_err()
    );
    assert!(http.received_requests().await.unwrap().is_empty());
    let state = voice
        .update(&VoicePatch {
            mute: Some(false),
            hand: Some(true),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(state.seat, Seat(17));
    assert_eq!(
        (state.mute, state.hand, state.deaf),
        (Some(false), Some(true), None)
    );
    voice
        .move_member(&channel, &person, &matador_id("4"))
        .await
        .unwrap();
    voice.set_speaker(&channel, &person, false).await.unwrap();
}

#[tokio::test]
async fn signaling_is_available_without_the_media_stack() {
    let http = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/voice/1"))
        .and(body_json(json!({"offer":"v=0\r\n"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "answer":"fixture-answer", "state":{"seat":123}
        })))
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/voice"))
        .and(query_param("seat", "123"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let session = client
        .voice()
        .join(&matador_id("1"), "v=0\r\n")
        .await
        .unwrap();
    assert_eq!(session.answer(), "fixture-answer");
    assert!(!format!("{session:?}").contains("fixture-answer"));
    client.voice().leave(session.seat()).await.unwrap();
}

#[tokio::test]
async fn never_replay_offers_or_echo_sdp_from_errors() {
    let http = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/voice/1"))
        .respond_with(ResponseTemplate::new(429).set_body_json(json!({
            "message":"fixture-sdp", "code":"fixture-sdp"
        })))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let id = matador_id("1");
    assert!(client.voice().join(&id, "").await.is_err());
    let err = client
        .voice()
        .join(&id, "v=0\r\nfixture-sdp")
        .await
        .unwrap_err();
    assert!(!format!("{err:?} {err}").contains("fixture-sdp"));
}

#[tokio::test]
async fn ring_decline_and_moderation_are_explicit_actions() {
    let http = MockServer::start().await;
    for (verb, route) in [("POST", "ring"), ("DELETE", "ring"), ("DELETE", "voice/8")] {
        Mock::given(method(verb))
            .and(path(format!("/api/v1/channels/7/{route}")))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let id = matador_id("7");
    client.voice().ring(&id).await.unwrap();
    client.voice().decline_ring(&id).await.unwrap();
    client
        .voice()
        .disconnect(&id, &matador_id("8"))
        .await
        .unwrap();
}
