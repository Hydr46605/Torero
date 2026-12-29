# Voice calls and audio files

To post a recording for people to open later, [send an attachment](recipes.md#send-an-audio-attachment).
For live playback, Torero joins a call, sends one Opus track over WebRTC and
leaves the seat Matador assigned. It does not open a microphone, receive
other people's audio, or ring anyone automatically.

## Try the decoder offline

The repository includes a short synthetic 440 Hz tone. Inspect it on your own
machine without contacting Matador:

```sh
cargo run --locked --features voice --example voice -- tests/tone.ogg
```

The example prints `380ms`, the duration of 19 encoded packets including codec
padding. It does not play through your speakers. Run the loopback peer test
to check delivery without a Matador account:

```sh
cargo test --locked --all-features web_rtc_peer_receives
```

## Prepare a clip

The built-in player accepts a single mono or stereo Ogg Opus stream with one
20 ms frame per packet. The local limits are ten minutes and 25,000,000 bytes.
Torero checks the container and packet framing, not the decoded waveform.
Convert a trusted local file with FFmpeg if needed:

```sh
ffmpeg -i intro.wav -vn -ar 48000 -ac 2 -c:a libopus -b:a 96k -frame_duration 20 intro.ogg
```

## Join and play

Enable `features = ["voice"]` in your Torero dependency. Pass a local interface
address that can reach the media server. The example below expects preloaded
audio; avoid file I/O or long playback inside an interaction handler.

```rust,no_run
use std::net::IpAddr;
use torero::prelude::*;
use torero::voice::OpusClip;

async fn play(client: &Client, room: &MatadorId, ip: IpAddr, clip: OpusClip) -> Result<()> {
    client.voice().play(room, ip, clip).await
}
```

To run the example against Matador, set `MATADOR_TOKEN` and pass
`intro.ogg --play CHANNEL_ID LOCAL_IP` after `--`. This makes a real call.
Only use a channel where participants expect the bot.

## Play several clips

Build `OpusClip::playlist(&[intro, announcement])?` before joining. Pass the
result to `play` like any other clip. Torero reuses the encoded packets and
keeps a single timeline. It does not crossfade or trim encoder padding.
Repeated packets count again toward the ten-minute and 25 MB limits.

## Call controls

No media feature is needed to update the bot's own voice flags.

```rust,no_run
use torero::prelude::*;
use torero::voice::VoicePatch;

async fn mute(client: &Client) -> Result<()> {
    let patch = VoicePatch { mute: Some(true), ..Default::default() };
    client.voice().update(&patch).await?;
    Ok(())
}
```

Serialize updates with call changes: only leave accepts a seat guard.
`move_member` and `set_speaker` address a participant in a specific room.
Check moderator access separately. The [community reference](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt#L557-L560)
lists the fields but does not confirm successful moderation by a bot.

## Operational limits

- `play` advertises the selected host address via SDP. The built-in peer uses
  direct UDP, without a relay or automatic interface selection. Restricted
  networks may need a separate WebRTC implementation.
- One client and its clones share one playback slot. A second clip fails
  instead of interrupting a call. Separate clients cannot coordinate that lock.
- Dropping the playback future requests cancellation. Keep Tokio running so
  Torero can receive the seat and send a bounded leave request. If the join
  response is lost, the bot cannot safely guess which seat to leave.
- A moderator move or disconnect arrives as `GatewayEvent::Voice`. Handle
  `Move` and `End` in your application; the player does not automatically
  follow people to another room. Check both channel and user for `End`.
- To run your own media stack, call `voice.join` with a local SDP offer, apply
  `joined.answer()` to your peer and finish with `voice.leave(joined.seat())`.
  Never log SDP or take an offer from chat input.

The signaling contract comes from [Bjarnos's bot API](https://github.com/Bjarnos/matador-chat/blob/e858364189c07608d36d9e9f3ce62d0377b35e22/matador/api.py#L578-L648).
The automated test uses a second WebRTC peer on loopback, not a production
Matador call. The SDK makes no claim about native voice-note rendering.
