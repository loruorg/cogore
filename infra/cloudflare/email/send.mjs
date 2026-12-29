/**
 * Cogore email Worker logic (docs/deploy.md, section "Email"). worker.mjs is the main
 * module and exports only the handler and SendLog: workerd reads every named export of
 * the main module as an entrypoint, so the constants and helpers for tests live here.
 *
 * The API and the job worker send one signed JSON message to POST /v1/send. This Worker
 * checks the signature and its time window, the replay guard and the sender allow-list,
 * then sends the message with the Cloudflare Email Service binding (EMAIL).
 *
 * Protocol (crates/auth/src/email_cloudflare.rs makes the same request):
 *   x-cogore-timestamp: Unix time in seconds
 *   x-cogore-signature: v1=<hex HMAC-SHA256(EMAIL_WORKER_SECRET, "v1:" + timestamp + ":" + body)>
 *   body: {"id","from":{"email","name"},"to","subject","text","html","unsubscribe"}
 * The answer is {"messageId","duplicate"} or {"error":"<code>"}.
 *
 * The same id is sent at most once: SendLog (a Durable Object) keeps each id for 15
 * minutes, so a replay or a retry gets the first message id and sends nothing.
 *
 * This Worker never logs an address, a subject or a body. It logs only error codes.
 */

export const SEND_PATH = "/v1/send";
export const WINDOW_SECONDS = 300;
export const MAX_BODY_BYTES = 262_144;
/** A pending send that did not finish (for example a crash) frees its id after this. */
export const PENDING_MS = 60_000;
/** A sent id stays longer than any signed request that can carry it (2 x window + retries). */
export const KEEP_MS = 900_000;

// App mail comes only from the sending subdomain. Mail from cogore.com itself is Zoho mail.
const SENDER_DOMAIN = "mail.cogore.com";
const SECRET = /^[A-Za-z0-9_-]{43,512}$/;
const ID = /^[A-Za-z0-9_-]{22,64}$/;
const TIMESTAMP = /^[0-9]{1,12}$/;
const SIGNATURE = /^v1=([0-9a-f]{64})$/;
const SENDER = /^[a-z0-9._+-]{1,64}@mail\.cogore\.com$/;
// One plain address. Cloudflare checks the rest. No list, no display name, no control text.
const ADDRESS = /^[^\s@<>()[\]\\,;:"]{1,64}@[^\s@<>()[\]\\,;:"]+\.[^\s@<>()[\]\\,;:"]+$/u;
const CONTROL = /[\u0000-\u001f\u007f]/u;
const FIELDS = new Set(["id", "from", "to", "subject", "text", "html", "unsubscribe"]);

/** Binding error codes (Cloudflare Email Service Workers API) to an answer. */
const SEND_ERRORS = Object.freeze({
  E_RATE_LIMIT_EXCEEDED: [429, "rate_limited"],
  E_DAILY_LIMIT_EXCEEDED: [429, "daily_limit"],
  E_INTERNAL_SERVER_ERROR: [503, "unavailable"],
  E_DELIVERY_FAILED: [502, "delivery_failed"],
  E_RECIPIENT_SUPPRESSED: [422, "recipient_rejected"],
  E_RECIPIENT_NOT_ALLOWED: [422, "recipient_rejected"],
  E_SENDER_NOT_VERIFIED: [500, "not_configured"],
  E_SENDER_DOMAIN_NOT_AVAILABLE: [500, "not_configured"],
  E_VALIDATION_ERROR: [422, "message_rejected"],
  E_FIELD_MISSING: [422, "message_rejected"],
  E_TOO_MANY_RECIPIENTS: [422, "message_rejected"],
  E_TOO_MANY_ATTACHMENTS: [422, "message_rejected"],
  E_CONTENT_TOO_LARGE: [422, "message_rejected"],
  E_HEADER_NOT_ALLOWED: [422, "message_rejected"],
  E_HEADER_USE_API_FIELD: [422, "message_rejected"],
  E_HEADER_VALUE_INVALID: [422, "message_rejected"],
  E_HEADER_VALUE_TOO_LONG: [422, "message_rejected"],
  E_HEADER_NAME_INVALID: [422, "message_rejected"],
  E_HEADERS_TOO_LARGE: [422, "message_rejected"],
  E_HEADERS_TOO_MANY: [422, "message_rejected"],
});

function answer(status, body, extra = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
      ...extra,
    },
  });
}

const fail = (status, error, extra) => answer(status, { error }, extra);

/** Logs one fixed event name and one fixed code. Never a value from the message. */
function note(event, code) {
  console.error(JSON.stringify({ event, code }));
}

/** The sender allow-list from ALLOWED_SENDERS. Every entry must be an address on SENDER_DOMAIN. */
export function allowedSenders(value) {
  const list = String(value ?? "")
    .split(",")
    .map((entry) => entry.trim().toLowerCase())
    .filter(Boolean);
  if (list.length === 0 || !list.every((entry) => SENDER.test(entry))) return undefined;
  return new Set(list);
}

function hexBytes(hex) {
  const bytes = new Uint8Array(hex.length / 2);
  for (let index = 0; index < bytes.length; index += 1)
    bytes[index] = Number.parseInt(hex.slice(index * 2, index * 2 + 2), 16);
  return bytes;
}

function toHex(buffer) {
  return [...new Uint8Array(buffer)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

const encoder = new TextEncoder();

function signedText(timestamp, body) {
  return encoder.encode(`v1:${timestamp}:${body}`);
}

async function hmacKey(secret, usage) {
  return crypto.subtle.importKey("raw", encoder.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, [
    usage,
  ]);
}

/** The signature header value for a body. Tests and the operator smoke check use it. */
export async function sign(secret, timestamp, body) {
  const key = await hmacKey(secret, "sign");
  return `v1=${toHex(await crypto.subtle.sign("HMAC", key, signedText(timestamp, body)))}`;
}

/** Constant-time check against the current secret and, during a rotation, the previous one. */
export async function verify(secrets, timestamp, body, header) {
  const match = SIGNATURE.exec(header ?? "");
  if (!match) return false;
  const signature = hexBytes(match[1]);
  const data = signedText(timestamp, body);
  let valid = false;
  for (const secret of secrets) {
    const key = await hmacKey(secret, "verify");
    if (await crypto.subtle.verify("HMAC", key, signature, data)) valid = true;
  }
  return valid;
}

function text(value, max) {
  return typeof value === "string" && value.length > 0 && value.length <= max;
}

/** Checks the message shape. Returns the binding input, or a string with the error code. */
export function parseMessage(raw, senders) {
  let message;
  try {
    message = JSON.parse(raw);
  } catch {
    return "bad_request";
  }
  if (!message || typeof message !== "object" || Array.isArray(message)) return "bad_request";
  if (Object.keys(message).some((key) => !FIELDS.has(key))) return "bad_request";
  const { id, from, to, subject, html, unsubscribe } = message;
  if (typeof id !== "string" || !ID.test(id)) return "bad_request";
  if (!from || typeof from !== "object" || Array.isArray(from)) return "bad_request";
  if (Object.keys(from).some((key) => key !== "email" && key !== "name")) return "bad_request";
  if (typeof from.email !== "string" || !senders.has(from.email.toLowerCase()))
    return "sender_not_allowed";
  if (from.name !== undefined && (!text(from.name, 64) || CONTROL.test(from.name) || /[<>"\\]/.test(from.name)))
    return "bad_request";
  if (!text(to, 254) || !ADDRESS.test(to)) return "bad_request";
  if (!text(subject, 300) || CONTROL.test(subject)) return "bad_request";
  if (!text(message.text, 131_072)) return "bad_request";
  if (html !== undefined && html !== null && !text(html, 200_000)) return "bad_request";
  const input = {
    from: from.name ? { email: from.email.toLowerCase(), name: from.name } : from.email.toLowerCase(),
    to,
    subject,
    text: message.text,
  };
  if (html) input.html = html;
  if (unsubscribe !== undefined && unsubscribe !== null) {
    let link;
    try {
      link = typeof unsubscribe === "string" && unsubscribe.length <= 1024 ? new URL(unsubscribe) : undefined;
    } catch {
      link = undefined;
    }
    if (
      !link ||
      link.protocol !== "https:" ||
      link.username ||
      link.password ||
      link.href !== unsubscribe ||
      /[\s<>"]/u.test(unsubscribe)
    )
      return "bad_request";
    // Only these two fixed headers. Gmail and Yahoo need them for one-click unsubscribe.
    input.headers = {
      "List-Unsubscribe": `<${unsubscribe}>`,
      "List-Unsubscribe-Post": "List-Unsubscribe=One-Click",
    };
  }
  return { id, input };
}

async function readBody(request) {
  const declared = Number(request.headers.get("content-length") ?? "0");
  if (declared > MAX_BODY_BYTES) return undefined;
  const bytes = new Uint8Array(await request.arrayBuffer());
  if (bytes.byteLength > MAX_BODY_BYTES) return undefined;
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}

async function log(env, op, id, messageId) {
  const stub = env.SEND_LOG.get(env.SEND_LOG.idFromName(`shard-${id.slice(0, 1)}`));
  const response = await stub.fetch("https://send-log.internal/", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ op, id, messageId }),
  });
  if (!response.ok) throw new Error("send log");
  return response.json();
}

export function createHandler({ now = () => Date.now() } = {}) {
  return {
    async fetch(request, env) {
      const url = new URL(request.url);
      if (url.pathname !== SEND_PATH) return fail(404, "not_found");
      if (request.method !== "POST") return fail(405, "method_not_allowed", { allow: "POST" });
      if (url.protocol !== "https:" || url.search) return fail(400, "bad_request");
      const senders = allowedSenders(env.ALLOWED_SENDERS);
      const secrets = [env.EMAIL_WORKER_SECRET, env.EMAIL_WORKER_SECRET_PREVIOUS].filter(
        (value) => typeof value === "string" && value !== "",
      );
      if (!senders || !SECRET.test(secrets[0] ?? "") || !secrets.every((value) => SECRET.test(value)))
        return fail(500, "not_configured");
      if (!env.EMAIL?.send || !env.SEND_LOG?.idFromName) return fail(500, "not_configured");
      const type = request.headers.get("content-type") ?? "";
      if (!/^application\/json(?:;\s*charset=utf-8)?$/i.test(type)) return fail(415, "unsupported_media_type");
      let body;
      try {
        body = await readBody(request);
      } catch {
        return fail(400, "bad_request");
      }
      if (body === undefined) return fail(413, "too_large");
      const timestamp = request.headers.get("x-cogore-timestamp") ?? "";
      const seconds = Math.floor(now() / 1000);
      if (!TIMESTAMP.test(timestamp) || Math.abs(seconds - Number(timestamp)) > WINDOW_SECONDS) {
        note("email.rejected", "timestamp");
        return fail(401, "unauthorized");
      }
      if (!(await verify(secrets, timestamp, body, request.headers.get("x-cogore-signature")))) {
        note("email.rejected", "signature");
        return fail(401, "unauthorized");
      }
      const parsed = parseMessage(body, senders);
      if (typeof parsed === "string") {
        note("email.rejected", parsed);
        return fail(parsed === "sender_not_allowed" ? 403 : 400, parsed);
      }
      let claim;
      try {
        claim = await log(env, "claim", parsed.id);
      } catch {
        note("email.failed", "send_log");
        return fail(503, "unavailable", { "retry-after": "2" });
      }
      if (claim.state === "sent") return answer(200, { messageId: claim.messageId, duplicate: true });
      if (claim.state !== "new") return fail(409, "in_progress", { "retry-after": "2" });
      let result;
      try {
        result = await env.EMAIL.send(parsed.input);
      } catch (error) {
        const code = typeof error?.code === "string" && /^E_[A-Z_]{1,40}$/.test(error.code) ? error.code : "unknown";
        note("email.failed", code);
        await log(env, "release", parsed.id).catch(() => undefined);
        const [status, name] = SEND_ERRORS[code] ?? [503, "unavailable"];
        return fail(status, name, status === 429 || status === 503 ? { "retry-after": "5" } : {});
      }
      const messageId = typeof result?.messageId === "string" ? result.messageId.slice(0, 256) : "";
      await log(env, "finish", parsed.id, messageId).catch(() => note("email.failed", "send_log_finish"));
      return answer(200, { messageId, duplicate: false });
    },
  };
}

/**
 * The replay guard and idempotency record. One object per shard of ids. Storage is the
 * SQLite-backed key-value API. Each claim reads and writes without other I/O between,
 * so two requests with one id cannot both win.
 */
export class SendLog {
  constructor(ctx, _env, clock = () => Date.now()) {
    this.storage = ctx.storage;
    this.clock = clock;
  }

  async fetch(request) {
    let op;
    let id;
    let messageId;
    try {
      ({ op, id, messageId } = await request.json());
    } catch {
      return answer(400, { error: "bad_request" });
    }
    if (typeof id !== "string" || !ID.test(id)) return answer(400, { error: "bad_request" });
    const now = this.clock();
    if (op === "claim") {
      const entry = await this.storage.get(id);
      if (entry && entry.until > now)
        return answer(200, entry.state === "sent" ? { state: "sent", messageId: entry.messageId } : { state: "busy" });
      await this.storage.put(id, { state: "pending", until: now + PENDING_MS });
      await this.schedule(now + KEEP_MS);
      return answer(200, { state: "new" });
    }
    if (op === "finish") {
      await this.storage.put(id, {
        state: "sent",
        messageId: typeof messageId === "string" ? messageId : "",
        until: now + KEEP_MS,
      });
      await this.schedule(now + KEEP_MS);
      return answer(200, { state: "sent" });
    }
    if (op === "release") {
      await this.storage.delete(id);
      return answer(200, { state: "released" });
    }
    return answer(400, { error: "bad_request" });
  }

  async schedule(at) {
    if ((await this.storage.getAlarm()) === null) await this.storage.setAlarm(at);
  }

  /** Deletes old ids. Sets the next alarm while ids remain. */
  async alarm() {
    const now = this.clock();
    const expired = [];
    let next;
    for (const [key, entry] of await this.storage.list()) {
      if (!entry || entry.until <= now) expired.push(key);
      else next = next === undefined ? entry.until : Math.min(next, entry.until);
    }
    for (let index = 0; index < expired.length; index += 128)
      await this.storage.delete(expired.slice(index, index + 128));
    if (next !== undefined) await this.storage.setAlarm(next);
  }
}
