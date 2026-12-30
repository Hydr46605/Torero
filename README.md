<p align="center">
  <a href="https://github.com/Hydr46605/Torero/blob/main/assets/brand/originals/Torero.gif"><img src="https://raw.githubusercontent.com/Hydr46605/Torero/main/assets/brand/torero.png" width="100%" alt="Torero: open the animated wordmark"></a>
</p>

<p align="center">
  <strong>Build Matador bots in Rust.</strong><br>
  Route commands, follow gateway events and play audio over WebRTC.
</p>

<p align="center">
  <a href="https://hydr46605.github.io/Torero/">Interactive examples</a> |
  <a href="https://docs.rs/torero">Rust API</a> |
  <a href="https://github.com/Hydr46605/Torero/blob/main/docs/getting-started.md">Test server guide</a> |
  <a href="https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md">Recipes</a> |
  <a href="https://github.com/Hydr46605/Torero/blob/main/docs/voice.md">Voice</a> |
  <a href="https://github.com/Hydr46605/Torero/releases">Releases</a>
</p>

<p align="center">
  <a href="https://github.com/Hydr46605/Torero/blob/main/CONTRIBUTING.md#ai-assisted-development"><img src="https://raw.githubusercontent.com/Hydr46605/Torero/main/docs/ai-assisted.svg" alt="AI-assisted development" width="112" height="24"></a>
</p>

Torero is an independent SDK for [Matador](https://matador.chat). It is not
affiliated with Matador or Relic Inc. Use a bot account from the developer
portal, never a personal session.

## Install

In a Rust binary project, run:

```sh
cargo add torero@1.10
cargo add tokio --features macros,rt-multi-thread
```

Want to try it offline first? From the [repository](https://github.com/Hydr46605/Torero),
run `cargo run --locked --example bot`. It prints the `/status` definition
without reading a token or contacting Matador.

## Answer `/ping`

Create a bot in the [developer portal](https://matador.chat/developers) and
give it access to a test server. Set `MATADOR_TOKEN` in the process environment.
Torero does not read `.env` files. Use this as `src/main.rs`:

```rust,no_run
use torero::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.chat("ping", "Check the connection", |_| async {
        Ok(Reply::private_message("Pong!"))
    })?;
    let bot = Bot::from_env(router)?;
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => bot.run().await,
        [mode, id] if mode == "add-server" => {
            let scope = Scope::Server(ServerId::parse(id)?);
            bot.create_command(CommandKind::Chat, "ping", scope).await
        }
        _ => Err(Error::InvalidInput("expected: [add-server SERVER_ID]")),
    }
}
```

1. Run `cargo run -- add-server 123` once, replacing `123` with the test
   server ID. This adds `/ping` without replacing other commands, then exits.
2. Run `cargo run` to listen. Send `/ping` in Matador. Only you should see `Pong!`.
3. On restart, use `cargo run` alone. Listening never registers commands.

Use `replace_commands` only when you own the entire command list in that scope.
If a create request times out, check the server before running it again.

## What are you building?

| Task | Start here |
| --- | --- |
| Answer buttons, menus, forms or suggestions | [Route a component][recipes] |
| Send audio as a file | [Upload a clip][files] |
| Download a file or edit a sent message | [Check delivery][delivery] |
| Play audio in a call | [Enable WebRTC playback][voice] |
| Post a poll or start a thread | [Channel recipes][polls] |
| Run events, assign roles or manage DMs | [Resource scopes][coverage] |
| Observe messages alongside commands | [Subscribe to events][events] |
| Check dropped observations and interaction deadlines | [Measure runtime load][metrics] |
| Inspect visible member roles and permission bits | [Read a server snapshot][snapshots] |
| Compare caller and bot roles | [Inspect permission evidence][evidence] |
| Patch a role or replace native filters | [Edit server resources][admin] |
| Track visible channels and members between reconnects | [Use a per-shard cache][cache] |
| Manage a webhook or read Home | [Integration recipes][hooks] |
| Switch the bot's picture | [Avatar example][avatar] |

## Runtime and transport

- `Client` handles identity, commands, answers, message history, replies,
  reactions, pins, typing and profile edits. Clones share a pool and send limits.
- `Gateway::listen` delivers typed events after `READY`, including channel
  message creation and edits. The callback runs in order; keep it short.
  `GatewayShard` selects one zero-based shard. Reconnect does not replay HTTP writes.
- `Bot` skips activity payloads unless an observer or `ServerCache` needs them. Choose `with_events`
  for optional notifications or `with_required_events` to stop on a full or closed
  queue. Neither mode replays missed events.
- `Router::route` dispatches locally without sending anything. `Bot` defaults to
  eight workers and a queue of 64. The 4.5-second budget includes queue time
  and reserves a second for HTTP. Avoid blocking or long-running handlers.
- For longer jobs, use the low-level client to send `Reply::working()` first,
  then `edit_interaction_answer` within fifteen minutes. Own the task and
  its deadline. Do not send a second initial answer from a managed handler.

Set `default-features = false` to omit the interaction runtime. Transport I/O
still requires a Tokio executor with time and networking enabled. Add
`features = ["voice"]` only for Opus playback. Sending audio attachments
and exchanging SDP work without that feature.

## Reference

The [coverage notes][coverage] distinguish Matador documentation from community
observations and local tests. Read the [security guide][security] before granting
server permissions. Production calls and profile edits still need live verification.

**AI-assisted development.** Contributors used AI tools while writing and
testing Torero. The SDK does not send your messages to an AI service.
[Development policy](https://github.com/Hydr46605/Torero/blob/main/CONTRIBUTING.md#ai-assisted-development)

Code and documentation: [MIT](https://github.com/Hydr46605/Torero/blob/main/LICENSE). The transport and worker model
originated in [Quesadilla](https://github.com/Hydr46605/Quesadilla/tree/v1.1.0).
The [artwork has separate terms](https://github.com/Hydr46605/Torero/blob/main/assets/brand/NOTICE.md).

[recipes]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#interactive-replies
[files]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#send-an-audio-attachment
[voice]: https://github.com/Hydr46605/Torero/blob/main/docs/voice.md
[polls]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#post-a-poll
[coverage]: https://github.com/Hydr46605/Torero/blob/main/docs/architecture/overview.md
[events]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#observe-events-alongside-commands
[delivery]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#check-delivery
[snapshots]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#inspect-a-server-snapshot
[cache]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#track-visible-members
[metrics]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#measure-runtime-load
[evidence]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#inspect-permission-evidence
[admin]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#edit-server-resources
[hooks]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#manage-a-webhook
[avatar]: https://github.com/Hydr46605/Torero/blob/main/docs/recipes.md#change-the-bot-avatar
[security]: https://github.com/Hydr46605/Torero/blob/main/SECURITY.md
