# Changelog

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
