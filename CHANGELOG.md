# Changelog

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
