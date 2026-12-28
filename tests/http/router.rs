#![cfg(feature = "runtime")]

use serde_json::json;
use torero::events::InteractionEvent;
use torero::prelude::*;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::contract_client;

fn event(kind: &str, name: &str) -> InteractionEvent {
    serde_json::from_value(json!({
        "id":"3", "token":"fixture", "kind":kind, "name":name,
        "options":{"topic":"Rust","flag":true,"number":4,"person":"7"}
    }))
    .unwrap()
}

async fn answer(router: &Router, kind: &str, name: &str) -> Reply {
    router.route(&event(kind, name)).await.unwrap().unwrap()
}

#[tokio::test]
async fn duplicate_route_is_atomic_and_kinds_do_not_shadow_each_other() {
    let mut router = Router::new();
    let command = Command::chat("who", "Lookup");
    router
        .command(command.clone(), |_| async {
            Ok(Reply::private_message("chat"))
        })
        .unwrap();
    let duplicate = router.command(command, |_| async { Ok(Reply::public_message("wrong")) });
    assert!(matches!(duplicate, Err(Error::DuplicateRoute { .. })));
    router
        .command(Command::person("who", "Details"), |_| async {
            Ok(Reply::private_message("person"))
        })
        .unwrap();
    assert_eq!(router.commands().len(), 2);
    assert_eq!(answer(&router, "chat", "who").await.content(), Some("chat"));
    assert_eq!(
        answer(&router, "person", "who").await.content(),
        Some("person")
    );
    assert!(
        router
            .route(&event("message", "who"))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn only_component_routes_fall_back_to_a_prefix() {
    let mut router = Router::new();
    router
        .button("vote", |ctx| async move {
            Ok(Reply::private_message(
                ctx.component_argument().unwrap_or("missing"),
            ))
        })
        .unwrap();
    router
        .button("vote:stop", |_| async {
            Ok(Reply::private_message("closed"))
        })
        .unwrap();
    router
        .suggest("vote", |_| async { Ok(Reply::suggestions(["yes"])) })
        .unwrap();
    assert_eq!(
        answer(&router, "button", "vote:x:42").await.content(),
        Some("x:42")
    );
    assert_eq!(
        answer(&router, "button", "vote:stop").await.content(),
        Some("closed")
    );
    assert!(
        router
            .route(&event("suggest", "vote:x"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        router
            .route(&event("menu", "vote:stop"))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn normalized_fields_reach_form_and_menu_handlers() {
    let mut router = Router::new();
    router
        .form("edit", |ctx| async move {
            assert_eq!(ctx.flag_option("flag"), Some(true));
            assert_eq!(ctx.number_option("number"), Some(4.0));
            assert_eq!(
                ctx.matador_id_option("person")?,
                Some(MatadorId::parse("7")?)
            );
            Ok(Reply::private_message(ctx.text_option("topic").unwrap()))
        })
        .unwrap();
    router
        .menu("edit", |_| async { Ok(Reply::private_message("menu")) })
        .unwrap();
    assert_eq!(
        answer(&router, "form", "edit:7").await.content(),
        Some("Rust")
    );
    assert_eq!(
        answer(&router, "menu", "edit:7").await.content(),
        Some("menu")
    );
}

#[tokio::test]
async fn invalid_catalog_cannot_clear_commands() {
    let http = MockServer::start().await;
    let mut router = Router::new();
    let command = Command::chat("send", "Publish")
        .with_option(CommandOption::text("text"))
        .with_option(CommandOption::text("text"));
    assert!(matches!(
        router.command(command, |_| async { Ok(Reply::working()) }),
        Err(Error::InvalidCommand)
    ));
    let bot = Bot::new(contract_client(&http), router);
    assert!(matches!(
        bot.replace_commands(Scope::Global).await,
        Err(Error::EmptyCatalog)
    ));
    bot.run_until(std::future::ready(())).await.unwrap();
    assert!(http.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn deploy_one_route_by_kind_without_replacing_the_catalog() {
    let http = MockServer::start().await;
    let mut router = Router::new();
    router
        .command(Command::person("who", "Profile"), |_| async {
            Ok(Reply::working())
        })
        .unwrap();
    router
        .chat("who", "Lookup", |_| async { Ok(Reply::working()) })
        .unwrap();
    let bot = Bot::new(contract_client(&http), router);
    let scope = Scope::Server(ServerId::parse("8").unwrap());
    assert!(
        bot.create_command(CommandKind::Message, "who", scope.clone())
            .await
            .is_err()
    );
    assert!(http.received_requests().await.unwrap().is_empty());
    Mock::given(method("GET"))
        .and(path("/api/v1/bot"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"9"})))
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/apps/9/commands"))
        .and(query_param("server", "8"))
        .and(body_json(json!({"name":"who","about":"Lookup"})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    bot.create_command(CommandKind::Chat, "who", scope)
        .await
        .unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn scoped_replacement_uses_only_declared_commands() {
    let http = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/bot"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"123"})))
        .expect(1)
        .mount(&http)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/apps/123/commands"))
        .and(query_param("server", "8"))
        .and(body_json(json!([{"name":"ping","about":"Check"}])))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&http)
        .await;
    let mut router = Router::new();
    router
        .command(Command::chat("ping", "Check"), |_| async {
            Ok(Reply::working())
        })
        .unwrap();
    router
        .button("control", |_| async { Ok(Reply::working()) })
        .unwrap();
    Bot::new(contract_client(&http), router)
        .replace_commands(Scope::Server(ServerId::parse("8").unwrap()))
        .await
        .unwrap();
    assert_eq!(http.received_requests().await.unwrap().len(), 2);
}
