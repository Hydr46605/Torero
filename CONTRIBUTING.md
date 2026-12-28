# Contributing to Torero

Start with a failing test that shows what a bot author cannot do. A small
reproduction usually explains a protocol change better than a full bot.

## Where changes belong

- Put request paths, HTTP methods and retry decisions in `src/client/`.
- Keep wire types next to the domain they describe. Parse external IDs before
  using them in a path. Treat missing fields differently from an explicit reset.
- Decode incoming frames in `src/events/`. Keep application policy, including
  permissions and persistence, out of the gateway.
- Put handler dispatch, reply scheduling and shutdown in `src/runtime/`.
  The transports must compile when the runtime is disabled.

Link to the bot contract in your pull request. If the only reference is a
community library, pin its revision and describe what the fixture assumes.
Do not infer bot permissions from a user account or a portal screen.

## Check your change

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo build --locked
cargo doc --locked --no-deps --all-features
cargo audit --deny warnings
```

Use `wiremock` for HTTP and loopback sockets for gateway tests. Include a refusal
or malformed input case. Use synthetic IDs and credentials, not a capture from
a user's account. Run `cargo bench --bench dispatch` when changing a hot path.

## AI-assisted development

Contributors have used AI tools to draft and revise code, tests and documentation.
The contributor submitting a change is responsible for reviewing it and
reproducing the results. The SDK does not call an AI service or forward messages
to a model. Never paste real tokens, private messages or raw session logs into
an AI tool.

## Releases

`Cargo.toml` defines the version. Each release has an entry in
[CHANGELOG.md](CHANGELOG.md), a matching `vMAJOR.MINOR.PATCH` tag and a
verified Cargo archive. A GitHub release does not publish a crate to crates.io.
Use Conventional Commits and call out breaking changes with migration steps.
