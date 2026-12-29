use serde_json::json;
use torero::events::{
    GatewayEvent, InteractionKind, InteractionOptionValue, MAX_INTERACTION_ITEMS,
    parse_gateway_event, parse_with_activity_filter,
};
use torero::interactions::InteractionToken;

#[test]
fn filters_cannot_bypass_interaction_limits_or_remove_ready() {
    let skip: fn(&str) -> bool = |_| false;
    assert!(matches!(
        parse_with_activity_filter(r#"{"t":"READY","d":{"servers":[]}}"#, skip),
        Ok(GatewayEvent::Ready(_))
    ));
    let mut frame = json!({"t":"INTERACTION","d":{"id":"42","token":"fixture",
        "values":vec!["";MAX_INTERACTION_ITEMS]}});
    assert!(matches!(
        parse_with_activity_filter(&frame.to_string(), skip),
        Ok(GatewayEvent::Interaction(_))
    ));
    frame["d"]["values"]
        .as_array_mut()
        .unwrap()
        .push(json!("extra"));
    assert!(parse_with_activity_filter(&frame.to_string(), skip).is_err());
    frame["d"]["values"] = json!([]);
    frame["d"]["options"] = (0..=MAX_INTERACTION_ITEMS)
        .map(|n| (n.to_string(), serde_json::Value::Null))
        .collect::<serde_json::Map<_, _>>()
        .into();
    assert!(parse_gateway_event(&frame.to_string()).is_err());
    let value = InteractionOptionValue::Text("never-print".to_owned());
    assert!(!format!("{value:?}").contains("never-print"));
}

#[test]
fn parses_ready_events() {
    let event = parse_gateway_event(r#"{"t":"READY","d":{"servers":[]}}"#).expect("valid event");

    assert_eq!(event, GatewayEvent::Ready(Default::default()));
}

#[test]
fn ready_events_keep_only_visible_server_ids() {
    let event = parse_gateway_event(
        r#"{"t":"READY","d":{"servers":[{"id":"2","name":"two","members":[],"channels":[]},{"id":"1","name":"one"},{"id":"2"}]}}"#,
    )
    .expect("valid READY");

    let GatewayEvent::Ready(ready) = event else {
        panic!("expected READY");
    };
    let mut server_ids: Vec<_> = ready.server_ids().iter().map(|id| id.as_str()).collect();
    server_ids.sort_unstable();
    assert_eq!(server_ids, ["1", "2"]);
    assert!(!format!("{ready:?}").contains("two"));
}

#[test]
fn parses_server_lifecycle_ids_from_supported_shapes() {
    for payload in [
        r#""123""#,
        r#"{"id":"123"}"#,
        r#"{"server_id":"123"}"#,
        r#"{"id":false,"server_id":"123"}"#,
        r#"{"server":"123"}"#,
        r#"{"server":{"id":"123"}}"#,
        r#"{"server":{"server":{"id":"123"}}}"#,
    ] {
        let text = format!(r#"{{"t":"SERVER_CREATE","d":{payload}}}"#);
        let event = parse_gateway_event(&text).expect("valid lifecycle event");

        let GatewayEvent::ServerCreated(server_id) = event else {
            panic!("expected SERVER_CREATE");
        };
        assert_eq!(server_id.as_str(), "123");
    }
}

#[test]
fn parses_server_delete_ids() {
    let event =
        parse_gateway_event(r#"{"t":"SERVER_DELETE","d":"123"}"#).expect("valid SERVER_DELETE");

    assert!(matches!(event, GatewayEvent::ServerDeleted(server_id) if server_id.as_str() == "123"));
}

#[test]
fn ignores_unknown_or_invalid_server_lifecycle_shapes() {
    for payload in [
        r#"{"unexpected":true}"#,
        r#""not-an-id""#,
        r#"{"server":{"unexpected":true}}"#,
        r#"{"server":{"server":{"server":{"id":"123"}}}}"#,
    ] {
        let create = format!(r#"{{"t":"SERVER_CREATE","d":{payload}}}"#);
        let delete = format!(r#"{{"t":"SERVER_DELETE","d":{payload}}}"#);

        assert_eq!(
            parse_gateway_event(&create).expect("valid JSON"),
            GatewayEvent::Ignored
        );
        assert_eq!(
            parse_gateway_event(&delete).expect("valid JSON"),
            GatewayEvent::Ignored
        );
    }
}

#[test]
fn lifecycle_events_without_payload_stay_ignored() {
    for event_type in ["SERVER_CREATE", "SERVER_DELETE"] {
        let text = format!(r#"{{"t":"{event_type}"}}"#);

        assert_eq!(
            parse_gateway_event(&text).expect("valid event type"),
            GatewayEvent::Ignored
        );
    }
}

#[test]
fn server_update_events_report_the_server() {
    let event = parse_gateway_event(r#"{"t":"SERVER_UPDATE","d":{"id":"123"}}"#)
        .expect("valid SERVER_UPDATE");

    assert!(matches!(event, GatewayEvent::ServerUpdated(id) if id.as_str()=="123"));
}

#[test]
fn ignores_messages_without_a_channel_id() {
    let event =
        parse_gateway_event(r#"{"t":"MESSAGE_CREATE","d":{"id":"1"}}"#).expect("valid event");

    assert_eq!(event, GatewayEvent::Ignored);
}

#[test]
fn edited_messages_can_omit_their_text() {
    let event =
        parse_gateway_event(r#"{"t":"MESSAGE_UPDATE","d":{"id":"3","channel_id":"5"}}"#).unwrap();
    let GatewayEvent::MessageUpdated(message) = event else {
        panic!("expected an edit")
    };
    assert_eq!(message.channel_id.as_str(), "5");
    assert!(message.content.is_none());
}

#[test]
fn parses_interaction_events() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"chat","name":"ping"}}"#,
    )
    .expect("valid event");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert_eq!(interaction.id.as_str(), "123");
    assert_eq!(
        interaction.token,
        InteractionToken::parse("token-one").unwrap()
    );
    assert_eq!(interaction.kind, Some(InteractionKind::Chat));
    assert_eq!(interaction.name.as_deref(), Some("ping"));
}

#[test]
#[cfg(feature = "interaction-permissions")]
fn only_decimal_top_level_interaction_permissions_are_exposed() {
    for (mask, expected) in [
        (json!("1"), Some(1)),
        (json!(1), None),
        (json!("bad"), None),
        (json!(null), None),
    ] {
        let frame = json!({"t":"INTERACTION","d":{"id":"1","token":"fixture","permissions":mask,
            "options":{"permissions":"1"}}});
        let GatewayEvent::Interaction(event) = parse_gateway_event(&frame.to_string()).unwrap()
        else {
            panic!()
        };
        assert_eq!(event.context.permissions.map(|bits| bits.bits()), expected);
    }
}

#[test]
fn gateway_command_dispatches_as_chat_even_with_activity_filtered() {
    let frame = r#"{"t":"INTERACTION","d":{"id":"1","token":"fixture","kind":"command","name":"help","target":null,"typing":null}}"#;
    let GatewayEvent::Interaction(event) = parse_with_activity_filter(frame, |_| false).unwrap()
    else {
        panic!("expected a command");
    };
    assert_eq!(event.kind, Some(InteractionKind::Chat));
    assert_eq!(event.name.as_deref(), Some("help"));
}

#[test]
fn classifies_unknown_interaction_kinds_for_forward_compatibility() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"future","name":"ping"}}"#,
    )
    .expect("valid event");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert_eq!(interaction.kind, Some(InteractionKind::Unknown));
}

#[test]
fn rejects_interactions_without_a_token() {
    let result = parse_gateway_event(r#"{"t":"INTERACTION","d":{"id":"123","name":"ping"}}"#);

    assert!(result.is_err());
}

#[test]
fn rejects_invalid_matador_ids_in_interactions() {
    let result = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"not-an-id","token":"token-one","name":"ping"}}"#,
    );

    assert!(result.is_err());
}

#[test]
fn interaction_tokens_are_redacted_in_debug_output() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"secret-interaction-token","kind":"chat","name":"ping"}}"#,
    )
    .expect("valid event");

    assert!(!format!("{event:?}").contains("secret-interaction-token"));
}

#[test]
fn normalizes_object_options_and_ignores_null_absence() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"chat","name":"poll","options":{"question":"a","count":2,"yes":true,"missing":null}}}"#,
    )
    .expect("valid interaction");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert!(matches!(
        interaction.options.get("question"),
        Some(InteractionOptionValue::Text(text)) if text == "a"
    ));
    assert!(matches!(
        interaction.options.get("count"),
        Some(InteractionOptionValue::Number(number)) if *number == 2.0
    ));
    assert!(matches!(
        interaction.options.get("yes"),
        Some(InteractionOptionValue::Flag(true))
    ));
    assert_eq!(interaction.options.len(), 3);
}

#[test]
fn normalizes_array_options_with_name_or_id() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"form","name":"why","options":[{"name":"text","value":"hello"},{"id":"count","value":3}]}}"#,
    )
    .expect("valid interaction");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert!(matches!(
        interaction.options.get("text"),
        Some(InteractionOptionValue::Text(text)) if text == "hello"
    ));
    assert!(matches!(
        interaction.options.get("count"),
        Some(InteractionOptionValue::Number(number)) if *number == 3.0
    ));
}

#[test]
fn rejects_non_scalar_option_values_at_the_boundary() {
    let result = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"chat","name":"poll","options":{"bad":{"nested":true}}}}"#,
    );

    assert!(result.is_err());
}

#[test]
fn extracts_context_ids_from_direct_and_nested_shapes() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"chat","name":"ping","channel":{"id":"456"},"server_id":"789","user":{"id":"321"},"message":{"id":"654"}}}"#,
    )
    .expect("valid interaction");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert_eq!(
        interaction
            .context
            .channel_id
            .as_ref()
            .map(|id| id.as_str()),
        Some("456")
    );
    assert_eq!(
        interaction.context.server_id.as_ref().map(|id| id.as_str()),
        Some("789")
    );
    assert_eq!(
        interaction.context.person_id.as_ref().map(|id| id.as_str()),
        Some("321")
    );
    assert_eq!(
        interaction
            .context
            .message_id
            .as_ref()
            .map(|id| id.as_str()),
        Some("654")
    );
}

#[test]
fn malformed_optional_context_does_not_reject_the_interaction() {
    let event = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"chat","name":"ping","channel":{"unexpected":true},"server_id":false}}"#,
    )
    .expect("optional context is ignored when malformed");

    let GatewayEvent::Interaction(interaction) = event else {
        panic!("expected an interaction");
    };
    assert_eq!(interaction.context, Default::default());
}

#[test]
fn repeated_array_option_names_are_rejected_instead_of_overwritten() {
    let result = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"123","token":"token-one","kind":"form","name":"why","options":[{"name":"text","value":"first"},{"name":"text","value":"second"}]}}"#,
    );

    assert!(result.is_err());
}

#[test]
fn rejects_ambiguous_or_incomplete_options_even_when_null() {
    for options in [
        r#"{"choice":null,"choice":true}"#,
        r#"[{"name":"choice","value":null},{"id":"choice","value":"x"}]"#,
        r#"[{"id":"choice","name":"other","value":true}]"#,
        r#"[{"name":"choice"}]"#,
        r#"[["choice",true]]"#,
        r#"{" ":false}"#,
    ] {
        let event = format!(
            r#"{{"t":"INTERACTION","d":{{"id":"1","token":"fixture","options":{options}}}}}"#
        );
        assert!(parse_gateway_event(&event).is_err(), "accepted {options}");
    }
}

#[test]
fn malformed_types_do_not_echo_untrusted_json_values() {
    let error = parse_gateway_event(
        r#"{"t":"INTERACTION","d":{"id":"1","token":"fixture","values":"private-marker"}}"#,
    )
    .unwrap_err();
    assert!(!format!("{error} {error:?}").contains("private-marker"));
}
