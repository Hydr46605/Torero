use serde_json::{Value, json};
use torero::commands::PermissionMask as P;
use torero::events::{GatewayEvent, parse_gateway_event, parse_with_snapshots};
use torero::ids::{MatadorId, ServerId};

fn ready(servers: Value) -> String {
    json!({"t":"READY","d":{"servers":servers}}).to_string()
}

#[test]
fn named_masks_keep_unknown_bits_and_never_infer_authority() {
    let mask = P::KICK_MEMBERS | P::BAN_MEMBERS | P::SPEAK;
    assert_eq!(mask.bits(), 2_097_248);
    assert!(mask.contains(P::KICK_MEMBERS | P::SPEAK));
    assert!(!P::ADMINISTRATOR.contains(P::KICK_MEMBERS));
    assert_eq!(mask & P::BAN_MEMBERS, P::BAN_MEMBERS);
    let all = json!(u64::MAX.to_string());
    assert_eq!(
        json!(serde_json::from_value::<P>(all.clone()).unwrap()),
        all
    );
    for bad in [json!("+1"), json!("18446744073709551616"), json!(1)] {
        assert!(serde_json::from_value::<P>(bad).is_err());
    }
}

#[test]
fn snapshots_are_opt_in_and_isolate_the_same_member_across_servers() {
    let text = ready(json!([
        {"id":"1","channels":[{"id":"8"}],"roles":[{"id":"3","permissions":"32"},
            {"id":"4","permissions":"64"}],
         "members":[{"user":{"id":"99991","name":"not-stored"},"roles":["3","4"]}]},
        {"id":"2","roles":[{"id":"3","permissions":"2"}],
         "members":[{"user":{"id":"99991"},"roles":["3"]}]}
    ]));
    let a = ServerId::parse("1").unwrap();
    let b = ServerId::parse("2").unwrap();
    let user = MatadorId::parse("99991").unwrap();
    let GatewayEvent::Ready(light) = parse_gateway_event(&text).unwrap() else {
        panic!()
    };
    assert!(light.server(&a).is_none());
    let GatewayEvent::Ready(full) = parse_with_snapshots(&text).unwrap() else {
        panic!()
    };
    let first = full.server(&a).unwrap();
    assert!(
        first
            .channel_ids()
            .unwrap()
            .contains(&MatadorId::parse("8").unwrap())
    );
    assert_eq!(
        first.listed_role_bits(&user),
        Some(P::KICK_MEMBERS | P::BAN_MEMBERS)
    );
    assert_eq!(
        full.server(&b).unwrap().listed_role_bits(&user),
        Some(P::MANAGE_SERVER)
    );
    assert!(!format!("{full:?} {first:?}").contains("99991"));
}

#[test]
fn invisible_is_distinct_from_explicitly_empty() {
    let user = MatadorId::parse("9").unwrap();
    for (row, expected) in [
        (json!({"id":"1"}), None),
        (
            json!({"id":"1","members":[{"user":{"id":"9"}}],"roles":[]}),
            None,
        ),
        (
            json!({"id":"1","members":[{"user":{"id":"9"},"roles":[]}],"roles":[]}),
            Some(P::zero()),
        ),
        (
            json!({"id":"1","members":[{"user":{"id":"9"},"roles":["2"]}],"roles":[]}),
            None,
        ),
        (
            json!({"id":"1","members":[{"user":{"id":"9"},"roles":["2"]}],"roles":[{"id":"2"}]}),
            None,
        ),
    ] {
        let GatewayEvent::Ready(event) = parse_with_snapshots(&ready(json!([row]))).unwrap() else {
            panic!()
        };
        assert_eq!(
            event
                .server(&ServerId::parse("1").unwrap())
                .unwrap()
                .listed_role_bits(&user),
            expected
        );
    }
}

#[test]
fn ambiguous_snapshots_never_publish_a_partial_directory() {
    for servers in [
        json!([{"id":"1"},{"id":"1"}]),
        json!([{"id":"1","members":[{"user":{"id":"3"},"user_id":"4"}]}]),
        json!([{"id":"1","members":[{"user":{"id":"3"},"roles":["7","7"]}]}]),
        json!([{"id":"1","members":[{"user":{"id":"3"}},{"user":{"id":"3"}}]}]),
        json!([{"id":"1","roles":[{"id":"2"},{"id":"2","permissions":"1"}]}]),
        json!([{"id":"1","members":[{"user":["3"]}]}]),
        json!([{"id":"1","roles":[{"id":"2","permissions":"private-marker"}]}]),
        json!([{"id":"1","channels":[{"id":"4"},{"id":"4"}]}]),
    ] {
        let text = ready(servers);
        assert!(parse_gateway_event(&text).is_ok());
        let error = parse_with_snapshots(&text).unwrap_err();
        assert!(!format!("{error:?} {error}").contains("private-marker"));
    }
}
