//! Call signaling works with any WebRTC implementation. Enable `voice` for
//! send-only, paced Ogg Opus playback over a host UDP candidate.

#[cfg(feature = "voice")]
mod clip;
#[cfg(feature = "voice")]
mod peer;
#[cfg(feature = "voice")]
mod playback;
#[cfg(all(test, feature = "voice"))]
mod tests;

#[cfg(feature = "voice")]
pub use clip::OpusClip;

use std::fmt;

use serde::Deserialize;

use crate::Client;

pub struct Voice<'a>(pub(crate) &'a Client);

/// A call generation. A stale leave request must not end a newer call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Seat(pub u64);

#[derive(Deserialize)]
pub(crate) struct State {
    pub(crate) seat: Seat,
}

/// SDP may contain network addresses and temporary credentials.
#[derive(Deserialize)]
pub struct Joined {
    pub(crate) answer: String,
    pub(crate) state: State,
}

impl Joined {
    pub fn answer(&self) -> &str {
        &self.answer
    }

    pub fn seat(&self) -> Seat {
        self.state.seat
    }
}

impl fmt::Debug for Joined {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Joined")
            .field("seat", &self.seat())
            .finish_non_exhaustive()
    }
}
