use torero::BotToken;
use torero::ids::{MatadorId, ServerId};
use torero::interactions::InteractionToken;

#[test]
fn matador_ids_accept_the_u64_ceiling() {
    let id = MatadorId::parse("18446744073709551615").expect("maximum u64 id");

    assert_eq!(id.as_str(), "18446744073709551615");
}

#[test]
fn decimal_ids_preserve_padding_and_wire_types() {
    let padded = "00000000000000000001";
    let id: MatadorId = serde_json::from_str(&format!("\"{padded}\"")).unwrap();
    assert_ne!(id, MatadorId::parse("1").unwrap());
    assert_eq!(serde_json::to_value(&id).unwrap(), padded);
    assert_eq!(String::from(id), padded);
    assert!(serde_json::from_str::<MatadorId>("1").is_err());
    assert!(MatadorId::parse(&format!("0{padded}")).is_err());
}

#[test]
fn matador_ids_reject_values_beyond_u64() {
    assert!(MatadorId::parse("18446744073709551616").is_err());
}

#[test]
fn matador_ids_reject_signs_and_empty_values() {
    assert!(MatadorId::parse("+123").is_err());
    assert!(MatadorId::parse("").is_err());
}

#[test]
fn server_ids_validate_the_same_wire_boundary_as_matador_ids() {
    assert!(ServerId::parse("18446744073709551615").is_ok());
    assert!(ServerId::parse("18446744073709551616").is_err());
    assert!(ServerId::parse("server-one").is_err());
}

#[test]
fn server_ids_serialize_as_strings_and_reject_invalid_wire_values() {
    let server_id = ServerId::parse("123").expect("valid server id");
    let encoded = serde_json::to_value(&server_id).expect("server id serializes");

    assert_eq!(encoded, serde_json::json!("123"));
    assert!(serde_json::from_value::<ServerId>(serde_json::json!("bad")).is_err());
}

#[test]
fn bot_tokens_are_redacted_in_debug_output() {
    let token = BotToken::parse("secret-bot-token").expect("valid token");

    assert_eq!(format!("{token:?}"), "BotToken(<redacted>)");
}

#[test]
fn interaction_tokens_reject_control_characters() {
    assert!(InteractionToken::parse("first\nsecond").is_err());
    assert!(InteractionToken::parse(".").is_err());
    assert!(InteractionToken::parse("..").is_err());
}

#[test]
fn bot_tokens_reject_edge_whitespace() {
    assert!(BotToken::parse(" secret-bot-token").is_err());
    assert!(BotToken::parse("secret-bot-token ").is_err());
}

#[test]
fn invalid_matador_id_errors_do_not_echo_untrusted_input() {
    let error = MatadorId::parse("12\n34").expect_err("invalid id rejected");

    assert!(!format!("{error}").contains("12\n34"));
}
