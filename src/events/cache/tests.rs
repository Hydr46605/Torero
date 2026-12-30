use serde_json::{Value, json};

use super::*;
use crate::events::{GatewayEvent, session_event};

fn deliver(cache: &ServerCache, kind: &str, data: Value) -> GatewayEvent {
    let text = json!({"t":kind,"d":data}).to_string();
    session_event(&text, false, Some(|_| false), Some(cache)).unwrap()
}

fn seed(cache: &ServerCache) {
    let event = deliver(
        cache,
        "READY",
        json!({"servers":[
            {"id":"1","members":[],"channels":[],"roles":[{"id":"7","permissions":"32"}]},
            {"id":"2","members":[],"channels":[]}
        ]}),
    );
    let GatewayEvent::Ready(ready) = event else {
        panic!()
    };
    assert!(ready.server(&ServerId::parse("1").unwrap()).is_none());
}

#[test]
fn snapshot_distinguishes_explicit_flags_and_overwrites_from_missing_data() {
    let cache = ServerCache::default();
    let id = ServerId::parse("1").unwrap();
    let role = MatadorId::parse("3").unwrap();
    let person = MatadorId::parse("4").unwrap();
    let channel = MatadorId::parse("5").unwrap();
    deliver(
        &cache,
        "READY",
        json!({"servers":[{"id":"1","roles":[{"id":"3","name":"Chess"}],
        "members":[{"user":{"id":"4","bot":false},"roles":[]}],"channels":[{"id":"5","name":"club","kind":"voice",
        "parent_id":"9","overwrites":[{"member":false,"target":"3","allow":"0","deny":"1024"}]}]}]}),
    );
    let first = cache.server(&id).unwrap();
    assert_eq!(first.member_is_bot(&person), Some(false));
    assert_eq!(first.role_name(&role), Some("Chess"));
    assert_eq!(first.channel_description(&channel).unwrap().kind, "voice");
    assert_eq!(first.role_has_overwrites(&role), Some(true));
    let bits = first.role_overwrite(&channel, &role).unwrap();
    assert_eq!(bits.allow.bits(), 0);
    assert_eq!(bits.deny.bits(), 1024);
    assert!(first.role_overwrite(&channel, &person).is_none());
    deliver(
        &cache,
        "MEMBER_UPDATE",
        json!({"server_id":"1","member":{"user":{"id":"4"},"roles":[]}}),
    );
    deliver(
        &cache,
        "CHANNEL_CREATE",
        json!({"server_id":"1","id":"6","name":"hidden","kind":"text"}),
    );
    let next = cache.server(&id).unwrap();
    assert_eq!(next.member_is_bot(&person), None);
    assert_eq!(next.role_has_overwrites(&role), None);
    let hidden = MatadorId::parse("6").unwrap();
    assert!(next.role_overwrite(&hidden, &role).is_none());
    assert_eq!(next.role_overwrite(&channel, &role), Some(bits));
    assert_eq!(first.member_is_bot(&person), Some(false));
}

#[test]
fn role_overwrite_does_not_merge_member_rules_or_other_channels() {
    let cache = ServerCache::default();
    deliver(
        &cache,
        "READY",
        json!({"servers":[{"id":"1","roles":[{"id":"3","permissions":"0"}],
        "channels":[{"id":"5","overwrites":[
            {"member":true,"target":"3","allow":"1","deny":"0"},
            {"member":false,"target":"3","allow":"1024","deny":"2048"}]},
            {"id":"6","overwrites":[]}]}]}),
    );
    let s = cache.server(&ServerId::parse("1").unwrap()).unwrap();
    let id = |s| MatadorId::parse(s).unwrap();
    let bits = s.role_overwrite(&id("5"), &id("3")).unwrap();
    assert_eq!((bits.allow.bits(), bits.deny.bits()), (1024, 2048));
    assert_eq!(
        s.role_overwrite(&id("6"), &id("3")),
        Some(Default::default())
    );
    assert!(s.role_overwrite(&id("7"), &id("3")).is_none());
}

#[test]
fn member_names_are_scoped_and_captured_before_leave_evicts_them() {
    let cache = ServerCache::with_limit(4);
    deliver(
        &cache,
        "READY",
        json!({"servers":[
            {"id":"1","name":"Atrium","members":[{"user":{"id":"8","username":"mira"}}]},
            {"id":"2","name":"Workshop"}
        ]}),
    );
    let one = ServerId::parse("1").unwrap();
    let two = ServerId::parse("2").unwrap();
    let user = MatadorId::parse("8").unwrap();
    assert_eq!(cache.server(&one).unwrap().name(), Some("Atrium"));
    deliver(
        &cache,
        "MEMBER_JOIN",
        json!({"server_id":"2","member":{"user":{"id":"8","username":"luna"}}}),
    );
    assert_eq!(cache.usage().entries, 4);
    assert_eq!(cache.server(&two).unwrap().username(&user), Some("luna"));
    deliver(
        &cache,
        "MEMBER_UPDATE",
        json!({"server_id":"1","member":{"user":{"id":"8","username":"newname"}}}),
    );
    let event = session_event(
        r#"{"t":"MEMBER_LEAVE","d":{"server_id":"1","user_id":"8"}}"#,
        false,
        None,
        Some(&cache),
    )
    .unwrap();
    assert!(!format!("{event:?}").contains("newname"));
    let GatewayEvent::MemberLeft(left) = event else {
        panic!()
    };
    assert_eq!(left.username.as_deref(), Some("newname"));
    assert_eq!(cache.server(&one).unwrap().username(&user), None);
    assert_eq!(cache.server(&two).unwrap().username(&user), Some("luna"));
    deliver(
        &cache,
        "MEMBER_LEAVE",
        json!({"server_id":"2","user_id":"8"}),
    );
    assert_eq!(cache.usage().entries, 2);
}

#[test]
fn emoji_names_distinguish_empty_from_unavailable_and_count_toward_budget() {
    let cache = ServerCache::with_limit(4);
    deliver(
        &cache,
        "READY",
        json!({"servers":[
            {"id":"1","emoji":[{"name":"Wave","id":"42","picture":"u-icon"}]},
            {"id":"2","emoji":[]},{"id":"3","emoji":[{"name":"oops","server_id":"2"}]}
        ]}),
    );
    let server = |id| cache.server(&ServerId::parse(id).unwrap()).unwrap();
    assert!(server("1").emoji_names().unwrap().contains("Wave"));
    assert!(server("2").emoji_names().unwrap().is_empty());
    assert!(server("3").emoji_names().is_none());
    assert_eq!(cache.usage().entries, 4);
    deliver(
        &cache,
        "SERVER_CREATE",
        json!({"id":"4","emoji":[{"name":"four"}]}),
    );
    assert_eq!(cache.status(), CacheStatus::LimitExceeded);
}

#[test]
fn named_channels_follow_the_current_server_and_exclude_voice() {
    let cache = ServerCache::default();
    let id = ServerId::parse("1").unwrap();
    let channel = MatadorId::parse("9").unwrap();
    deliver(
        &cache,
        "READY",
        json!({"servers":[{"id":"1","owner_id":"5","channels":[
        {"id":"9","kind":"text","name":"lobby"},{"id":"8","kind":"voice","name":"stage"}]}]}),
    );
    let first = cache.server(&id).unwrap();
    assert_eq!(first.owner_id().unwrap().as_str(), "5");
    assert_eq!(first.text_channels().len(), 1);
    assert_eq!(first.text_channels()[&channel], "lobby");
    deliver(&cache, "CHANNEL_DELETE", json!({"server_id":"1","id":"9"}));
    assert!(cache.server(&id).unwrap().text_channels().is_empty());
    deliver(
        &cache,
        "CHANNEL_CREATE",
        json!({"server_id":"1","id":"9","kind":"announcement","name":"news"}),
    );
    assert_eq!(cache.server(&id).unwrap().text_channels()[&channel], "news");
}

#[test]
fn retained_snapshots_share_unchanged_maps_and_duplicate_members() {
    let cache = ServerCache::with_limit(6);
    seed(&cache);
    let id = ServerId::parse("1").unwrap();
    let first = cache.server(&id).unwrap();
    assert_eq!(cache.usage().entries, 3);
    let member = json!({"server_id":"1","member":{"user":{"id":"2"},"roles":["7"]}});
    deliver(&cache, "MEMBER_JOIN", member.clone());
    let second = cache.server(&id).unwrap();
    assert!(std::ptr::eq(
        first.roles().unwrap(),
        second.roles().unwrap()
    ));
    assert!(std::ptr::eq(
        first.channel_ids().unwrap(),
        second.channel_ids().unwrap()
    ));
    assert!(first.members().unwrap().is_empty());
    deliver(&cache, "MEMBER_UPDATE", member);
    assert!(Arc::ptr_eq(&second, &cache.server(&id).unwrap()));
    assert_eq!(
        cache.usage(),
        CacheUsage {
            servers: 2,
            entries: 5,
            limit: 6,
            status: CacheStatus::Ready
        }
    );
    deliver(&cache, "CHANNEL_CREATE", json!({"server_id":"1","id":"8"}));
    let third = cache.server(&id).unwrap();
    assert!(std::ptr::eq(
        second.members().unwrap(),
        third.members().unwrap()
    ));
    assert!(second.channel_ids().unwrap().is_empty());
    assert_eq!(cache.usage().entries, 6);
}

#[test]
fn membership_is_scoped_and_missing_roles_forget_the_previous_assignment() {
    let cache = ServerCache::default();
    let one = ServerId::parse("1").unwrap();
    let two = ServerId::parse("2").unwrap();
    let user = MatadorId::parse("99991").unwrap();
    seed(&cache);
    for server in ["1", "2"] {
        deliver(
            &cache,
            "MEMBER_JOIN",
            json!({"server_id":server,"member":{
            "user":{"id":"99991","name":"private-name"},"roles":["7"]}}),
        );
    }
    let before = cache.server(&one).unwrap();
    assert_eq!(before.listed_role_bits(&user).unwrap().bits(), 32);
    assert!(
        cache
            .server(&two)
            .unwrap()
            .listed_role_bits(&user)
            .is_none()
    );
    deliver(
        &cache,
        "MEMBER_UPDATE",
        json!({"server_id":"1","member":{"user":{"id":"99991"}}}),
    );
    assert_eq!(
        cache.server(&one).unwrap().members().unwrap().get(&user),
        Some(&None)
    );
    assert_eq!(before.listed_role_bits(&user).unwrap().bits(), 32);
    deliver(
        &cache,
        "MEMBER_LEAVE",
        json!({"server_id":"1","user_id":"99991"}),
    );
    assert!(cache.server(&one).unwrap().members().unwrap().is_empty());
    assert_eq!(cache.server(&two).unwrap().members().unwrap().len(), 1);
    for marker in ["99991", "private-name"] {
        assert!(!format!("{cache:?} {before:?}").contains(marker));
    }
}

#[test]
fn budget_counts_assignments_and_recovers_only_at_ready() {
    let cache = ServerCache::with_limit(6);
    seed(&cache);
    let channel = json!({"server_id":"1","id":"9"});
    let join = json!({"server_id":"1","member":{"user":{"id":"3"},"roles":["7"]}});
    for _ in 0..3 {
        deliver(&cache, "CHANNEL_CREATE", channel.clone());
        deliver(&cache, "MEMBER_JOIN", join.clone());
        assert_eq!(cache.status(), CacheStatus::Ready);
        deliver(&cache, "CHANNEL_DELETE", channel.clone());
        deliver(
            &cache,
            "MEMBER_LEAVE",
            json!({"server_id":"1","user_id":"3"}),
        );
        assert_eq!(cache.lock().entries, 3);
    }
    deliver(
        &cache,
        "MEMBER_UPDATE",
        json!({"server_id":"1","member":{"user":{"id":"3"},"roles":["7","8","9"]}}),
    );
    assert_eq!(cache.status(), CacheStatus::LimitExceeded);
    deliver(&cache, "SERVER_CREATE", json!({"id":"8"}));
    assert!(cache.server_ids().is_none());
    deliver(&cache, "READY", json!({"servers":[]}));
    assert_eq!(cache.server_ids(), Some(vec![]));
    deliver(
        &cache,
        "READY",
        json!({"servers":[{"id":"1","channels":[{"id":"2"}],
        "members":[{"user":{"id":"3"},"roles":["1","2","3","4"]}]}]}),
    );
    assert_eq!(cache.status(), CacheStatus::LimitExceeded);
    assert!(cache.server_ids().is_none());
}

#[test]
fn sparse_server_updates_preserve_members_but_not_stale_role_masks() {
    let cache = ServerCache::default();
    let id = ServerId::parse("1").unwrap();
    let user = MatadorId::parse("3").unwrap();
    let create = json!({"id":"1","roles":[{"id":"7","permissions":"32"}],
        "members":[{"user":{"id":"3"},"roles":["7"]}]});
    deliver(&cache, "SERVER_CREATE", create.clone());
    assert!(cache.server_ids().is_none());
    deliver(&cache, "READY", json!({"servers":[]}));
    deliver(&cache, "SERVER_CREATE", create);
    let previous = cache.server(&id).unwrap();
    deliver(
        &cache,
        "SERVER_UPDATE",
        json!({"id":"1","roles":[{"id":"7","permissions":"64"}]}),
    );
    assert_eq!(
        cache
            .server(&id)
            .unwrap()
            .listed_role_bits(&user)
            .unwrap()
            .bits(),
        64
    );
    assert_eq!(previous.listed_role_bits(&user).unwrap().bits(), 32);
    deliver(&cache, "SERVER_UPDATE", json!({"id":"1","members":[]}));
    let updated = cache.server(&id).unwrap();
    assert!(updated.member_roles(&user).is_some());
    assert!(updated.listed_role_bits(&user).is_none());
    deliver(
        &cache,
        "SERVER_UPDATE",
        json!({"id":"1","members":[{"user":{"id":"4"}}]}),
    );
    assert!(
        !cache
            .server(&id)
            .unwrap()
            .members()
            .unwrap()
            .contains_key(&user)
    );
    deliver(&cache, "SERVER_DELETE", json!({"server_id":"1"}));
    deliver(&cache, "SERVER_UPDATE", json!({"id":"1","members":[]}));
    deliver(
        &cache,
        "MEMBER_JOIN",
        json!({"server_id":"1","user_id":"3"}),
    );
    assert_eq!(cache.server_ids(), Some(vec![]));
    assert_eq!(cache.lock().entries, 0);
}

#[test]
fn missing_lists_do_not_become_complete_from_individual_events() {
    let cache = ServerCache::default();
    seed(&cache);
    deliver(&cache, "READY", json!({"servers":[{"id":"5"}]}));
    deliver(&cache, "CHANNEL_CREATE", json!({"server_id":"5","id":"9"}));
    deliver(
        &cache,
        "MEMBER_JOIN",
        json!({"server_id":"5","user_id":"3"}),
    );
    let id = ServerId::parse("5").unwrap();
    assert_eq!(cache.server_ids(), Some(vec![id.clone()]));
    let server = cache.server(&id).unwrap();
    assert!(server.members().is_none() && server.channel_ids().is_none());
}

#[test]
fn a_burst_of_replacements_does_not_accumulate_stale_assignments_or_cross_shards() {
    let first = ServerCache::with_limit(1 + 2 * 2048);
    let second = ServerCache::default();
    let id = ServerId::parse("42").unwrap();
    for cache in [&first, &second] {
        deliver(
            cache,
            "READY",
            json!({"servers":[{"id":"42","members":[]}]}),
        );
    }
    for n in 1..=2048 {
        deliver(
            &first,
            "MEMBER_JOIN",
            json!({"server_id":"42","member":{
            "user":{"id":n.to_string()},"roles":["7"]}}),
        );
    }
    let before = first.server(&id).unwrap();
    for n in 1..=2048 {
        let user = n.to_string();
        if n % 2 == 0 {
            deliver(
                &first,
                "MEMBER_LEAVE",
                json!({"server_id":"42","user_id":user}),
            );
        } else {
            deliver(
                &first,
                "MEMBER_UPDATE",
                json!({"server_id":"42","member":{
                "user":{"id":user},"roles":[]}}),
            );
        }
    }
    let after = first.server(&id).unwrap();
    assert_eq!(before.members().unwrap().len(), 2048);
    assert_eq!(after.members().unwrap().len(), 1024);
    assert_eq!(after.entries(), 1025);
    assert_eq!(first.lock().entries, 1025);
    assert!(second.server(&id).unwrap().members().unwrap().is_empty());
}

#[test]
fn channel_replacement_removes_old_rules_and_budget_charges_each_rule() {
    let cache = ServerCache::with_limit(4);
    let ids = InteractionContextIds {
        server_id: Some(ServerId::parse("1").unwrap()),
        channel_id: Some(MatadorId::parse("5").unwrap()),
        ..Default::default()
    };
    deliver(
        &cache,
        "READY",
        json!({"me":{"id":"3"},"servers":[{"id":"1","roles":[],"channels":[],"members":[{"user":{"id":"3"},"roles":[]}]}]}),
    );
    let rule = json!({"member":true,"target":"3","allow":"1","deny":"0"});
    deliver(
        &cache,
        "CHANNEL_CREATE",
        json!({"server_id":"1","id":"5","overwrites":[rule]}),
    );
    assert_eq!(
        cache
            .interaction_roles(&ids)
            .unwrap()
            .bot
            .unwrap()
            .overwrites
            .unwrap()
            .allow
            .bits(),
        1
    );
    deliver(&cache, "CHANNEL_CREATE", json!({"server_id":"1","id":"5"}));
    assert!(
        cache
            .interaction_roles(&ids)
            .unwrap()
            .bot
            .unwrap()
            .overwrites
            .is_none()
    );
    deliver(
        &cache,
        "CHANNEL_CREATE",
        json!({"server_id":"1","id":"5","overwrites":[rule,{"member":false,"target":"3","allow":"0","deny":"1"}]}),
    );
    assert_eq!(cache.status(), CacheStatus::LimitExceeded);
    assert_eq!(cache.interaction_roles(&ids), Err(PermissionGap::Directory));
}

#[test]
fn contradictory_or_malformed_changes_never_leave_readable_stale_state() {
    let cache = ServerCache::default();
    for (kind, data) in [
        (
            "READY",
            json!({"servers":[{"id":"1","channels":[{"id":"2","server_id":"3"}]}]}),
        ),
        (
            "SERVER_UPDATE",
            json!({"id":"1","roles":[{"id":"3","server_id":"2"}]}),
        ),
        ("SERVER_DELETE", json!({"id":"1","server_id":"2"})),
        ("CHANNEL_DELETE", json!(["1", "2"])),
        (
            "MEMBER_UPDATE",
            json!({"server_id":"1","member":{"user":{"id":"3"},"roles":["7","7"]}}),
        ),
        (
            "MEMBER_LEAVE",
            json!({"server_id":"1","user_id":"3","member":{"user":{"id":"2"}}}),
        ),
        (
            "MEMBER_UPDATE",
            json!({"server_id":"1","member":{"user":{"id":"2"},"user_id":"3"}}),
        ),
        (
            "MEMBER_JOIN",
            json!({"server_id":"1","member":{"user":{"id":"2"},"server_id":"2"}}),
        ),
        ("CHANNEL_CREATE", Value::Null),
    ] {
        seed(&cache);
        deliver(&cache, kind, data);
        assert_eq!(cache.status(), CacheStatus::Invalid, "{kind}");
        assert!(cache.server_ids().is_none());
        assert!(cache.server(&ServerId::parse("1").unwrap()).is_none());
    }
}
