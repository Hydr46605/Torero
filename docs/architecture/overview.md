# Torero 0.1.0

Torero is an unofficial, bot-only Rust SDK for [Matador](https://matador.chat).
It extracts the protocol boundary from [Quesadilla 1.1.0](https://github.com/Hydr46605/Quesadilla/tree/v1.1.0)
under MIT. Quesadilla remains a standalone application. Its commands, configuration,
assets and release process do not belong in the SDK.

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

After `READY`, route events through a bounded worker queue. Include queue time
in the 4.5-second local budget. Reserve one second for the first answer and
never retry it. Stop accepting work before draining workers on shutdown.
The transport bounds reads, refuses redirects, limits rate-limit retries and
redacts tokens and interaction paths. Authorization and deferred work remain
application responsibilities.

## Verification and distribution

Test wire contracts against local HTTP and WebSocket fixtures. Include a complete
command-to-answer path, malformed input, reconnect, cancellation, duplicate
routes, private errors and both feature configurations. Compile examples and
README snippets, build rustdoc, audit dependencies and verify the packaged
crate from a separate consumer. No test requires a real account.

Use one `torero` package and a private GitHub repository. The first tag is
`v0.1.0`. A Cargo dry run does not reserve a name. Publishing the source to
crates.io is a separate decision.

## Protocol evidence

| Operation | Basis | Verification in Torero |
| --- | --- | --- |
| Bot identity, gateway, commands, answers, cards and channel messages | [Matador developer guide](https://matador.chat/developers/docs) and [Quesadilla's field notes](https://github.com/Hydr46605/Quesadilla/blob/v1.1.0/docs/matador.md) | HTTP fixtures and loopback gateway |
| Message pagination, reply targets, reactions, pins and typing | [Bjarnos bot API groups](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L71-L255) | Request paths, escaping, queries and bodies |
| Bot account profile, built-in avatar and media upload | [Bot](https://matador.bjarnos.dev/matador.html), [Account](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L743-L755), [Files](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L323-L347) | Fixtures assume a JSON string media name and a string profile ID. No live edits. |

The owner of a developer application is not the bot account. A profile
`avatar` is not a card `picture`, a developer application icon, a banner or
a decoration. The community SDK exposes decorations on its user-only surface.
Torero does not use an end-user credential or assume a bot can perform those edits.
