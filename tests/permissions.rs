use torero::events::{InteractionContextIds, PermissionGap, parse_with_snapshots};
use torero::prelude::*;

#[test]
fn distinguish_actor_bot_and_conflicts_without_inventing_precedence() {
    let GatewayEvent::Ready(ready) = parse_with_snapshots(
        r#"{"t":"READY","d":{"me":{"id":"3"},
        "servers":[{"id":"1","owner_id":"2","members":[{"user":{"id":"2"},"roles":["7"]},
        {"user":{"id":"3"},"roles":["8"]}],"roles":[{"id":"7","position":4,"permissions":"1"},
        {"id":"8","position":2,"permissions":"2048"}],"channels":[{"id":"5","overwrites":[
        {"target":"2","member":true,"allow":"2048","deny":"0"},
        {"target":"7","member":false,"allow":"0","deny":"2048"},
        {"target":"3","member":false,"allow":"0","deny":"2048"}]}]}]}}"#,
    )
    .unwrap() else {
        panic!()
    };
    let mut ids = InteractionContextIds {
        server_id: Some(ServerId::parse("1").unwrap()),
        channel_id: Some(MatadorId::parse("5").unwrap()),
        person_id: Some(MatadorId::parse("2").unwrap()),
        ..Default::default()
    };
    let report = ready.interaction_roles(&ids).unwrap();
    let actor = report.actor.unwrap();
    let bot = report.bot.unwrap();
    assert_eq!(actor.owner, Some(true));
    assert_eq!(actor.positions, Some(4..=4));
    assert_eq!(actor.listed, PermissionMask::ADMINISTRATOR);
    assert_eq!(
        actor.overwrites.unwrap().conflicts(),
        PermissionMask::SEND_MESSAGES
    );
    assert_eq!(bot.owner, Some(false));
    assert_eq!(bot.listed, PermissionMask::SEND_MESSAGES);
    assert_eq!(bot.overwrites.unwrap().deny, PermissionMask::zero());
    ids.person_id = None;
    assert_eq!(
        ready.interaction_roles(&ids).unwrap().actor,
        Err(PermissionGap::Identity)
    );
    ids.channel_id = Some(MatadorId::parse("6").unwrap());
    assert_eq!(
        ready.interaction_roles(&ids).unwrap_err(),
        PermissionGap::Channel
    );
}

#[test]
fn unavailable_masks_and_hidden_overwrites_are_not_empty_sets() {
    let GatewayEvent::Ready(ready) = parse_with_snapshots(
        r#"{"t":"READY","d":{"servers":[{"id":"1",
        "members":[{"user":{"id":"2"},"roles":["7"]},{"user":{"id":"3"},"roles":[]}],
        "roles":[{"id":"7"}],"channels":[{"id":"5"}]}]}}"#,
    )
    .unwrap() else {
        panic!()
    };
    let server = ready.server(&ServerId::parse("1").unwrap()).unwrap();
    let channel = MatadorId::parse("5").unwrap();
    assert_eq!(
        server.role_evidence(&MatadorId::parse("2").unwrap(), &channel),
        Err(PermissionGap::Mask)
    );
    let empty = server
        .role_evidence(&MatadorId::parse("3").unwrap(), &channel)
        .unwrap();
    assert!(empty.overwrites.is_none() && empty.positions.is_none() && empty.owner.is_none());
}
