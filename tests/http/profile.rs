use serde_json::json;
use torero::prelude::*;
use wiremock::matchers::{body_bytes, body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::contract_client;

#[tokio::test]
async fn built_in_avatar_updates_only_the_bot_avatar() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/me"))
        .and(header("authorization", "Bot contract-token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id":"7","avatar":"old","settings":{}})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/api/v1/me"))
        .and(header("authorization", "Bot contract-token"))
        .and(body_json(json!({"avatar":"star"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let client = contract_client(&server);
    assert_eq!(
        client.profile().await.unwrap().avatar.as_deref(),
        Some("old")
    );
    client
        .update_profile(&ProfilePatch::avatar(Avatar::named("star").unwrap()))
        .await
        .unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn banner_patch_is_scoped_to_the_bot_and_never_replayed() {
    let server = MockServer::start().await;
    let client = contract_client(&server);
    Mock::given(method("PATCH"))
        .and(path("/api/v1/me"))
        .and(body_json(json!({"banner":"u-cover"})))
        .respond_with(ResponseTemplate::new(429))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"7","banner":"u-old"})))
        .expect(1)
        .mount(&server)
        .await;
    let media = Avatar::named("u-cover").unwrap();
    assert!(matches!(
        client.set_profile_banner(&media).await,
        Err(Error::MatadorApi { status: 429, .. })
    ));
    assert_eq!(
        client.profile().await.unwrap().banner.as_deref(),
        Some("u-old")
    );
}

#[tokio::test]
async fn image_upload_is_raw_and_does_not_mutate_the_profile() {
    for (mime, image) in [
        ("image/png", b"\x89PNG\r\n\x1a\n".as_slice()),
        ("image/jpeg", b"\xff\xd8\xff"),
        ("image/gif", b"GIF89a"),
        ("image/webp", b"RIFF1234WEBP"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/media"))
            .and(header("content-type", mime))
            .and(body_bytes(image))
            .respond_with(ResponseTemplate::new(200).set_body_json("u-fixture"))
            .expect(1)
            .mount(&server)
            .await;
        let avatar = contract_client(&server)
            .upload_avatar(image.to_vec())
            .await
            .unwrap();
        assert_eq!(avatar.as_str(), "u-fixture");
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}

#[tokio::test]
async fn refuses_invalid_or_empty_changes_offline() {
    let server = MockServer::start().await;
    let client = contract_client(&server);
    for name in ["", ".", "..", "https://example.org/picture", "bad\nname"] {
        assert!(Avatar::named(name).is_err());
    }
    assert!(matches!(
        client.update_profile(&ProfilePatch::default()).await,
        Err(Error::EmptyProfilePatch)
    ));
    assert!(matches!(
        client.upload_avatar(b"<svg/>".to_vec()).await,
        Err(Error::InvalidMedia)
    ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn refused_profile_edits_are_not_replayed() {
    let server = MockServer::start().await;
    let patch = ProfilePatch {
        presence: Some("idle".into()),
        status: Some("Away".into()),
        ..Default::default()
    };
    Mock::given(method("PATCH"))
        .and(path("/api/v1/me"))
        .and(body_json(json!({"presence":"idle","status":"Away"})))
        .respond_with(ResponseTemplate::new(429))
        .expect(1)
        .mount(&server)
        .await;
    assert!(matches!(
        contract_client(&server).update_profile(&patch).await,
        Err(Error::MatadorApi { status: 429, .. })
    ));
}
