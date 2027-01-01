# Discord

The server is at https://discord.gg/K24QTg5nsn. The invite does not expire. The application is `Cogore`
(`1587579787851989085`). It is private, so only the owner can add the bot to a server. The IDs of the
server, its channels and its roles are constants in `crates/common/src/discord.rs`.

## Parts

- The API answers commands and buttons at `POST /v1/discord/interactions`. It checks the Ed25519
  signature and the time of each call. There is no gateway connection.
- The worker (`crates/worker/src/discord.rs`) registers the commands and the address of the API at
  each start. It posts the question of the day after 09:00 UTC with a thread, and one post for new
  lessons, labs and releases after 15:00 UTC. A day with nothing new has no news post. The first run
  only learns what exists.
- `/v1/me/discord` connects an account with the scope `identify`. The access token is revoked
  after one request.

| Command | Result |
|---|---|
| `/question` | A question in the channel. Each answer is private and shows the reason. |
| `/estimate` | The estimate of the day. Each guess is private. |
| `/lab`, `/lesson` | A page with its picture, found by title. |
| `/streak` | Streak, freezes, XP and level of the connected account, in private. |
| `/quiz` | 3 to 10 questions with a score table. The person who starts it moves it on. |

A connected account gets 10 XP for the first right answer to a question on a UTC day. A wrong first
answer gives nothing, and later answers do not change it. In `/quiz`, the last choice before the
answer shows is the one that counts.

## Secrets

- `DISCORD_CLIENT_SECRET`: only the API. Without it, the settings page hides the connection.
- `DISCORD_BOT_TOKEN`: only the worker. Without it, the worker does nothing on Discord. Use it in
  production only, because each worker that has it takes over the commands.

Both are in `acct` under `cogore-discord`. The bot has these permissions: View Channels, Send
Messages, Embed Links, Read Message History, Manage Roles, Create Public Threads and Send Messages in
Threads. In the four "Start here" channels it can also mention roles. Its role must stay above the
path roles.

## Data files

`crates/common/src/discord/*.json` hold the titles of lessons and labs and the estimates of 760 days
from 2026-12-29. After a change to a lesson, a lab or the estimate calendar, run
`node tools/discord-catalog.mjs`. `--check` fails when the files are old. After the last day,
`/estimate` gives a link to the site.

## Server

Welcome, rules, announcements and the daily question are read only. Members talk in `general` and
`show-your-run`, and in three forums: `study-groups`, `help` and `feedback`. `Study room` is the voice
channel. `moderators` and `mod-log` are private and get the AutoMod alerts and the log. New members
choose path roles and the ping for the daily question in the onboarding. AutoMod blocks spam, more than
5 mentions, slurs, sexual content, scams, server invites and short links.
