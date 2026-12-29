# Reporting a security issue

Contact the repository owner privately. Use GitHub's **Report a vulnerability**
option if the repository offers it. Otherwise request a private channel without
posting the details in an issue.

Include the affected version, feature flags, operating system, a minimal
reproduction with synthetic data, and the impact. Do not attach authorization
headers, interaction URLs, real messages or network captures. If a bot token
has escaped, rotate it in the Matador developer portal before investigating.

## Operating a bot

- Use `Client::new` for Matador. A custom origin receives the bot credential.
  Never take the origin from an interaction, redirect or other untrusted input.
- Give the bot only the permissions it needs. Check the current person, channel
  and server before each privileged action. Missing or conflicting IDs are not
  authorization. Treat form values and button arguments as user input.
- Log the event kind, HTTP status and route template instead of serializing
  payloads. `Debug` on an interaction, reply or message payload omits its
  contents. Individual fields, standard GET error details and transport-level
  tracing may still include private data. Keep verbose network logging off.
- Torero drops oversized interactions before routing. Review the
  [local limits](docs/architecture/overview.md#local-limits-and-retries)
  before deciding how much work to queue in your own application.
- A network error after a write does not prove the write failed. Reconcile the
  result before resending a message, creating another role or replacing commands.
- Choose a download ceiling before fetching files. Treat the bytes as untrusted.
  Never use a remote filename as a local path or log the raw response.
- A `READY` snapshot can be stale or incomplete. A required observer stops on
  delivery failure but does not roll back accepted jobs or restore lost events.
- Use one `ServerCache` per shard and treat cached roles as observations.
  Old snapshots can outlive a disconnect. Never use them to authorize actions.
- `interaction_roles` compares observations. It does not apply administrator
  bypass, default roles, channel inheritance or an assumed ranking direction.
- `HookReceipt::expose_path` returns a credential. Do not use the path as an
  origin for a bot request. Key rotation can succeed even if its response is lost.
- Keep raw filter settings and Home activity private. Prefer `RuntimeMetrics`
  and `ServerCache::usage` for diagnostics that need no user identifiers.
- Use trusted media inputs. A WebRTC offer advertises an interface address and
  contains temporary credentials. Treat SDP, invite codes and webhook URLs as
  secrets. Use a trusted origin for both HTTP and media signaling.
