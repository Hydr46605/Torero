use std::io::Cursor;
use std::sync::Arc;

use ogg::PacketReader;

use crate::{Error, Result};

const INVALID: Error =
    Error::Voice("expected one mono or stereo Ogg Opus stream with 20 ms packets");
const MAX_FRAMES: usize = 50 * 60 * 10;
const MAX_BYTES: usize = 25_000_000;

/// Preflight a bounded clip before joining. No decoder, files or subprocesses
/// run during playback. Use a blocking thread for large inputs.
#[derive(Clone)]
pub struct OpusClip(pub(super) Arc<[Arc<[u8]>]>);

impl OpusClip {
    pub fn from_ogg(data: &[u8]) -> Result<Self> {
        if data.len() > MAX_BYTES || !data.starts_with(b"OggS") {
            return Err(INVALID);
        }
        let mut reader = PacketReader::new(Cursor::new(data));
        let serial = headers(&mut reader)?;
        let mut frames = Vec::new();
        let mut ended = false;
        while let Some(packet) = reader.read_packet().map_err(|_| INVALID)? {
            if ended || packet.stream_serial() != serial || frames.len() >= MAX_FRAMES {
                return Err(INVALID);
            }
            ended = packet.last_in_stream();
            validate_frame(&packet.data)?;
            frames.push(Arc::from(packet.data));
        }
        if !ended || frames.is_empty() {
            return Err(INVALID);
        }
        Ok(Self(frames.into()))
    }

    /// Join validated clips into one timeline without copying encoded audio.
    /// At most ten minutes and 25 MB of Opus payload, including repetitions.
    pub fn playlist(clips: &[Self]) -> Result<Self> {
        if clips.is_empty() {
            return Err(Error::Voice("empty playlist"));
        }
        let mut count = 0;
        let mut bytes = 0;
        for clip in clips {
            count += clip.0.len();
            if count > MAX_FRAMES {
                return Err(Error::Voice("playlist exceeds ten minutes"));
            }
            bytes += clip.0.iter().map(|packet| packet.len()).sum::<usize>();
            if bytes > MAX_BYTES {
                return Err(Error::Voice("playlist exceeds 25 MB"));
            }
        }
        let mut frames = Vec::with_capacity(count);
        for clip in clips {
            frames.extend_from_slice(&clip.0);
        }
        Ok(Self(frames.into()))
    }

    /// Nominal packet time, excluding connection setup and transport drain.
    pub fn duration(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.0.len() as u64 * 20)
    }
}

fn headers(reader: &mut PacketReader<Cursor<&[u8]>>) -> Result<u32> {
    let head = reader.read_packet_expected().map_err(|_| INVALID)?;
    let tags = reader.read_packet_expected().map_err(|_| INVALID)?;
    if head.data.len() != 19
        || !head.data.starts_with(b"OpusHead\x01")
        || !matches!(head.data[9], 1 | 2)
        || head.data[18] != 0
        || !tags.data.starts_with(b"OpusTags")
        || tags.stream_serial() != head.stream_serial()
    {
        return Err(INVALID);
    }
    Ok(head.stream_serial())
}

// RFC 6716 section 3.1: accept only one 20 ms frame per RTP packet.
fn validate_frame(data: &[u8]) -> Result<()> {
    if !(2..=1276).contains(&data.len())
        || data[0] & 3 != 0
        || !matches!(data[0] >> 3, 1 | 5 | 9 | 13 | 15 | 19 | 23 | 27 | 31)
    {
        return Err(INVALID);
    }
    Ok(())
}
