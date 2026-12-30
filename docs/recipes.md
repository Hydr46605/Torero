# Torero recipes

The examples below use the default features. They compile in `cargo test`.
Network examples are marked `no_run`: supply a client and IDs from your own bot.

## Add one command

If you use the runtime, prefer `Bot::create_command` to deploy the definition
already bound to a handler. For a separate deployment tool without a router,
send the definition directly. A network failure does not tell you whether
the server created the command. Check before trying again.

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

## Check delivery

Use `Channel::send` when you need the returned message ID. The older
`Client::send_message` still ignores the success body. An empty success
response means `Ok(None)`, not an invitation to resend.

```rust,no_run
use torero::prelude::*;

async fn publish(client: &Client, id: &MatadorId) -> Result<()> {
    let channel = client.channel(id);
    if let Some(sent) = channel.send(&MessagePayload::new("Sign-ups open")).await? {
        channel.edit_message(&sent.id, &MessagePayload::new("Sign-ups closed")
            .clear_buttons().clear_menus()).await?;
    }
    Ok(())
}
```

On edit, omitted collections stay unchanged. Clearing a collection sends
an empty array. If decoding a receipt fails, check the channel before retrying.

Choose the smallest acceptable download limit. A filename is a single
remote name, not a local path. No file is created and no decoder runs.

```rust,no_run
use torero::prelude::*;

async fn clip_size(client: &Client, file: &MatadorId) -> Result<usize> {
    let clip = client.download_file(file, "notice.ogg", 512 * 1024).await?;
    Ok(clip.as_ref().len())
}
```

## Post a poll

Choices keep their order. `channel.vote(&message_id, &[0])` selects the first
choice as the bot. Creating a poll does not cast a vote.

```rust,no_run
use torero::prelude::*;

async fn choose_time(client: &Client, channel: &MatadorId) -> Result<()> {
    let poll = Poll::new("When should we meet?", &["Morning", "Afternoon"], 24)?;
    let message = MessagePayload::default().with_poll(poll);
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

## Observe events alongside commands

`with_events` sends observations to a bounded Tokio channel. It does not send
interaction tokens to the observer. Keep draining it: when full, the newest
observation is dropped so a stalled consumer cannot delay command answers.
Use `Gateway::listen` instead when your application needs backpressure.
For a consumer that cannot continue after a missed observation, use
`with_required_events`. A full queue ends the run with `Error::EventQueueFull`.
A failed send to a closed receiver returns `Error::EventReceiverClosed`.
Neither error retries the missed event or reconnects the bot. Invalidate
local state before restarting. Already accepted interactions can still finish.

```rust,no_run
use torero::prelude::*;

async fn run(bot: Bot) -> Result<()> {
    let (events, mut feed) = tokio::sync::mpsc::channel(32);
    let listener = bot
        .with_activity_filter(|kind| matches!(kind, "MEMBER_JOIN" | "MEMBER_LEAVE"))
        .with_required_events(events)
        .run();
    let observe = async {
        while let Some(event) = feed.recv().await {
            match event {
                GatewayEvent::Ready(ready) => println!("Connected to {} servers", ready.server_ids().len()),
                GatewayEvent::MemberJoined(_) => println!("Member joined"),
                GatewayEvent::MemberLeft(_) => println!("Member left"),
                _ => {}
            }
        }
    };
    let (result, ()) = tokio::join!(listener, observe);
    result
}
```

The filter takes a wire event name and runs before decoding the observer's event.
`READY` and `INTERACTION` bypass the filter. Only `READY` also reaches the
observer. This saves local work, not network traffic.

## Measure runtime load

One bot can keep a small queue while a separate task reads counters from
a clone. For a short run, inspect totals after shutdown:

```rust,no_run
use torero::prelude::*;
use torero::runtime::RuntimeMetrics;

async fn run(bot: Bot, stop: impl std::future::Future<Output = ()>) -> Result<()> {
    let metrics = RuntimeMetrics::default();
    let result = bot.with_worker_limits(4, 16)?
        .with_metrics(metrics.clone())
        .run_until(stop).await;
    let totals = metrics.snapshot();
    println!("{} rejected, {} expired, {} failed answers",
        totals.rejected, totals.expired, totals.answer_errors);
    result
}
```

Read `cache.usage()` while connected: disconnect clears retained entries.
Use one metrics handle per shard for separate totals. Counters survive a
reconnect. They are independent and need not add up during processing or
after forced shutdown. An HTTP failure does not mean an answer was never
received. Never retry an initial answer based on these numbers.

`observer_full` means the observer could not keep up. `rejected` counts
interactions refused by the worker queue, while `expired` counts jobs that
were already accepted. If deadlines expire, shorten handlers before
increasing the queue. Filtered activity and malformed frames do not reach
the workers and are not counted as rejected jobs.

## Inspect a server snapshot

Call `gateway.with_server_snapshots()` before `listen`, or use
`bot.with_server_snapshots().with_events(events)`. Each `READY` describes
one shard at one instant. Replace any previous snapshot on reconnect.
Without this option the observed `READY` only exposes IDs, even if you
enable a separate cache.

```rust
use torero::events::ReadyEvent;
use torero::prelude::*;

fn listed_voice_roles(ready: &ReadyEvent, server: &ServerId, user: &MatadorId) -> Option<bool> {
    let bits = ready.server(server)?.listed_role_bits(user)?;
    Some(bits.contains(PermissionMask::CONNECT | PermissionMask::SPEAK))
}
```

`None` means unknown, for example if the portal hides membership. `Some(false)`
means the listed roles lack at least one bit. Neither result tells you whether
Matador will let the person speak. A snapshot does not resolve ownership,
channel overwrites, role order or later changes. Never authorize moderation
from this check.

## Track visible members

Use `ServerCache` when a command needs a more recent view than the
connection snapshot. Give each shard its own cache. Cloning the handle
shares its data with a handler without opening another connection.

```rust,no_run
use torero::prelude::*;

fn directory_bot(client: Client) -> Result<Bot> {
    let cache = ServerCache::default();
    let reader = cache.clone();
    let mut router = Router::new();
    router.chat("visible", "Count members visible to this bot", move |ctx| {
        let cache = reader.clone();
        async move {
            let count = ctx.ids().server_id.as_ref()
                .and_then(|id| cache.server(id))
                .and_then(|server| server.members().map(|members| members.len()));
            let text = match count {
                Some(n) => format!("Visible members: {n}"),
                None => "Member count unavailable.".to_owned(),
            };
            Ok(Reply::private_message(text))
        }
    })?;
    Ok(Bot::new(client, router).with_server_cache(cache))
}
```

The cache updates before the gateway filters or queues observations. It
needs neither `with_events` nor `with_server_snapshots`. With a custom
listener use `gateway.with_server_cache(cache.clone()).listen(...)`.
One listener owns the cache until it stops, including during reconnect delays.

`server()` returns an immutable snapshot. A retained snapshot will not
change when a member leaves. Fetch another one to see the latest observation.
`CacheStatus::Ready` means that Torero processed a `READY`, not that the
bot can see everyone. Missing lists remain unknown. Never use a count,
role list or permission bit from this cache to approve a privileged action.

The default budget is 100,000 entries per shard. Use `ServerCache::with_limit`
to set a different budget. If `status()` reports `Invalid` or `LimitExceeded`,
the cache stays empty until a new valid `READY`. Commands can still run.
See [cache limits and recovery](architecture/overview.md#server-cache).

## Inspect permission evidence

For diagnostics, compare the person who triggered the interaction with the
bot from the same gateway session. Neither result is an authorization check.

```rust
use torero::prelude::*;
use torero::events::{InteractionContextIds, PermissionGap};

fn bot_conflicts(cache: &ServerCache, ids: &InteractionContextIds)
    -> std::result::Result<Option<PermissionMask>, PermissionGap>
{
    let report = cache.interaction_roles(ids)?;
    Ok(report.bot?.overwrites.map(|rules| rules.conflicts()))
}
```

To inspect a single listed role rather than a member's combined rules,
use `snapshot.role_overwrite(&channel, &role)`. A missing role, channel or
rule list returns `None`; a known list without that role returns zero flags.
The result describes the direct rule, not effective access.

For the member report, `None` means the overwrite list was unavailable. An empty mask means no
observed conflict, not permission to act. `report.actor` is independent of
`report.bot`. Positions are raw numbers. Do not infer which end outranks
the other, a default role, or whether a member rule overrides a role rule.

## Edit server resources

Authorize the operator separately before issuing a write. A role patch
that only changes `mentionable` leaves its permissions intact.

```rust,no_run
use torero::prelude::*;
use torero::resources::RolePatch;

async fn limit_mentions(client: &Client, server: &ServerId, role: &MatadorId) -> Result<()> {
    let patch = RolePatch { mentionable: Some(false), ..Default::default() };
    client.server(server).edit_role(role, &patch).await
}
```

`reorder_roles` and `reorder_channels` expect the complete desired order.
Never build it from a partial cache. For filters, read `filter_settings`,
inspect `get`, change a known field with `replace` and submit `replace_filters`.
This sends the whole policy. Coordinate concurrent editors and never log it.

## Open a private text channel

Follow the official guide at <https://matador.chat/developers/docs>, sections
*Servers / Making a channel* and *Finding a person*. Create the channel with
its overwrites in one request: the server ID is the everyone role, and the
rules apply from the first moment. The receipt must repeat the exact server,
parent, kind and rules you sent. An unknown receipt means the create may have
happened: do not retry, check the server first.

```rust,no_run
use torero::prelude::*;
use torero::resources::{Overwrite, Target};

async fn ticket_channel(
    client: &Client,
    server: &ServerId,
    category: &MatadorId,
    requester: MatadorId,
) -> Result<MatadorId> {
    let everyone = MatadorId::parse(server.as_str())?;
    let hide = Overwrite::new(Target::Role(everyone), PermissionMask::zero(), PermissionMask::VIEW_CHANNELS)?;
    let show = Overwrite::new(Target::Member(requester), PermissionMask::VIEW_CHANNELS, PermissionMask::zero())?;
    client.server(server).create_text_channel("ticket-1", category, &[hide, show]).await
}
```

Check fresh role evidence with `member(person).roles()` before trusting a
staff claim. The server members toggle must be on; a hidden list is an error,
never proof of no roles.

## Manage a webhook

Listing hooks returns metadata only. To rename an existing hook, check that
the operator is authorized, then select the ID from the intended server.

```rust,no_run
use torero::prelude::*;

async fn rename(client: &Client, server: &ServerId, id: &MatadorId) -> Result<()> {
    let hook = client.server(server).hooks().await?.into_iter()
        .find(|hook| hook.id == *id)
        .ok_or(Error::InvalidInput("hook not listed"))?;
    client.rename_hook(&hook, "Releases").await?;
    Ok(())
}
```

`create_hook` and `rotate_hook_key` return a `HookReceipt`. Keep the result
of `expose_path()` private. Rotation invalidates the old address. A response
error after a write does not establish that the write failed.

## Read Home

`client.home().post(&id)` reads a post and its replies. `feed`, `activity`,
`likes` and `unread` use a response type you select. Request one page at a
time and treat cursors as opaque. No Home read marks anything as seen.

## Inspect a server report

Select the response type at the call site. The community client documents
these paths but not a stable response schema. Prefer a small `Deserialize`
projection over retaining full reports, and never log the payload.

```rust,no_run
use serde::de::DeserializeOwned;
use torero::prelude::*;

async fn read_reports<T: DeserializeOwned>(client: &Client, server: &ServerId) -> Result<T> {
    client.server(server).reports().await
}
```

Reading reports never closes one. `close_report` changes server state and
requires a separate, authorized action.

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
