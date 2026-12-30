# Changelog

## [1.12.0] - 2026-12-30

- Compare a channel's permission overwrites against an expected list with
  `ServerSnapshot::matches_channel_overwrites`. The comparison is exact:
  rule count, member and target, allow and deny must all match, and missing
  or duplicate rules never pass, member rules included. Read-only: it
  compares the stored rules and never computes effective access or
  inheritance.
- Create a private text channel in one request with
  `Server::create_text_channel`, sending the parent and every permission
  overwrite from the first moment. The receipt must match the request exactly;
  an uncertain or unexpected receipt is an error, never a silent retry.
- Read fresh role evidence for one member with `Member::roles`. Hidden or
  mismatched evidence is an error, never an empty list.

## [1.11.0] - 2026-12-30

- Read one role's direct allow and deny flags with
  `ServerSnapshot::role_overwrite(channel, role)`. Missing lists remain
  unknown, distinct from an explicit list with no matching role. No member
  rules, inherited permissions or precedence assumptions are included.

## [1.10.0] - 2026-12-30

- Surface role names, channel descriptions, overwrite presence and optional
  member bot flags without assuming permission precedence.
- Send role membership changes and role/channel creation only once.
- Read the bot's optional profile banner and set it from an uploaded media
  name with `Client::set_profile_banner`. Existing `ProfilePatch` literals
  continue to compile without a new field.

## [1.9.5] - 2026-12-29

- Expose the bot person ID supplied by READY through `ServerCache::bot_id`.
- Submit kick, ban and unban once and redact API error text.

## [1.9.4] - 2026-12-29

- Submit channel message deletions once. Do not replay a DELETE on HTTP 429
  or include server-provided text in the error.

## [1.9.3] - 2026-12-29

- Expose optional server names and usernames from scoped gateway snapshots.
  Member events retain the observed username, including ID-only departures
  when the attached cache knew the member. Debug output excludes names.

## [1.9.2] - 2026-12-29

- Expose visible text channel names and owner IDs in server snapshots.
  The opt-in `interaction-permissions` feature also exposes the current
  event's decimal permission mask in `InteractionContextIds`. With this
  feature use `..Default::default()` in context ID literals.

- Route incoming slash interactions marked `kind: "command"` to chat handlers.
  Continue accepting `"chat"` and leave command registration unchanged.

## [1.9.1] - 2026-12-29

### Keep channel reads in scope

- Decode nested thread channels and search hits while preserving flat rows.
- Reject conflicting identities, foreign thread parents and mixed-channel
  history, pin or search pages instead of returning out-of-scope messages.
- Reject repeated role assignments in detailed snapshots and live cache updates.

The [route audit](https://github.com/Hydr46605/Torero/blob/v1.9.1/docs/architecture/bot-audit.md)
lists unimplemented operations and distinguishes community observations from
local tests. No new endpoints or dependencies.

## [1.9.0] - 2026-12-29

### Measure overload and set worker limits

- Configure `Bot::with_worker_limits` per shard. Defaults remain eight
  workers and 64 pending jobs. Extra queue capacity never extends a deadline.
- Attach `RuntimeMetrics` to count accepted and rejected jobs, missing
  routes, timeouts, handler failures, panics, answer results and observer
  backpressure. Counters retain no names, IDs or payloads.
- Read `ServerCache::usage` without copying the directory. Retained snapshots
  share unaffected collections and repeated member data no longer forces a copy.

See [runtime diagnostics](https://github.com/Hydr46605/Torero/blob/v1.9.0/docs/recipes.md#measure-runtime-load)
and the [coverage notes](https://github.com/Hydr46605/Torero/blob/v1.9.0/docs/architecture/overview.md#known-gaps).

## [1.8.0] - 2026-12-29

### Control calls and play a sequence with one connection

- Combine preflighted clips with `OpusClip::playlist`. The clips share
  encoded packets and use one RTP timeline, join and seat-scoped leave.
  Repetitions count toward the ten-minute and 25 MB limits.
- Set the bot's mute, deaf and raised-hand flags. Request a participant
  move or speaker change. Signaling works without the media feature.

See [voice controls](https://github.com/Hydr46605/Torero/blob/v1.8.0/docs/voice.md#call-controls).
Playback is send-only. Tests use mock signaling and a local WebRTC peer.

## [1.7.0] - 2026-12-29

### Manage webhooks and read Home

- Create, rename and delete native hooks. Rotate a delivery address only on
  explicit request. `HookReceipt` keeps the credential out of debug output.
- Read a Home post and its replies, likes, a feed page, activity, the unread
  count or a server listing. These reads never acknowledge activity.
- Check hook and post IDs in responses and make one attempt per new request.

See the [integration recipe](https://github.com/Hydr46605/Torero/blob/v1.7.0/docs/recipes.md#manage-a-webhook).
Tests used mock HTTP only. Live bot access to individual posts and likes is unconfirmed.

## [1.6.0] - 2026-12-29

### Edit server resources without resetting unrelated fields

- Rename servers and channels, set server nicknames and patch role permissions,
  display and mention settings. Omitted fields are left alone.
- Submit ordered roles or a complete channel tree. Duplicate entries, missing
  parents and cycles fail locally. Live reorder behavior remains unverified.
- Read and replace server-bound native filters while preserving unrecognized
  fields. Replacement is a full write, not a merge with concurrent edits.

See the [administration recipe](https://github.com/Hydr46605/Torero/blob/v1.6.0/docs/recipes.md#edit-server-resources).

## [1.5.0] - 2026-12-29

### Inspect the caller and bot separately

- `ServerCache::interaction_roles` and `ReadyEvent::interaction_roles`
  report listed role bits, owner identity matches, numeric position ranges
  and matching channel overwrites. Missing data stays explicit.
- `ChannelBits::conflicts` identifies flags both allowed and denied.
  Neither a flag nor a position range proves authority to moderate.
- Count overwrites against the cache budget and reuse decoded cache events
  for delivery rather than parsing successful changes twice.

See the [permission recipe](https://github.com/Hydr46605/Torero/blob/v1.5.0/docs/recipes.md#inspect-permission-evidence).

## [1.4.0] - 2026-12-29

### Track server changes between reconnects

- Attach a `ServerCache` to `Bot` or `Gateway` to track visible channels,
  role masks and member assignments. There is no cache by default.
- Apply changes before observer filtering and queue delivery. Rebuild on
  `READY` and clear on disconnect, cancellation or listener failure.
- Set an entry budget per shard. Inconsistent data or an exceeded budget
  makes the cache unavailable rather than exposing a partial directory.
- Reject conflicting server IDs in detailed snapshot rows. Cached roles
  remain observations, not proof of effective permissions.

See the [member count example](https://github.com/Hydr46605/Torero/blob/v1.4.0/docs/recipes.md#track-visible-members)
and [recovery rules](https://github.com/Hydr46605/Torero/blob/v1.4.0/docs/architecture/overview.md#server-cache).
Tested with synthetic frames and loopback WebSockets, not a live Matador bot.

## [1.3.0] - 2026-12-29

### Choose how to handle gateway load

- `Bot::with_required_events` stops on a full or closed observer queue.
  `with_events` keeps its best-effort behavior. Neither mode replays events.
- `with_activity_filter` skips unwanted activity before decoding the payload.
  Bots without an observer skip it automatically. READY and commands still run.
- Reduce the initial WebSocket read buffer from 128 to 16 KiB. Keep the
  existing frame and message ceilings. Move HTTP request streaming to tests.
- Limit options and selections to 1,024 entries each, even within the 256 KiB
  interaction ceiling. Individual option values now have redacted debug output.

### Work with message receipts and files

- `Channel::send` and `edit_message` check response IDs and accept empty
  success bodies. Clear cards, buttons or menus explicitly on edit.
- Download a file or picture with a caller-chosen limit. The SDK never writes
  a local file. Inspect message edits, reposts, invite details and bot cards,
  or submit a single native message report.

See the [recipes](https://github.com/Hydr46605/Torero/blob/v1.3.0/docs/recipes.md)
and [coverage gaps](https://github.com/Hydr46605/Torero/blob/v1.3.0/docs/architecture/overview.md#known-gaps).
New HTTP contracts were tested with local fixtures.

## [1.2.0] - 2026-12-29

### Inspect a server without keeping a global cache

- Opt into `with_server_snapshots` on a gateway or bot to inspect visible
  channels, member roles and permission masks on `READY`. The default stays
  ID-only. Snapshot debug output contains counts, not member details.
- Combine 26 named `PermissionMask` bits and preserve unknown bits. These
  names come from community observations, not a complete authorization model.
- Read audit logs, apps, bans, reports, filters and channel commands into a
  caller-selected type. Close a report explicitly. These requests make one
  attempt and omit server text from errors.

See the [snapshot recipe](https://github.com/Hydr46605/Torero/blob/v1.2.0/docs/recipes.md#inspect-a-server-snapshot).
New contracts were tested locally, not against a production server.

## [1.1.0] - 2026-12-28

### Add one command without replacing the catalog

`Bot::create_command` looks up a registered handler by kind and name and
submits just that definition. An unknown route fails before any HTTP request.
The guide now uses `add-server`; `replace-server` remains available for
intentional full replacements. Starting a bot still makes no registration changes.

### Privacy and request limits

- Debug output for interactions, option collections, replies and outgoing
  messages omits user input. Errors on writes no longer include response
  text or codes that could repeat private content. Match on HTTP status instead.
- The gateway rejects positional envelopes and skips interactions whose
  `d` object exceeds 256 KiB. `parse_gateway_event` returns an error for them.
- Eligible 429 retries honor HTTP dates as well as seconds. If the requested
  delay exceeds 60 seconds, Torero returns the 429 instead of retrying early.

### Resource use

Decimal IDs now stay inline, including leading zeroes. Option lookup uses a
sorted sequence. The client reuses the authorization header and reads a
single-chunk HTTP response without a second body buffer. The 1 MiB limit
also applies when a server sends no `Content-Length`.

The public Rust API remains compatible with 1.0. Review the changes to error
details and interaction limits before upgrading. Tests use local HTTP,
WebSocket and WebRTC peers, not a production Matador account.

## [1.0.0] - 2026-12-28

First stable Rust API for the documented bot workflows. SemVer applies to
Torero's public API. It cannot freeze Matador's server behavior.

### New in 1.0

- Play Ogg Opus clips in calls with the optional `voice` feature. Exchange
  SDP, leave a specific seat, ring, decline and disconnect without that feature.
- Create polls, vote, forward, search, follow announcements and manage DMs.
  List and revoke invites, inspect webhook metadata and manage server emoji.
- Use `Router::chat` and `Bot::from_env` for small bots. Observe activity
  alongside commands with `Bot::with_events` and a bounded Tokio channel.
- Decode member, channel, reaction, message deletion, DM and voice events.
  Read bot and conversation IDs in `READY` when present.
- Avoid copying interaction option maps in workers. Reject ambiguous nested
  identities and redact errors that could reflect private signaling data.

### Upgrading from 0.2

Include a wildcard arm when matching the non-exhaustive `GatewayEvent` enum.
`SERVER_UPDATE` now emits `ServerUpdated` instead of `Ignored`. Edit only
mutable message fields: edits containing attachments or reply targets now
return an error locally. Registration remains explicit.

### Verification boundary

HTTP and gateway tests use local fixtures. Two WebRTC peers verify send-only
audio on loopback. Live Matador calls, production profile changes and server
administration have not been verified against a production account. The
player uses direct UDP and does not automatically follow moderator moves.

## [0.2.0] - 2026-12-28

### Server and channel tools

- Add a single command without replacing the current catalog.
- Scope channel, role, membership and scheduled event operations to a server.
- Manage threads, announcements, pins, channel permissions and link previews.
- Upload an attachment, including audio, and reject reuse in a different channel.
  Attachments are ordinary files, not live calls or native voice notes.
- Add a test-server walkthrough, compiled recipes, security guidance, original
  Torero artwork and an AI-assisted development disclosure.

These extensions follow community bot contracts. Tests exercise local HTTP
fixtures and loopback sockets; they do not change a production server.

## [0.1.0] - 2026-12-28

First standalone release of the unofficial Matador bot SDK.

- Extract the HTTP client, gateway, typed IDs, components and contract tests
  from Quesadilla 1.1.0. No application commands, CLI or dotenv dependency.
- Add explicit registration scopes and an optional interaction runtime with
  fallible routing, bounded workers and graceful shutdown.
- Support message events, history, reply targets, reactions, pins and typing.
- Add bot profile reads, partial edits and image uploads based on community
  contracts. Live avatar changes are not verified. No user sessions are used.
- Include runnable examples for offline events, a status bot and avatar changes.
