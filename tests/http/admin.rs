use serde_json::json;
use torero::prelude::*;
use torero::resources::{ChannelPlacement, RolePatch};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::{contract_client, matador_id as id, server_id};

#[tokio::test]
async fn patches_omit_unset_fields_and_keep_decimal_permissions() {
    let http = MockServer::start().await;
    for (route, body) in [
        ("servers/1", json!({"name":"Studio"})),
        ("channels/2", json!({"name":"music"})),
        ("servers/1/members/3", json!({"nick":"Sam"})),
        (
            "servers/1/roles/4",
            json!({"permissions":"0","mentionable":false}),
        ),
    ] {
        Mock::given(method("PATCH"))
            .and(path(format!("/api/v1/{route}")))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let key = server_id("1");
    let server = client.server(&key);
    server.rename("Studio").await.unwrap();
    client.channel(&id("2")).rename("music").await.unwrap();
    server.member(id("3")).set_nickname("Sam").await.unwrap();
    server
        .edit_role(
            &id("4"),
            &RolePatch {
                permissions: Some(PermissionMask::zero()),
                mentionable: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(
        server
            .edit_role(&id("4"), &RolePatch::default())
            .await
            .is_err()
    );
    assert_eq!(http.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn reorder_validates_the_complete_tree_before_sending_once() {
    let http = MockServer::start().await;
    for (route, body) in [
        (
            "channels",
            json!([{"id":"9","parent_id":null},{"id":"7","parent_id":"9"}]),
        ),
        ("roles", json!(["3", "1"])),
    ] {
        Mock::given(method("PUT"))
            .and(path(format!("/api/v1/servers/1/{route}")))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(429))
            .expect(1)
            .mount(&http)
            .await;
    }
    let client = contract_client(&http);
    let key = server_id("1");
    let server = client.server(&key);
    let row = |s: &str, p: Option<&str>| ChannelPlacement {
        id: id(s),
        parent_id: p.map(id),
    };
    for bad in [
        vec![],
        vec![row("7", Some("9"))],
        vec![row("7", None), row("7", None)],
        vec![row("7", Some("7"))],
        vec![
            row("1", Some("2")),
            row("2", Some("3")),
            row("3", Some("1")),
        ],
    ] {
        assert!(server.reorder_channels(&bad).await.is_err());
    }
    assert!(server.reorder_roles(&[id("7"), id("7")]).await.is_err());
    assert!(http.received_requests().await.unwrap().is_empty());
    assert!(matches!(
        server
            .reorder_channels(&[row("9", None), row("7", Some("9"))])
            .await,
        Err(Error::MatadorApi { status: 429, .. })
    ));
    assert!(matches!(
        server.reorder_roles(&[id("3"), id("1")]).await,
        Err(Error::MatadorApi { status: 429, .. })
    ));
}

#[tokio::test]
async fn filter_edits_keep_unrecognized_fields_and_cannot_cross_servers() {
    let http = MockServer::start().await;
    let route = "/api/v1/servers/1/filters";
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"words":["private-marker"],"future":{"level":4}})),
        )
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("PUT"))
        .and(path(route))
        .and(body_json(json!({"words":[],"future":{"level":4}})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    let client = contract_client(&http);
    let key = server_id("1");
    let server = client.server(&key);
    let mut settings = server.filter_settings().await.unwrap();
    assert!(!format!("{settings:?}").contains("private-marker"));
    assert!(settings.replace("future", json!(false)).is_err());
    assert!(settings.replace("words", json!(false)).is_err());
    settings.replace("words", json!([])).unwrap();
    assert!(
        client
            .server(&server_id("2"))
            .replace_filters(&settings)
            .await
            .is_err()
    );
    server.replace_filters(&settings).await.unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}
