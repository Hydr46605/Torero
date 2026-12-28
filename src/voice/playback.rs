use std::net::IpAddr;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::timeout;

use super::peer::Peer;
use super::{OpusClip, Voice};
use crate::ids::MatadorId;
use crate::{Client, Error, Result};

struct Playback {
    client: Client,
    channel: MatadorId,
    clip: OpusClip,
    interface: IpAddr,
}

impl Voice<'_> {
    /// Play one clip, then leave the granted seat. Dropping this future signals
    /// cancellation; keep the executor alive for the bounded leave request.
    pub async fn play(&self, channel: &MatadorId, interface: IpAddr, clip: OpusClip) -> Result<()> {
        let permit = self
            .0
            .playback
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Voice("another clip is playing"))?;
        let task = Playback {
            client: self.0.clone(),
            channel: channel.clone(),
            clip,
            interface,
        };
        let (mut done, result) = oneshot::channel();
        tokio::spawn(async move {
            let outcome = task.run(&mut done).await;
            drop(permit);
            let _ = done.send(outcome);
        });
        result
            .await
            .map_err(|_| Error::Voice("playback task stopped"))?
    }
}

impl Playback {
    async fn run(self, done: &mut oneshot::Sender<Result<()>>) -> Result<()> {
        let mut peer = Peer::bind(self.interface).await?;
        let (mid, offer, pending) = peer.offer()?;
        if done.is_closed() {
            return Ok(());
        }
        let voice = self.client.voice();
        // Finish signaling even on cancellation: only the answer identifies our seat.
        let joined = voice.join(&self.channel, &offer).await?;
        let session = async {
            bounded(
                Duration::from_secs(15),
                peer.connect(pending, joined.answer()),
            )
            .await?;
            let budget = self.clip.duration() + Duration::from_secs(20);
            bounded(budget, peer.play(mid, self.clip)).await
        };
        let result = tokio::select! {
            biased;
            () = done.closed() => Ok(()),
            result = session => result,
        };
        let leave = voice.leave(joined.seat()).await;
        result.and(leave)
    }
}

async fn bounded(budget: Duration, task: impl Future<Output = Result<()>>) -> Result<()> {
    timeout(budget, task)
        .await
        .map_err(|_| Error::Voice("WebRTC deadline exceeded"))?
}
