<img src="../assets/brand/icon.png" width="64" height="64" alt="Torero">

# Run a bot on one test server

The example responds to `/status` with a private message and a refresh button.
Start with a dedicated bot and a server where replacing its commands is safe.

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

> [!WARNING]
> This replaces **all** commands for this application on the selected server.
> Substitute your test server's decimal ID for `123`. Do not use a shared bot.

```sh
cargo run --locked --example bot -- replace-server 123
```

## 4. Listen

```sh
cargo run --locked --example bot -- listen
```

Run `/status` on Matador, then press **Refresh**. The same private answer should
change from `Online` to `Still online`. Press Ctrl+C to stop. You only need to
deploy again when the command definitions change.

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
