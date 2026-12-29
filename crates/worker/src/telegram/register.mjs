import { setTimeout as wait } from "node:timers/promises";

const { TELEGRAM_BOT_TOKEN: token, TELEGRAM_WEBHOOK_SECRET: secret } = process.env;
const url = "https://api.cogore.com/v1/telegram/webhook";
const allowed = ["message", "callback_query", "poll_answer", "my_chat_member"];

async function call(method, params = {}) {
  for (let attempt = 1; attempt <= 3; attempt++) {
    let delay = 1000 * attempt;
    try {
      const response = await fetch(`https://api.telegram.org/bot${token}/${method}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        redirect: "error",
        body: JSON.stringify(params),
        signal: AbortSignal.timeout(8000),
      });
      const body = await response.json();
      if (body.ok) return body.result;
      if (response.status === 429) {
        delay = 1000 * (body.parameters?.retry_after ?? attempt);
        if (delay > 25000) break;
      } else if (response.status < 500) break;
    } catch {
      // Transport errors can include the bot token in the request URL.
    }
    if (attempt < 3) await wait(delay);
  }
  throw new Error(`Telegram ${method} failed. Check the bot credentials and retry.`);
}

const checkOnly = process.argv[2] === "--check";
if (process.argv.length > (checkOnly ? 3 : 2)) {
  throw new Error("Run the command with no arguments to register, or with --check to read status.");
}
if (!token || !/^[a-zA-Z0-9_-]{32,256}$/.test(secret ?? "")) {
  throw new Error("Set TELEGRAM_BOT_TOKEN and TELEGRAM_WEBHOOK_SECRET first.");
}
if ((await call("getMe")).username !== "cogore_bot") {
  throw new Error("Select the Cogore bot before you register the webhook.");
}
if (!checkOnly) {
  await call("setWebhook", {
    url,
    secret_token: secret,
    allowed_updates: allowed,
    max_connections: 1,
  });
}
const info = await call("getWebhookInfo");
if (info.url !== url || !allowed.every((item) => info.allowed_updates?.includes(item))) {
  throw new Error("The webhook is not registered for Cogore. Check the deployment and register it.");
}
console.log("Cogore webhook registered. Pending updates:", info.pending_update_count);
