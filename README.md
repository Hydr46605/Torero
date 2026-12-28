<p align="center">
  <a href="https://github.com/Hydr46605/Torero/blob/main/assets/brand/originals/Torero.gif"><img src="assets/brand/torero.png" width="100%" alt="Torero: open the animated wordmark"></a>
</p>

<p align="center">
  <strong>Build Matador bots in Rust.</strong><br>
  Route commands, follow gateway events and play audio over WebRTC.
</p>

<p align="center">
  <a href="docs/getting-started.md">Run a bot</a> |
  <a href="docs/recipes.md">Recipes</a> |
  <a href="docs/voice.md">Voice</a> |
  <a href="docs/architecture/overview.md">API coverage</a> |
  <a href="CHANGELOG.md">Changes</a> |
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <a href="CONTRIBUTING.md#ai-assisted-development"><img src="docs/ai-assisted.svg" alt="AI-assisted development" width="112" height="24"></a>
</p>

Torero is an independent SDK for [Matador](https://matador.chat). It is not
affiliated with Matador or Relic Inc. Use a bot account from the developer
portal, never a personal session.

## Try it without a token

From a checkout, inspect the example bot's command list:

```sh
cargo run --locked --example bot
```

You should see `status` in the JSON output. The example does not contact
Matador. Follow the [test server guide](docs/getting-started.md) to check a
real connection, deploy the command and answer a button click.

## Add Torero to a project

For a private checkout or an unpacked release, put the SDK next to your app
and adjust `path` to the directory containing Torero's `Cargo.toml`:

```toml
[dependencies]
torero = { path = "../Torero" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Answer a command

```rust,no_run
use torero::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.chat("ping", "Check the connection", |_| async {
        Ok(Reply::private_message("Pong!"))
    })?;
    Bot::from_env(router)?.run().await
}
```

Listening does **not** register commands. Matador replaces the entire list in
one scope. Run `bot.replace_commands(Scope::Server(server_id)).await?` only
when deploying to a test server, or deliberately choose `Scope::Global`.
The runtime refuses an empty command list. The low-level `Client` accepts an
empty slice to clear a scope explicitly.

Set `MATADOR_TOKEN` in the process environment. Torero does not load `.env`.
To add a single command while preserving others, use `Client::create_command`.
See [recipes](docs/recipes.md) for component routing, attachments and profile edits.

## What are you building?

| Task | Start here |
| --- | --- |
| Answer buttons, menus, forms or suggestions | [Route a component](docs/recipes.md#interactive-replies) |
| Attach an audio file to a message | [Upload a clip](docs/recipes.md#send-an-audio-attachment) |
| Play audio in a call | [Enable WebRTC playback](docs/voice.md) |
| Post a poll or start a thread | [Channel recipes](docs/recipes.md#post-a-poll) |
| Run events, assign roles or manage DMs | [Resource scopes](docs/architecture/overview.md) |
| Observe messages alongside commands | [Subscribe to events](docs/recipes.md#observe-events-alongside-commands) |
| Switch the bot's picture | [Avatar example](docs/recipes.md#change-the-bot-avatar) |

## Runtime and transport

- `Client` handles identity, commands, answers, message history, replies,
  reactions, pins, typing and profile edits. Clones share a pool and send limits.
- `Gateway::listen` delivers typed events after `READY`, including channel
  message creation and edits. The callback runs in order; keep it short.
  `GatewayShard` selects one zero-based shard. Reconnect does not replay HTTP writes.
- `Router::route` dispatches locally without sending anything. `Bot` uses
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

Run `cargo doc --locked --all-features --no-deps --open` to browse the local
Rust API. The [coverage notes](docs/architecture/overview.md) distinguish
documented behavior from community observations. Read [security guidance](SECURITY.md)
before deploying a bot with permissions to manage a server.

**AI-assisted development.** Contributors used AI tools while writing and
testing Torero. The SDK does not send your messages to an AI service.
[Development policy](CONTRIBUTING.md#ai-assisted-development)

Code and documentation: [MIT](LICENSE). The transport and worker model
originated in [Quesadilla](https://github.com/Hydr46605/Quesadilla/tree/v1.1.0).
The [artwork has separate terms](assets/brand/NOTICE.md).
