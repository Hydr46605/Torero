use std::time::Duration;

use futures_util::SinkExt;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use torero::events::CacheStatus;
use torero::prelude::*;

fn fixture(listener: &TcpListener, cache: &ServerCache) -> Gateway {
    Gateway::with_origin(
        format!("http://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        BotToken::parse("loopback-test").unwrap(),
    )
    .unwrap()
    .with_server_cache(cache.clone())
}

#[tokio::test]
async fn a_disconnect_clears_the_directory_before_reconnect_and_rejects_a_second_writer() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cache = ServerCache::default();
    let gateway = fixture(&listener, &cache);
    let (tx, mut rx) = mpsc::channel(2);
    let run = gateway.listen(|event| {
        assert!(matches!(event, GatewayEvent::Ready(_)));
        tx.try_send(cache.server_ids()).unwrap();
        std::future::ready(())
    });
    let peer = async {
        for id in ["1", "2"] {
            let mut socket = accept_async(listener.accept().await.unwrap().0)
                .await
                .unwrap();
            assert_eq!(cache.status(), CacheStatus::Disconnected);
            assert!(cache.server_ids().is_none());
            let frame = serde_json::json!({"t":"READY","d":{"servers":[{"id":id}]}});
            socket.send(Message::text(frame.to_string())).await.unwrap();
            assert_eq!(
                rx.recv().await.unwrap(),
                Some(vec![ServerId::parse(id).unwrap()])
            );
            assert!(matches!(
                fixture(&listener, &cache).listen(|_| async {}).await,
                Err(Error::GatewayConfiguration(_))
            ));
            assert_eq!(cache.status(), CacheStatus::Ready);
            socket.close(None).await.unwrap();
            while cache.status() != CacheStatus::Disconnected {
                tokio::task::yield_now().await;
            }
        }
    };
    timeout(Duration::from_secs(6), async {
        tokio::select! {
            result = run => panic!("{result:?}"),
            () = peer => {}
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn filtered_deltas_reach_cache_before_callback_and_do_not_mutate_ready() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cache = ServerCache::default();
    let gateway = fixture(&listener, &cache)
        .with_activity_filter(|name| name == "CHANNEL_CREATE")
        .with_server_snapshots();
    let server = ServerId::parse("1").unwrap();
    let user = MatadorId::parse("3").unwrap();
    let (tx, mut rx) = mpsc::channel(2);
    let run = gateway.listen(|event| {
        let snapshot = cache.server(&server).unwrap();
        tx.try_send((event, snapshot)).unwrap();
        std::future::ready(())
    });
    let peer = async {
        let mut socket = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        for frame in [
            r#"{"t":"READY","d":{"servers":[{"id":"1","channels":[],"members":[]}]}}"#,
            r#"{"t":"MEMBER_JOIN","d":{"server_id":"1","member":{"user":{"id":"3"},"roles":["7"]}}}"#,
            r#"{"t":"SERVER_UPDATE","d":{"id":"1","members":[],"channels":[],"roles":[{"id":"7","permissions":"32"}]}}"#,
            r#"{"t":"CHANNEL_CREATE","d":{"server_id":"1","id":"5"}}"#,
        ] {
            socket.send(Message::text(frame)).await.unwrap();
        }
        let (GatewayEvent::Ready(ready), first) = rx.recv().await.unwrap() else {
            panic!()
        };
        let (GatewayEvent::ChannelCreated(_), current) = rx.recv().await.unwrap() else {
            panic!()
        };
        assert_eq!(ready.server(&server), Some(first.as_ref()));
        assert!(first.members().unwrap().is_empty());
        assert_eq!(
            current.listed_role_bits(&user),
            Some(PermissionMask::KICK_MEMBERS)
        );
        assert!(
            current
                .channel_ids()
                .unwrap()
                .contains(&MatadorId::parse("5").unwrap())
        );
        assert_eq!(cache.status(), CacheStatus::Ready);
    };
    timeout(Duration::from_secs(5), async {
        tokio::select! {
            result = run => panic!("{result:?}"),
            () = peer => {}
        }
    })
    .await
    .unwrap();
    assert_eq!(cache.status(), CacheStatus::Disconnected);
    assert!(cache.server(&server).is_none());
}
