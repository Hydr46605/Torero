# Matador bot route audit

Baseline: Torero 1.9.0 and the [community reference at 3527611](https://github.com/Bjarnos/matador-chat/blob/3527611ab97444f779de44cda46fc26a114df3d5/analysis/api_reference.txt).
This is a comparison of method and path pairs, not an official capability list.
The reference includes 130 shared operations and six bot operations. Personal
account and OAuth application routes are outside this SDK's scope.

| Community evidence | Torero has a route | No route | Total |
| --- | ---: | ---: | ---: |
| Reported successful with a bot | 79 | 14 | 93 |
| Not refused but not completed | 21 | 21 | 42 |
| Also requires a user access token | 0 | 1 | 1 |
| Total | 100 | 36 | 136 |

Count each verb separately, collapse path parameter names to `{}`, and count
the WebSocket handshake as `GET /gateway`. Several SDK methods can share a
route. For example, `set_speaker` and `move_member` use the same PATCH.
Conversely, reading a post is not evidence that editing it is supported.
Coverage does not imply support for every field or successful live calls.

## Not exposed

Paths are relative to `/api/v1`. Items in the first column worked for the
community tester, not necessarily for every installation.

| Area | Reported successful | Not completed or requires more than bot access |
| --- | --- | --- |
| Read state | `PUT /activity/seen`, `PUT /channels/{}/read`, `PUT /channels/{}/unread/{}`, `POST /servers/{}/read` | `GET /channels/{}/messages/{}/readers` |
| Preferences and DMs | `PUT /notify/{}`, `DELETE /notify/{}` | `PATCH /dms/{}` |
| Feed | `GET /feed/start`, `DELETE /posts/{}/like` | `PATCH /posts/{}`, `DELETE /posts/{}`, `PUT /posts/{}/allow`, `PUT /posts/{}/less`, `PUT /posts/{}/like`, `POST /posts/{}/report`, `DELETE /posts/{}/repost` |
| Discovery and programs | `GET /servers/{}/ask`, `GET /servers/{}/program`, `DELETE /servers/{}/follow` | `POST /servers/{}/ask`, `DELETE /servers/{}/ask`, `PUT /servers/{}/follow`, `PUT /servers/{}/listing` |
| Server management | `PUT /servers/{}/pass` | `DELETE /servers/{}`, `DELETE /servers/{}/members/me`, `PUT /servers/{}/owner`, `POST /servers/{}/report`, `PUT /servers/{}/tag`, `DELETE /servers/{}/tag`, `PUT /servers/{}/vanity` |
| Other | `GET /door`, `GET /oauth/keys` | `POST /interactions/{}/form`, `PUT /oauth/servers/{}` (user token required) |

## Compatibility fixes in 1.9.1

- Thread listings can wrap a channel in `channel`. The community reference
  describes search hits wrapped in `message` as inferred. Keep flat rows
  compatible with the existing fixtures. Check any supplied thread parent
  and reject conflicting IDs instead of choosing one.
- Reject an entire history, pins or search page when a message belongs to
  a different channel. Later actions can use the returned message's channel ID.
- Reject duplicate roles on a member in a detailed snapshot or incremental
  change. The cache counts assignments against a finite per-shard budget.

The patch adds no routes. Tests use synthetic responses and local sockets.
