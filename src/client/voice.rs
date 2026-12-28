use reqwest::Method;
use serde::Serialize;

use super::{Client, RequestSpec};
use crate::ids::MatadorId;
use crate::voice::{Joined, Seat, Voice};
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

    /// Requires moderator permissions in the indicated voice channel.
    pub async fn disconnect(&self, channel: &MatadorId, person: &MatadorId) -> Result<()> {
        let route = "/channels/{channel}/voice/{person}";
        let path = format!("/channels/{channel}/voice/{person}");
        self.0
            .execute(RequestSpec::new(Method::DELETE, route, path).private_once())
            .await
    }
}
