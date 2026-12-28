<img src="../assets/brand/icon.png" width="64" height="64" alt="Torero">

# Run a bot on one test server

The example responds to `/status` with a private message and a refresh button.
Use a test server where this bot does not yet have a `/status` command.
Run the commands below from a checkout of Torero. For a new project using
crates.io, start with [the `/ping` example](../README.md#answer-ping).

## 1. Inspect the command list

Run this from the checkout. It works without a network connection or token
once Cargo has downloaded the dependencies.

```sh
cargo run --locked --example bot
```

The output should contain one command named `status`. Nothing has been
registered. If you expected more commands, stop and check `examples/bot.rs`.

## 2. Check the connection

Create a bot in the [developer portal](https://matador.chat/developers).
Give the process `MATADOR_TOKEN` through your shell or secret manager.
Torero reads the process environment, not `.env` files.

```sh
cargo run --locked --example bot -- probe
```

Exit status zero means the bot identity request succeeded and the gateway sent
`READY`. The probe disconnects without registering commands or answering events.

## 3. Deploy once

Substitute your test server's decimal ID for `123`. This sends one command
definition and exits. It leaves other commands in place.

```sh
cargo run --locked --example bot -- add-server 123
```

If the request times out, check whether `/status` exists before trying again.
Do not use `replace-server` to resolve a conflict: it replaces **all** of the
bot's commands on that server.

## 4. Listen

```sh
cargo run --locked --example bot -- listen
```

Run `/status` on Matador, then press **Refresh**. The same private answer should
change from `Online` to `Still online`. Press Ctrl+C to stop. Use `listen`
alone after a restart.

## When something goes wrong

| Symptom | What to check |
| --- | --- |
| Missing token | Check that the process inherited `MATADOR_TOKEN`. Do not print its value. |
| HTTP 401 or 403 | Check the bot credential and the permission for this action. Retrying cannot grant access. |
| No command appears | Compare the application, installation and server ID. `listen` never registers commands. |
| Missing message text | Check the message-content switch in the developer portal. Treat missing text as unknown. |
| Late answer | Keep blocking work off the executor. For longer jobs, acknowledge first and edit the answer later. |

See [the protocol reference](architecture/overview.md) for the distinction
between Matador's documentation, community contracts and local policy.
