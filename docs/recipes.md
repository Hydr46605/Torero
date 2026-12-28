# Torero recipes

The examples below use the default features. They compile in `cargo test`.
Network examples are marked `no_run`: supply a client and IDs from your own bot.

## Add one command

Use this for a new command, not on each startup. A failed network response
does not tell you whether the server created the command.

```rust,no_run
use torero::prelude::*;

async fn deploy(client: &Client, server: ServerId) -> Result<()> {
    let app = client.fetch_bot_application().await?;
    let command = Command::chat("ping", "Check the connection");
    client.create_command(&app.id, &command, &Scope::Server(server)).await
}
```

## Send an audio attachment

Upload bytes first, then attach the returned file to a message in the same
channel. The SDK will not fetch URLs or read paths provided by chat users.
It caps each upload at 25,000,000 bytes. Matador may enforce a smaller limit.

```rust,no_run
use torero::prelude::*;

async fn send_clip(client: &Client, channel: &MatadorId, ogg: Vec<u8>) -> Result<()> {
    let file = client.channel(channel).upload("intro.ogg", ogg).await?;
    let message = MessagePayload::new("Today's introduction").with_file(file);
    client.send_message(channel, &message).await
}
```

## Start a discussion

```rust,no_run
use torero::prelude::*;

async fn discuss(client: &Client, message: &Message) -> Result<MatadorId> {
    client.channel(&message.channel_id)
        .thread_from_message(&message.id, "Questions")
        .await
}
```

## Schedule a server event

```rust,no_run
use torero::prelude::*;
use torero::resources::ScheduledEvent;

async fn schedule(client: &Client, server: &ServerId, start: u64) -> Result<()> {
    let end = start.checked_add(3600).ok_or(Error::InvalidInput("time overflow"))?;
    let event = ScheduledEvent::new("Office hours", "Studio", start..end)?;
    client.server(server).schedule(&event).await
}
```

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

Each handler returns `Result<Reply>`. Torero matches the kind and full name.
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
