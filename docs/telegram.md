# Telegram practice

[Try a quiz](https://t.me/cogore_bot?start=quiz) or follow [the daily channel](https://t.me/cogore).
Choose an answer, then tap the lamp to see the reason. The lesson link opens the full example.

- Send `/quiz` in a private chat or a group. Group and channel votes are anonymous.
- Send `/daily` in private. Choose AI engineering, system design or both. Select an hour in UTC to start.
- Tap Stop daily questions or send `/stop` to cancel. The Practice menu opens a session in Telegram.
- To count answers toward your progress, open [Settings](https://cogore.com/settings#telegram).
  Select Connect Telegram, open the bot and tap Start within 10 minutes. The link works once.
  Connecting does not start daily messages.
- To remove the link and stop questions, select Disconnect in Settings or send `/unlink`.
  Your study history stays in Cogore. You can export it or delete it with your account.

A linked private quiz stays open for 24 hours. The first answer per question and quiz date
counts once. A correct answer earns 10 XP toward the streak for that UTC date. A wrong answer
adds one attempt. The bot cannot sign you in or read your cards.

## Review the calendar

The channel gets at most one quiz per UTC day, from 09:00 UTC. The shared calendar has
384 distinct questions. The first entry is for 2027-01-01. The list repeats after 384 days.
A private chat with one subject cycles through the questions for that subject.

Review the next seven entries from the repository root.

```sh
node --input-type=module <<'NODE'
import { readFileSync } from "node:fs";
const list = JSON.parse(readFileSync("crates/common/src/outreach/calendar.json", "utf8"));
const epoch = Date.parse("2027-01-01");
const today = Math.floor((Date.now() - epoch) / 86400000);
for (let day = today; day < today + 7; day++) {
  const id = ((day % list.length) + list.length) % list.length;
  console.log(new Date(epoch + day * 86400000).toISOString().slice(0, 10), id, list[id]);
}
NODE
```

Keep question IDs stable. An ID is the zero-based position in the list. Do not reorder entries
or change the answer to a live poll. Run `cargo test -p cogore-common outreach` after an edit.

## Start delivery

Give the API `TELEGRAM_WEBHOOK_SECRET` and the worker `TELEGRAM_BOT_TOKEN`.
Use a random webhook secret of 32 to 256 letters, digits, hyphens or underscores.
Keep both secrets out of logs and command arguments.

Apply migration `202612310051_b3_telegram.sql` with the normal release migrations.
After the API and worker start, run these commands on the machine with both secrets.
The first command registers the [Telegram webhook](https://core.telegram.org/bots/api#setwebhook).
The second reads its status.

```sh
node crates/worker/src/telegram/register.mjs
node crates/worker/src/telegram/register.mjs --check
```

Send `/quiz` in a private chat. Check the explanation and lesson. Set a time with
`/daily`, then tap Stop daily questions. Check the account export after a linked answer.

The worker reserves a delivery before it sends the request. It retries connection failures
and explicit temporary rejections up to five attempts, subject to the delivery deadline.
A rate limit pauses all sends for the requested interval. If a response is lost after a send,
the worker leaves that delivery unconfirmed to prevent a second post.
A block removes the chat and its pending messages. See the [data inventory](privacy/data-inventory.md)
and [retention rules](privacy/retention.md).
