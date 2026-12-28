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
- Avoid logging full payloads. Even when credentials are redacted, message
  content, uploaded files and profile fields may contain private information.
- A network error after a write does not prove the write failed. Reconcile the
  result before resending a message, creating another role or replacing commands.
- Use trusted media inputs. A WebRTC offer advertises an interface address and
  contains temporary credentials. Treat SDP, invite codes and webhook URLs as
  secrets. Use a trusted origin for both HTTP and media signaling.
