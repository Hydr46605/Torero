use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use serde_json::json;
use str0m::Event;
use str0m::change::SdpOffer;
use tokio::sync::mpsc;
use tokio::time::timeout;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use super::OpusClip;
use super::peer::Peer;
use crate::ids::MatadorId;
use crate::{BotToken, Client, Error};

const LOCAL: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
// 440 Hz sine wave, 48 kHz mono, encoded with libopus in 20 ms frames.
const TONE: &[u8] = include_bytes!("../../tests/tone.ogg");

fn client(server: &MockServer) -> Client {
    Client::with_origin(
        server.uri().parse().unwrap(),
        BotToken::parse("fixture").unwrap(),
    )
    .unwrap()
}

async fn expect_leave(server: &MockServer) {
    Mock::given(method("DELETE"))
        .and(path("/api/v1/voice"))
        .and(query_param("seat", "17"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(server)
        .await;
}

#[test]
fn playlist_checks_duration_and_bytes_before_joining() {
    let clip = OpusClip::from_ogg(TONE).unwrap();
    let joined = OpusClip::playlist(&[clip.clone(), clip.clone()]).unwrap();
    assert_eq!(joined.duration(), clip.duration() * 2);
    assert!(std::sync::Arc::ptr_eq(&joined.0[clip.0.len()], &clip.0[0]));
    assert!(OpusClip::playlist(&[]).is_err());
    assert!(OpusClip::playlist(&vec![clip.clone(); 30_000 / clip.0.len() + 1]).is_err());
    let frame = std::sync::Arc::<[u8]>::from([0xf8; 1276]);
    let large = OpusClip(vec![frame; 10_000].into());
    assert!(OpusClip::playlist(&[large.clone(), large]).is_err());
}

#[test]
fn rejects_truncated_or_unrelated_streams_before_signaling() {
    for data in [b"".as_slice(), b"OggS", b"RIFF", &TONE[..TONE.len() - 1]] {
        assert!(OpusClip::from_ogg(data).is_err());
    }
    assert!(OpusClip::from_ogg(&[TONE, TONE].concat()).is_err());
}

#[tokio::test]
async fn failed_negotiation_still_leaves_only_the_granted_seat() {
    let server = MockServer::start().await;
    let response = json!({"state":{"seat":17},"answer":"invalid SDP"});
    Mock::given(method("PUT"))
        .and(path("/api/v1/voice/7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .expect(1)
        .mount(&server)
        .await;
    expect_leave(&server).await;
    let id = MatadorId::parse("7").unwrap();
    let result = client(&server)
        .voice()
        .play(&id, LOCAL, OpusClip::from_ogg(TONE).unwrap())
        .await;
    assert!(matches!(result, Err(Error::Voice(_))));
}

async fn answer_offers(server: &MockServer) -> mpsc::Receiver<Peer> {
    let (tx, rx) = mpsc::channel(1);
    let peer = std::sync::Mutex::new(Some(Peer::bind(LOCAL).await.unwrap()));
    Mock::given(method("PUT"))
        .and(path("/api/v1/voice/7"))
        .respond_with(move |req: &Request| {
            let body = req.body_json::<serde_json::Value>().unwrap();
            let text = body["offer"].as_str().unwrap();
            assert!(text.contains("a=sendonly"));
            let offer = SdpOffer::from_sdp_string(text).unwrap();
            let mut peer = peer.lock().unwrap().take().unwrap();
            let answer = peer.rtc.sdp_api().accept_offer(offer).unwrap();
            assert!(tx.try_send(peer).is_ok());
            ResponseTemplate::new(200).set_body_json(json!({
                "state":{"seat":17}, "answer":answer.to_sdp_string()
            }))
        })
        .expect(1)
        .mount(server)
        .await;
    rx
}

#[tokio::test]
async fn web_rtc_peer_receives_the_original_opus_frames_in_order() {
    let server = MockServer::start().await;
    let mut rx = answer_offers(&server).await;
    expect_leave(&server).await;
    let clip = OpusClip::from_ogg(TONE).unwrap();
    let clip = OpusClip::playlist(&[clip.clone(), clip]).unwrap();
    let expected = clip.0.clone();
    let client = client(&server);
    let id = MatadorId::parse("7").unwrap();
    let voice = client.voice();
    let recv = async {
        let mut peer = rx.recv().await.unwrap();
        let mut received = 0;
        while received < expected.len() {
            let deadline = Instant::now() + Duration::from_millis(100);
            if let Some(Event::MediaData(data)) = peer.step(deadline).await.unwrap() {
                assert_eq!(data.data, expected[received]);
                assert_eq!(data.time.numer(), received as u64 * 960);
                received += 1;
            }
        }
        // Keep the UDP endpoint alive until the sender finishes flushing.
        Ok::<_, Error>(peer)
    };
    timeout(Duration::from_secs(12), async {
        tokio::try_join!(voice.play(&id, LOCAL, clip), recv)
    })
    .await
    .unwrap()
    .unwrap();
}

#[tokio::test]
async fn cancellation_leaves_and_releases_the_shared_playback_slot() {
    let server = MockServer::start().await;
    let mut rx = answer_offers(&server).await;
    expect_leave(&server).await;
    let id = MatadorId::parse("7").unwrap();
    let client = client(&server);
    let other = client.clone();
    let clip = OpusClip::from_ogg(TONE).unwrap();
    let voice = client.voice();
    timeout(Duration::from_secs(8), async {
        let mut playback = Box::pin(voice.play(&id, LOCAL, clip.clone()));
        tokio::select! {
            _ = &mut playback => panic!("unexpected exit before handshake"),
            peer = rx.recv() => assert!(peer.is_some()),
        }
        let error = other.voice().play(&id, LOCAL, clip).await.unwrap_err();
        assert!(matches!(error, Error::Voice("another clip is playing")));
        drop(playback);
        let _permit = client.playback.acquire().await.unwrap();
    })
    .await
    .unwrap();
}
