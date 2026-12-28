use torero::Reply;
use torero::events::{GatewayEvent as G, MAX_INTERACTION_BYTES, VoiceEvent, parse_gateway_event};
use torero::messages::MessagePayload;

fn decode(name: &str, payload: &str) -> G {
    parse_gateway_event(&format!(r#"{{"d":{payload},"t":"{name}"}}"#)).unwrap()
}

#[test]
fn ready_deduplicates_dms_and_projects_the_bot_id() {
    let G::Ready(ready) = decode(
        "READY",
        r#"{"servers":[],"me":{"id":"1"},"dms":[{"id":"2"},{"id":"2"}]}"#,
    ) else {
        panic!("expected ready")
    };
    assert_eq!(ready.bot_id().unwrap().as_str(), "1");
    assert_eq!(ready.dm_ids().len(), 1);
}

#[test]
fn a_missing_move_destination_is_not_a_disconnect() {
    assert_eq!(decode("VOICE_MOVE", "{}"), G::Ignored);
    assert_eq!(decode("VOICE_MOVE", r#"{"channel_id":1}"#), G::Ignored);
    assert_eq!(
        decode("VOICE_MOVE", r#"{"channel_id":null}"#),
        G::Voice(VoiceEvent::Move { channel_id: None })
    );
    assert!(
        matches!(decode("VOICE_MOVE",r#"{"channel_id":"3"}"#),G::Voice(VoiceEvent::Move{channel_id:Some(id)}) if id.as_str()=="3")
    );
}

#[test]
fn channel_activity_retains_both_sides_of_a_call() {
    let payload = r#"{"channel_id":"2","user_id":"1"}"#;
    assert!(
        matches!(decode("VOICE",payload),G::Voice(VoiceEvent::State{channel_id,user_id}) if channel_id.as_str()=="2" && user_id.as_str()=="1")
    );
    assert!(
        matches!(decode("VOICE_END",payload),G::Voice(VoiceEvent::End{user_id,..}) if user_id.as_str()=="1")
    );
    assert!(
        matches!(decode("TYPING_START",payload),G::TypingStarted(e) if e.channel_id.as_str()=="2")
    );
    assert_eq!(decode("VOICE_END", r#"{"channel_id":"2"}"#), G::Ignored);
}

#[test]
fn update_and_leave_accept_distinct_membership_shapes() {
    let nested = r#"{"server_id":"4","member":{"user":{"id":"5"}}}"#;
    let flat = r#"{"server_id":"4","user_id":"5"}"#;
    let G::MemberJoined(joined) = decode("MEMBER_JOIN", nested) else {
        panic!("join")
    };
    assert_eq!(
        decode("MEMBER_UPDATE", nested),
        G::MemberUpdated(joined.clone())
    );
    assert_eq!(decode("MEMBER_LEAVE", flat), G::MemberLeft(joined));
    let conflict = r#"{"server_id":"4","user_id":"6","member":{"user":{"id":"5"}}}"#;
    assert_eq!(decode("MEMBER_UPDATE", conflict), G::Ignored);
}

#[test]
fn conflicting_or_duplicated_ids_do_not_select_a_server() {
    for payload in [
        r#"{"id":"1","server_id":"2"}"#,
        r#"{"id":"1","server":{"id":"2"}}"#,
        r#"{"id":"1","id":"2"}"#,
    ] {
        assert_eq!(decode("SERVER_UPDATE", payload), G::Ignored);
    }
}

#[test]
fn reactions_and_deletions_do_not_need_message_content() {
    let payload = r#"{"channel_id":"1","message_id":"2","user_id":"3","emoji":"ping"}"#;
    let G::ReactionAdded(added) = decode("REACTION_ADD", payload) else {
        panic!("add")
    };
    assert_eq!(
        decode("REACTION_REMOVE", payload),
        G::ReactionRemoved(added)
    );
    assert!(
        matches!(decode("MESSAGE_DELETE",payload),G::MessageDeleted(m) if m.message_id.as_str()=="2")
    );
    assert_eq!(
        decode(
            "MESSAGE_DELETE",
            r#"{"id":"1","message_id":"2","channel_id":"3"}"#
        ),
        G::Ignored
    );
}

#[test]
fn channel_and_account_notifications_keep_distinct_scopes() {
    let payload = r#"{"id":"1","server_id":"2"}"#;
    let G::ChannelCreated(channel) = decode("CHANNEL_CREATE", payload) else {
        panic!("channel")
    };
    assert_eq!(
        decode("CHANNEL_DELETE", payload),
        G::ChannelDeleted(channel.clone())
    );
    assert_eq!(
        decode("DM_CREATE", payload),
        G::DmCreated(channel.id.clone())
    );
    assert_eq!(
        decode("DM_DELETE", payload),
        G::DmDeleted(channel.id.clone())
    );
    assert_eq!(
        decode("USER_UPDATE", payload),
        G::UserUpdated(channel.id.clone())
    );
    assert_eq!(decode("ME_UPDATE", payload), G::ProfileUpdated(channel.id));
}

#[test]
fn nested_identity_with_duplicate_keys_is_never_authoritative() {
    for person in [r#"{"id":"1","id":"2"}"#, "5", "-1", "1.2", "false", "[1]"] {
        let payload = format!(r#"{{"id":"8","token":"fixture","person":{person},"user_id":"2"}}"#);
        let G::Interaction(event) = decode("INTERACTION", &payload) else {
            panic!("expected interaction")
        };
        assert!(event.context.person_id.is_none());
    }
}

#[test]
fn private_fields_do_not_survive_debug_formatting() {
    let G::Interaction(event) = decode(
        "INTERACTION",
        r#"{
        "id":"1","kind":"form","token":"marker-token","name":"form:marker-id",
        "values":["marker-select"],"options":{"note":"marker-text"}
    }"#,
    ) else {
        panic!("form")
    };
    let reply = Reply::private_message("marker-reply");
    let payload = MessagePayload::new("marker-message");
    let summary = format!("{event:?} {:?} {reply:?} {payload:?}", event.options);
    assert!(!summary.contains("marker"));
    assert!(summary.contains("Form"));
    assert_eq!(
        serde_json::to_value(&reply).unwrap()["content"],
        "marker-reply"
    );
    assert_eq!(
        serde_json::to_value(&payload).unwrap()["content"],
        "marker-message"
    );
}

#[test]
fn interaction_limit_is_measured_on_the_payload_not_the_entire_frame() {
    let base = r#"{"id":"1","token":"fixture","values":[""]}"#;
    let payload = base.replace(
        r#"[""]"#,
        &format!(r#"["{}"]"#, "a".repeat(MAX_INTERACTION_BYTES - base.len())),
    );
    assert!(matches!(decode("INTERACTION", &payload), G::Interaction(_)));
    let extra = payload.replacen("fixture", "fixtures", 1);
    let frame = format!(r#"{{"t":"INTERACTION","d":{extra}}}"#);
    assert!(parse_gateway_event(&frame).is_err());
    assert_eq!(decode("FUTURE", &extra), G::Ignored);
}

#[test]
fn object_options_and_reordered_named_options_have_the_same_lookup() {
    let object = r#"{"id":"1","token":"test","options":{"b":true,"a":null,"z":42}}"#;
    let array =
        r#"{"id":"1","token":"test","options":[{"id":"z","value":42},{"id":"b","value":true}]}"#;
    assert_eq!(decode("INTERACTION", object), decode("INTERACTION", array));
}

#[test]
fn ambiguous_envelopes_cannot_trigger_a_handler() {
    for text in [
        r#"["INTERACTION",{"id":"8","token":"fixture"}]"#,
        r#"{"t":"READY","t":"INTERACTION","d":{}}"#,
        r#"{"t":"READY","d":{"servers":[]},"d":{"servers":[]}}"#,
        r#"{"t":"INTERACTION","d":["1","fixture"]}"#,
        r#"{"t":"INTERACTION","d":{"id":"1","token":"fixture","user_id":"2","user_id":"3"}}"#,
    ] {
        assert!(parse_gateway_event(text).is_err());
    }
    assert_eq!(decode("FUTURE", r#"{"secret":"fixture"}"#), G::Ignored);
}
