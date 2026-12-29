use serde_json::{Value, json};
use torero::Error;
use torero::profile::Avatar;
use torero::resources::Invite;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, json_error, json_response, matador_id};

#[tokio::test]
async fn files_use_one_encoded_segment_and_an_explicit_byte_limit() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"private".to_vec()))
        .expect(2)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let id = matador_id("27");
    let file = client.download_file(&id, "a #?.txt", 7).await.unwrap();
    assert_eq!(file.as_ref(), b"private");
    assert!(!format!("{file:?}").contains("private"));
    let media = Avatar::named("u-thumb").unwrap();
    let failure = client.download_media(&media, 6).await.unwrap_err();
    assert!(matches!(failure, Error::ResponseBodyTooLarge { limit: 6 }));
    let requests = http.received_requests().await.unwrap();
    assert_eq!(requests[0].url.path(), "/api/v1/files/27/a%20%23%3F.txt");
    assert_eq!(requests[0].url.query(), None);
    assert_eq!(requests[1].url.path(), "/api/v1/media/thumb");
}

#[tokio::test]
async fn invalid_file_inputs_never_reach_http() {
    let http = MockServer::start().await;
    let client = contract_client(&http);
    for (name, limit) in [
        ("../file", 42),
        ("..", 20),
        ("a\\b", 1),
        ("file", 0),
        ("file", 25_000_001),
    ] {
        assert!(
            client
                .download_file(&matador_id("5"), name, limit)
                .await
                .is_err()
        );
    }
    for name in ["u-", "u-.", "u-.."] {
        assert!(
            client
                .download_media(&Avatar::named(name).unwrap(), 128)
                .await
                .is_err()
        );
    }
    assert!(http.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn binary_downloads_do_not_follow_redirects_or_repeat_server_text() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/files/1/private-marker"))
        .respond_with(
            json_error(302, "private-code", "private-marker").insert_header("Location", "/other"),
        )
        .expect(1)
        .mount(&http)
        .await;
    let error = contract_client(&http)
        .download_file(&matador_id("1"), "private-marker", 1024)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::MatadorApi { status: 302, .. }));
    assert!(!format!("{error} {error:?}").contains("private-"));
    assert_eq!(http.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn preview_an_invite_and_read_a_public_bot_card_without_joining() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/bots/7/card"))
        .respond_with(json_response(200, json!({"name":"Test"})))
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/invites/private-marker"))
        .respond_with(json_error(403, "denied", "private-marker"))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let invite = Invite::parse("private-marker").unwrap();
    assert_eq!(
        client.bot_card::<Value>(&matador_id("7")).await.unwrap()["name"],
        "Test"
    );
    let error = client.invite_info::<Value>(&invite).await.unwrap_err();
    assert!(!format!("{invite:?} {error} {error:?}").contains("private-marker"));
    assert!(Invite::parse("..").is_err());
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}
