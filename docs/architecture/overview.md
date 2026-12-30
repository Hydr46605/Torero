# API coverage and runtime behavior

Torero is an unofficial, bot-only Rust SDK for [Matador](https://matador.chat).
Choose the smallest API that fits your bot. `Client` can make a single
request without starting the gateway. `Gateway` delivers events without
managing replies. `Bot` combines the two for interaction-based applications.

## What the SDK covers

| Task | Entry point |
| --- | --- |
| Identify a bot or inspect commands | `Client::fetch_bot_application`, `fetch_commands` |
| Register commands | `Bot::create_command` for a bound handler, `Client::create_command` for a definition |
| Replace or remove commands | `replace_commands`, `Client::delete_command` |
| Answer, edit or withdraw an interaction | `Client::answer_interaction`, `edit_interaction_answer`, `withdraw_interaction_answer` |
| Read, reply, edit, delete and react | `Client::messages`, `MessagePayload`, `react`, `unreact` |
| Check the returned ID after sending or editing | `Channel::send`, `Channel::edit_message` |
| Inspect edits, reposts or submit a report | `Channel::message_edits`, `repost_info`, `report_message` |
| Retrieve bounded binary data | `Client::download_file`, `download_media` |
| Preview an invite or a public bot profile | `Client::invite_info`, `bot_card` |
| Upload a file, read pins, publish or remove previews | `Client::channel` |
| Create text, voice, stage, category, announcement or forum channels | `Client::server`, `ChannelKind` |
| Manage channel permissions | `Target`, `Overwrite`, `Channel::set_overwrite` |
| Start from a post or a new message, join, rename or leave | `Channel::start_thread`, `Client::thread` |
| Manage roles, moderate membership or schedule events | `Server`, `Member`, `ScheduledEvent` |
| Update role flags, order and native filters | `Server::edit_role`, `reorder_roles`, `reorder_channels`, `filter_settings`, `replace_filters` |
| Read an audit log, installed apps, bans, reports or filters | `Server::{audit_log, apps, bans, reports, filters}` with a caller-selected JSON projection |
| Close a report or inspect available commands | `Server::close_report`, `Channel::commands` |
| Inspect role membership at connection time | `Gateway::with_server_snapshots`, `ReadyEvent::server` |
| Read the latest observed server state | `Bot::with_server_cache` or `Gateway::with_server_cache`, then `ServerCache::server` |
| Compare the caller with the connected bot | `ServerCache::interaction_roles`, `ReadyEvent::interaction_roles` |
| Monitor load without retaining event contents | `Bot::with_metrics`, `RuntimeMetrics::snapshot`, `ServerCache::usage` |
| Read and edit the bot account | `Client::profile`, `update_profile`, `upload_avatar` |
| Search, forward, follow announcements or vote | `Channel::search`, `forward`, `follow_into`, `vote`, `Poll` |
| Open or leave a group conversation | `Client::open_dm`, `Client::dm` |
| Manage invites, read hook metadata or add emoji | `Server::invites`, `create_invite`, `hooks`, `add_emoji`, `Client::revoke_invite` |
| Manage webhook destinations | `Server::create_hook`, `Client::rename_hook`, `rotate_hook_key`, `delete_hook` |
| Read posts, feeds, activity and discovery | `Client::home`, `Server::listing` |
| Join, leave, ring, update voice flags, move or disconnect a participant | `Client::voice` |
| Play Ogg Opus clips on a shared timeline | [Voice feature](../voice.md) |

## Gateway events

Torero projects the fields it needs, not a complete copy of Matador's client state.
`READY` exposes server IDs, DM IDs and the bot ID when present. Server updates
are observations, not permission changes you can rely on for authorization.

| Events | Fields available |
| --- | --- |
| `INTERACTION` | Kind, name, ID, token, options, selections and consistent context IDs |
| `MESSAGE_CREATE`, `MESSAGE_UPDATE`, `MESSAGE_DELETE` | Channel and message IDs, content and author when supplied on create or update |
| `REACTION_ADD`, `REACTION_REMOVE` | Channel, message, user and emoji |
| `SERVER_CREATE`, `SERVER_UPDATE`, `SERVER_DELETE` | Server ID |
| `CHANNEL_CREATE`, `CHANNEL_DELETE` | Server and channel IDs |
| `MEMBER_JOIN`, `MEMBER_UPDATE`, `MEMBER_LEAVE` | Server and user IDs |
| `USER_UPDATE`, `ME_UPDATE`, `DM_CREATE`, `DM_DELETE` | Affected user or conversation ID |
| `TYPING_START`, `VOICE`, `VOICE_END` | Channel and user IDs |
| `VOICE_MOVE` | Destination channel or an explicit null for disconnect |

Unknown names and incomplete activity projections become `Ignored`. `Gateway`
skips those frames. `Bot::with_events` drops new observations on overflow;
`Bot::with_required_events` stops on the first failed send. `Gateway::listen`
backpressures the socket. None provides durable delivery or replay.
`with_activity_filter` skips unwanted observer payloads. Bots without
an observer do this automatically. Portal switches determine what reaches
the process. Cache updates happen before observer filtering.

## Server cache

`ServerCache` is optional, in memory and scoped to one active listener.
It stores visible server, role, channel and member identifiers and display
names, channel kinds and parents, overwrites, role masks and positions,
listed memberships and optional bot flags. It does not store messages,
tokens or DM contents. An unknown overwrite list is not an empty list.

| Input | Effect |
| --- | --- |
| `READY` | Replace the entire directory. A new connection starts with no readable state. |
| `SERVER_CREATE` / `SERVER_DELETE` | Replace one server or remove it. Later member and channel events cannot recreate it. |
| `SERVER_UPDATE` | Replace role and channel lists. An omitted or empty member list preserves the prior members. A nonempty list replaces them. |
| Member join, update or leave | Replace or remove one visible member. A missing role list clears the previous assignment to unknown. |
| Channel create or delete | Replace or remove a visible channel ID and its associated overwrites. |
| Disconnect, cancellation or terminal listener error | Clear the directory. Already returned snapshots remain independent. |

Individual changes cannot turn a hidden list into a complete list. The
cache follows the [community client's event shapes](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/cache.py#L58-L107).
If a relevant change is malformed or contradictory, reads return `None`
until another valid `READY`. The snapshot option still rejects malformed
detailed `READY` frames. Unknown event names have no effect.

Each server, member, role, channel, emoji name, overwrite and member-role assignment counts as
one entry. The default cap is 100,000 retained entries. Crossing it clears
the whole directory rather than silently evicting one server. Temporary
decoding allocations and snapshots retained by callers are outside the
budget. Reads share immutable data; a later write may copy a retained
collection. Release snapshots promptly.

## Boundaries

- **Core**: validated IDs and credentials, command definitions and permission masks,
  cards, forms, buttons, menus, options, messages and typed interaction answers.
- **Transport**: a cloneable HTTP client and a separately driven WebSocket gateway.
  Callers choose whether to use either or both. The official HTTPS origin is the
  default. Custom origins are explicit, with plain HTTP restricted to loopback.
- **Runtime**: the default `runtime` feature adds `Bot`, `Router` and `Context`.
  `--no-default-features` retains both transports and all wire types. The host
  owns the executor, tracing, cancellation, application state and authorization.

## Request flow

Bind handlers to typed commands or individual component routes. Reject duplicate
routes without mutating the original handler. Match commands by kind and name.
For components, try an exact ID before the prefix preceding `:`. The suffix
is input, not authorization. Handlers can capture shared state and return
fallible answers. Raw failures never become chat content.

Registration is a separate, explicit operation. Replacing a command list
requires selecting a server or the global scope. Starting, probing, reconnecting
and stopping never register commands. An empty router cannot erase a catalog.

After `READY`, route interactions through a bounded worker queue. Include queue time
in the 4.5-second local budget. Reserve one second for the first answer and
never retry it. Stop accepting work before draining workers on shutdown.
The transport bounds reads, refuses redirects, limits rate-limit retries and
redacts tokens and interaction paths. Authorization and deferred work remain
application responsibilities.

## Local limits and retries

| Boundary | Torero policy |
| --- | --- |
| HTTP reads | Up to 1 MiB per response, including chunked responses and error pages, except successful binary downloads |
| File and media downloads | Caller-specified cap of 1 to 25,000,000 bytes. Error pages use the smaller of this cap and 1 MiB. |
| Rate limits | At most three retries for eligible idempotent requests on HTTP 429. An interval above 60 seconds returns the error immediately. |
| Initial interaction answer | One attempt, at most four seconds and subject to the runtime deadline |
| Gateway | 2 MiB per WebSocket frame, 8 MiB per assembled message |
| Interaction | 256 KiB for the JSON `d` object, 1,024 options including nulls and 1,024 menu selections. The live gateway skips oversized interactions without closing the connection. |
| Managed workers | 1 to 64 workers and 1 to 1,024 queued interactions per shard. Defaults: 8 and 64. |
| Channel sends | Ten messages per eight seconds per channel, shared by clones of the same client |

These are SDK limits. Matador can impose stricter limits. `Retry-After` accepts
seconds or an HTTP date. A missing or malformed header normally falls back to
one second. Do not automatically repeat a failed write.

## Verification and distribution

Test wire contracts against local HTTP and WebSocket fixtures. Include a complete
command-to-answer path, malformed input, reconnect, cancellation, duplicate
routes, private errors and both feature configurations. Compile examples and
README snippets, build rustdoc, audit dependencies and verify the packaged
crate from a separate consumer. No test requires a real account.

Install with `cargo add torero@1.10`. To check an archive from a GitHub release,
verify its SHA-256 against the attached checksum before unpacking it. Use
the unpacked directory as a path dependency for offline testing.

## Protocol evidence

| Operation | Basis | Verification in Torero |
| --- | --- | --- |
| Bot profile banner | [Community profile fields](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt#L779-L790) | `set_profile_banner` sends a single-field patch with a media name. Read the bot profile back to verify acceptance. |
| Hooks, Home, activity and listings | [Community request and response shapes](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt) | Mock paths and receipts only. The reference does not confirm successful bot reads of posts or likes. |
| Server edits, role and channel ordering, filters and nicknames | [Community request fields](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt#L981-L1191) | Mock requests only. The reference did not complete the reorder operations with a bot. |
| Owner, numeric role positions and channel overwrites | [Community types](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt#L1291-L1368) | Synthetic integer positions and decimal masks. Rank direction, default roles, inheritance and precedence are not confirmed. |
| Message receipts, history, reports, reposts, downloads, invite and bot details | [Community bot client](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/api.py) | Mocked paths, ID checks, encoded segments, explicit byte limits, refused redirects and error privacy. No live requests. |
| Optional READY membership and role bits | [Community cache](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/cache.py), [permission names](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/permissions.py) | Synthetic frames and loopback reconnect. Not effective permissions. |
| `ServerSnapshot::emoji_names()` | [Community server and emoji shapes](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt#L1291-L1368) | Last snapshot only. Missing or malformed lists return `None`. Names do not prove ownership or permission to create or delete emoji. |
| Server inspection, report closure and channel commands | [Community bot routes](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/api.py) | Mocked paths, status handling and redaction. Response schemas and live access are unconfirmed. |
| Bot identity, gateway, commands, answers, cards and channel messages | [Matador developer guide](https://matador.chat/developers/docs) and [Quesadilla's field notes](https://github.com/Hydr46605/Quesadilla/blob/v1.1.0/docs/matador.md) | HTTP fixtures and loopback gateway |
| Message pagination, reply targets, reactions, pins and typing | [Bjarnos bot API groups](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L71-L255) | Request paths, escaping, queries and bodies |
| Channels, threads, uploads, membership, roles, events, polls, DMs, invites, hooks and single-command creation | [Community bot API](https://github.com/Bjarnos/matador-chat/blob/e858364189c07608d36d9e9f3ce62d0377b35e22/matador/api.py) | Mock requests and responses. Creation helpers accept a decimal string ID or an object with `id`. Lists expect arrays. |
| Event names and ID shapes | [Dispatch](https://github.com/Bjarnos/matador-chat/blob/e858364189c07608d36d9e9f3ce62d0377b35e22/matador/core.py#L63-L70), [cache](https://github.com/Bjarnos/matador-chat/blob/e858364189c07608d36d9e9f3ce62d0377b35e22/matador/cache.py#L58-L107) | Fixtures, not a promise that Matador emits every field on every event |
| Calls | [Community voice client](https://github.com/Bjarnos/matador-chat/blob/e858364189c07608d36d9e9f3ce62d0377b35e22/matador/voice.py) | Mock HTTP, real local UDP peers, Opus packet comparison |
| Bot account profile, built-in avatar and media upload | [Bot](https://matador.bjarnos.dev/matador.html), [Account](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L743-L755), [Files](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L323-L347) | Fixtures assume a JSON string media name and a string profile ID. No live edits. |

The owner of a developer application is not the bot account. A profile
`avatar` is not a card `picture`, a developer application icon, a banner or
a decoration. The community SDK exposes decorations on its user-only surface.
Torero does not use an end-user credential or assume a bot can perform those edits.

## Known gaps

The [bot route audit](bot-audit.md) compares method and path pairs and lists
the 36 operations missing at that audit's baseline.

The [community bot client](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/matador/bot.py)
is evidence for individual contracts, not an official list of bot rights.
Torero does not resolve effective permissions or recover events missed by Matador.
Other gaps include timeout semantics, Home writes and video.
Voice playback is send-only. The SDK exposes native polls and scheduled
events; it does not run a second voting or scheduling system.
