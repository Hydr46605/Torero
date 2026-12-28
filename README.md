# Torero

An unofficial Rust SDK for [Matador](https://matador.chat) bots. Use the HTTP
client and WebSocket gateway directly, or let `Bot` route commands and manage
the five-second reply deadline. Torero is independent of Matador and Relic Inc.

## Run the example offline

```sh
cargo run --locked --example bot
```

This prints the command list without reading a credential or connecting to Matador.
To use the checkout in another Rust project, point Cargo at the local directory:

```toml
[dependencies]
torero = { path = "../Torero" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## A first command

```rust,no_run
use torero::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let client = Client::new(BotToken::from_env()?)?;
    let mut router = Router::new();
    router.command(Command::chat("ping", "Check the connection"), |_| async {
        Ok(Reply::private_message("Pong!"))
    })?;
    Bot::new(client, router).run().await
}
```

Listening does **not** register commands. Matador replaces the entire list in
one scope. Run `bot.replace_commands(Scope::Server(server_id)).await?` only
when deploying to a test server, or deliberately choose `Scope::Global`.
The runtime refuses an empty command list. The low-level `Client` accepts an
empty slice to clear a scope explicitly.

The bundled example uses `/status` and a refresh button. Set `MATADOR_TOKEN`
in the process environment using a bot credential from the developer portal.
Torero does not load `.env`. Run these independently:

| Command | Effect |
| --- | --- |
| `cargo run --example bot -- probe` | Read the application ID, wait for `READY`, disconnect. |
| `cargo run --example bot -- replace-server 123` | **Replace** all commands in the specified server scope. Substitute your test server ID. |
| `cargo run --example bot -- listen` | Answer interactions until Ctrl+C. No registration or cleanup. |
| `cargo run --no-default-features --example events` | Decode a local message and build a reply without the bot runtime. |

## Interactive replies

```rust
use torero::prelude::*;

fn routes() -> Result<Router> {
    let mut router = Router::new();
    router.command(Command::chat("vote", "Start a private vote"), |_| async {
        let yes = Button::main_action(ComponentId::parse("vote:yes")?, "Yes")?;
        Ok(Reply::private_message("Continue?").with_button(yes))
    })?;
    router.button("vote", |ctx| async move {
        let result = match ctx.component_argument() {
            Some("yes") => "You chose yes.",
            _ => "Unknown choice.",
        };
        Ok(Reply::private_message(result).update())
    })?;
    Ok(router)
}
# assert_eq!(routes()?.commands().len(), 1);
# Ok::<(), torero::Error>(())
```

Each handler returns `Result<Reply>`. Match by interaction kind and full name.
Buttons, menus and forms also support a local `prefix:argument` convention.
Exact IDs win. Unmatched events are ignored. The runtime sends a generic private
answer for handler errors and never quotes an error in chat.

`Context` exposes typed options, selected values and normalized IDs. A missing
or contradictory identity becomes `None`. Check the server, channel and person
on every privileged action. A permission mask controls visibility, not access.

## Change the bot avatar

```rust,no_run
use torero::prelude::*;

async fn change_picture(client: &Client) -> Result<()> {
    let avatar = Avatar::named("star")?;
    client.update_profile(&ProfilePatch::avatar(avatar)).await
}
```

Preview the operation without connecting:

```sh
cargo run --example avatar -- named star
cargo run --example avatar -- file ./picture.png
```

Only `--apply` performs a real change. File mode uploads PNG, JPEG, GIF or
WebP bytes first. An upload can succeed even if the following profile edit fails.
Use `Client::upload_avatar` separately to save the returned name and switch
back to it later. `ProfilePatch` omits fields you leave unset.

**Evidence:** the bot profile and media calls follow the community
[Bot bindings](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/bot.py#L111-L126)
and [Account contract](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L743-L755).
They are tested against fixtures, not a production bot. This changes the
bot account, not the developer application icon. Banner and decoration edits
are not verified for bots and are not included.

## Choose the right layer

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
still requires a Tokio executor with time and networking enabled.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
cargo build --locked
cargo doc --locked --no-deps --open
cargo audit --deny warnings
```

Tests use loopback servers and synthetic credentials. The package includes
examples, tests and this guide. See the [changelog](CHANGELOG.md) for scope.

MIT. The protocol client and worker model originated in
[Quesadilla 1.1.0](https://github.com/Hydr46605/Quesadilla/tree/v1.1.0).
Both projects' copyright notices are in [LICENSE](LICENSE).
