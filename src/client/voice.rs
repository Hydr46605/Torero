use reqwest::Method;
use serde::Serialize;
use serde_json::json;

use super::{Client, RequestSpec};
use crate::ids::MatadorId;
use crate::voice::{Joined, Seat, Voice, VoicePatch, VoiceState};
use crate::{Error, Result};

#[derive(Serialize)]
struct Offer<'a> {
    offer: &'a str,
}

impl Client {
    pub fn voice(&self) -> Voice<'_> {
        Voice(self)
    }
}

impl Voice<'_> {
    /// Submit an SDP offer once. This can replace the bot's current call.
    pub async fn join(&self, channel: &MatadorId, offer: &str) -> Result<Joined> {
        if offer.len() > 65_536 || !offer.starts_with("v=0") || offer.contains('\0') {
            return Err(Error::InvalidInput(
                "expected an SDP offer of at most 64 KiB",
            ));
        }
        let path = format!("/voice/{channel}");
        let request = RequestSpec::new(Method::PUT, "/voice/{channel}", path)
            .private_once()
            .json(&Offer { offer })?;
        self.0.decode(request).await
    }

    /// Change the current call once. Unlike leave, this route has no seat guard.
    /// Serialize it with joins and moves in the application.
    pub async fn update(&self, patch: &VoicePatch) -> Result<VoiceState> {
        if patch.mute.is_none() && patch.deaf.is_none() && patch.hand.is_none() {
            return Err(Error::InvalidInput("empty voice update"));
        }
        let spec = RequestSpec::new(Method::PATCH, "/voice", "/voice");
        self.0.decode(spec.private_once().json(patch)?).await
    }

    /// Leave only the granted call generation.
    pub async fn leave(&self, seat: Seat) -> Result<()> {
        let spec = RequestSpec::new(Method::DELETE, "/voice", "/voice")
            .private_once()
            .query("seat", seat.0.to_string());
        self.0.execute(spec).await
    }

    /// Ring a DM the bot has already joined. Playback never rings automatically.
    pub async fn ring(&self, dm: &MatadorId) -> Result<()> {
        self.ringing(Method::POST, dm).await
    }

    pub async fn decline_ring(&self, dm: &MatadorId) -> Result<()> {
        self.ringing(Method::DELETE, dm).await
    }

    async fn ringing(&self, method: Method, dm: &MatadorId) -> Result<()> {
        let spec = RequestSpec::new(
            method,
            "/channels/{channel}/ring",
            format!("/channels/{dm}/ring"),
        );
        self.0.execute(spec.private_once()).await
    }

    /// Move one participant from a known source channel. Requires moderation rights.
    pub async fn move_member(
        &self,
        from: &MatadorId,
        person: &MatadorId,
        to: &MatadorId,
    ) -> Result<()> {
        if from == to {
            return Err(Error::InvalidInput("identical voice channels"));
        }
        let spec = participant(Method::PATCH, from, person);
        self.0.execute(spec.json(&json!({"channel_id":to}))?).await
    }

    /// Request or revoke a participant's speaker status.
    pub async fn set_speaker(
        &self,
        channel: &MatadorId,
        person: &MatadorId,
        speaker: bool,
    ) -> Result<()> {
        let spec = participant(Method::PATCH, channel, person);
        self.0
            .execute(spec.json(&json!({"speaker":speaker}))?)
            .await
    }

    /// Requires moderator permissions in the indicated voice channel.
    pub async fn disconnect(&self, channel: &MatadorId, person: &MatadorId) -> Result<()> {
        self.0
            .execute(participant(Method::DELETE, channel, person))
            .await
    }
}

fn participant(method: Method, channel: &MatadorId, person: &MatadorId) -> RequestSpec {
    let route = "/channels/{channel}/voice/{person}";
    let path = format!("/channels/{channel}/voice/{person}");
    RequestSpec::new(method, route, path).private_once()
}
