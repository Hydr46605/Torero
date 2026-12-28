use std::sync::Arc;

use reqwest::Url;
use torero::BotToken;
use torero::client::Client;
use torero::ids::{MatadorId, ServerId};
use wiremock::{MockServer, ResponseTemplate};

pub fn contract_client(server: &MockServer) -> Client {
    Client::with_origin(
        Url::parse(&server.uri()).expect("valid mock server URL"),
        Arc::new(BotToken::parse("contract-token").expect("valid token")),
    )
    .expect("valid client")
}

pub fn matador_id(value: &str) -> MatadorId {
    MatadorId::parse(value).expect("valid id")
}

pub fn server_id(value: &str) -> ServerId {
    ServerId::parse(value).expect("valid server id")
}

pub fn json_response(status: u16, body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(body)
}

pub fn json_error(status: u16, code: &str, message: &str) -> ResponseTemplate {
    json_response(
        status,
        serde_json::json!({
            "code": code,
            "message": message
        }),
    )
}
