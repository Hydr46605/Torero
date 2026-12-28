use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use str0m::change::{SdpAnswer, SdpPendingOffer};
use str0m::format::Codec;
use str0m::media::{Direction, Frequency, MediaKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};
use tokio::net::UdpSocket;
use tokio::time::sleep_until;

use super::OpusClip;
use crate::{Error, Result};

const TRANSPORT: Error = Error::Voice("WebRTC transport failed");
const SIGNALING: Error = Error::Voice("could not negotiate send-only Opus");
const FRAME: Duration = Duration::from_millis(20);

pub(super) struct Peer {
    pub(super) rtc: Rtc,
    socket: UdpSocket,
    local: SocketAddr,
    buffer: Box<[u8]>,
}

impl Peer {
    pub(super) async fn bind(ip: IpAddr) -> Result<Self> {
        if ip.is_unspecified() || ip.is_multicast() {
            return Err(Error::Voice("choose a concrete local unicast interface"));
        }
        let socket = UdpSocket::bind((ip, 0)).await.map_err(|_| TRANSPORT)?;
        let local = socket.local_addr().map_err(|_| TRANSPORT)?;
        let mut rtc = Rtc::builder()
            .set_crypto_provider(Arc::new(str0m::crypto::from_feature_flags()))
            .clear_codecs()
            .enable_opus(true, false)
            .build(Instant::now());
        let candidate = Candidate::host(local, "udp").map_err(|_| TRANSPORT)?;
        rtc.add_local_candidate(candidate).ok_or(TRANSPORT)?;
        Ok(Self {
            rtc,
            socket,
            local,
            buffer: vec![0; 65_536].into_boxed_slice(),
        })
    }

    pub(super) fn offer(&mut self) -> Result<(Mid, String, SdpPendingOffer)> {
        let mut changes = self.rtc.sdp_api();
        let mid = changes.add_media(MediaKind::Audio, Direction::SendOnly, None, None, None);
        let (offer, pending) = changes.apply().ok_or(SIGNALING)?;
        Ok((mid, offer.to_sdp_string(), pending))
    }

    pub(super) async fn connect(&mut self, pending: SdpPendingOffer, answer: &str) -> Result<()> {
        if answer.len() > 65_536 {
            return Err(SIGNALING);
        }
        let answer = SdpAnswer::from_sdp_string(answer).map_err(|_| SIGNALING)?;
        self.rtc
            .sdp_api()
            .accept_answer(pending, answer)
            .map_err(|_| SIGNALING)?;
        while !self.rtc.is_connected() {
            self.step(Instant::now() + Duration::from_secs(1)).await?;
        }
        Ok(())
    }

    pub(super) async fn play(&mut self, mid: Mid, clip: OpusClip) -> Result<()> {
        let mut next = Instant::now();
        for (index, packet) in clip.0.iter().enumerate() {
            self.until(next).await?;
            let writer = self.rtc.writer(mid).ok_or(SIGNALING)?;
            let pt = writer
                .payload_params()
                .find(|p| p.spec().codec == Codec::Opus)
                .ok_or(SIGNALING)?
                .pt();
            let stamp = MediaTime::new(index as u64 * 960, Frequency::FORTY_EIGHT_KHZ);
            writer
                .write(pt, Instant::now(), stamp, Arc::clone(packet))
                .map_err(|_| TRANSPORT)?;
            next = (next + FRAME).max(Instant::now() + FRAME / 2);
        }
        self.until(next + Duration::from_millis(100)).await
    }

    async fn until(&mut self, deadline: Instant) -> Result<()> {
        while Instant::now() < deadline {
            self.step(deadline).await?;
        }
        Ok(())
    }

    pub(super) async fn step(&mut self, deadline: Instant) -> Result<Option<Event>> {
        match self.rtc.poll_output().map_err(|_| TRANSPORT)? {
            Output::Timeout(at) => self.receive(at, deadline).await?,
            Output::Transmit(packet) => {
                self.socket
                    .send_to(&packet.contents, packet.destination)
                    .await
                    .map_err(|_| TRANSPORT)?;
            }
            Output::Event(Event::IceConnectionStateChange(IceConnectionState::Disconnected)) => {
                return Err(Error::Voice("peer disconnected"));
            }
            Output::Event(event) => return Ok(Some(event)),
        }
        Ok(None)
    }

    async fn receive(&mut self, at: Instant, deadline: Instant) -> Result<()> {
        let input = tokio::select! {
            biased;
            () = sleep_until(at.min(deadline).into()) => {
                if deadline < at { return Ok(()) }
                Input::Timeout(Instant::now())
            }
            result = self.socket.recv_from(&mut self.buffer) => {
                let (size, source) = result.map_err(|_| Error::Voice("UDP receive failed"))?;
                let Ok(contents) = self.buffer[..size].try_into() else { return Ok(()) };
                let packet = Receive { proto: Protocol::Udp, source, destination: self.local, contents };
                Input::Receive(Instant::now(), packet)
            }
        };
        self.rtc.handle_input(input).map_err(|_| TRANSPORT)
    }
}
