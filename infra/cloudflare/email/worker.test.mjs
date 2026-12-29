import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  allowedSenders,
  createHandler,
  KEEP_MS,
  PENDING_MS,
  SEND_PATH,
  SendLog,
  sign,
  verify,
  WINDOW_SECONDS,
} from "./send.mjs";
import * as main from "./worker.mjs";

// The Worker logs fixed codes with console.error. Keep test output short.
console.error = () => {};

const SECRET = "k".repeat(43);
const PREVIOUS = "p".repeat(43);
const NOW = Date.UTC(2026, 9, 14, 12, 0, 0);
const URL_SEND = `https://mailer.cogore.test${SEND_PATH}`;
const TO = "player.private@example.net";
const SUBJECT = "Your Cogore code: 482913";
const BODY = "Private body 482913";

/** JSONC: drop line comments that start a line. The file has no comment inside a string. */
function wrangler() {
  const text = readFileSync(new URL("wrangler.jsonc", import.meta.url), "utf8");
  return JSON.parse(text.replace(/^\s*\/\/.*$/gm, ""));
}

class Storage {
  constructor() {
    this.data = new Map();
    this.alarm = null;
  }
  async get(key) {
    return this.data.get(key);
  }
  async put(key, value) {
    this.data.set(key, structuredClone(value));
  }
  async delete(keys) {
    for (const key of Array.isArray(keys) ? keys : [keys]) this.data.delete(key);
  }
  async list() {
    return new Map(this.data);
  }
  async getAlarm() {
    return this.alarm;
  }
  async setAlarm(at) {
    this.alarm = at;
  }
}

function environment(overrides = {}) {
  const clock = { now: NOW };
  const logs = new Map();
  const sent = [];
  const env = {
    EMAIL_WORKER_SECRET: SECRET,
    ALLOWED_SENDERS: "play@mail.cogore.com",
    EMAIL: {
      async send(input) {
        sent.push(structuredClone(input));
        if (env.failure) throw Object.assign(new Error("send failed"), { code: env.failure });
        return { messageId: `msg-${sent.length}` };
      },
    },
    SEND_LOG: {
      idFromName: (name) => name,
      get(id) {
        if (!logs.has(id)) logs.set(id, new SendLog({ storage: new Storage() }, {}, () => clock.now));
        return {
          fetch: (url, init) => (env.logDown ? Promise.reject(new Error("down")) : logs.get(id).fetch(new Request(url, init))),
        };
      },
    },
    ...overrides,
  };
  const handler = createHandler({ now: () => clock.now });
  return { env, sent, clock, logs, call: (request) => handler.fetch(request, env) };
}

function message(fields = {}) {
  return {
    id: "AAAAAAAAAAAAAAAAAAAAAA",
    from: { email: "play@mail.cogore.com", name: "Cogore" },
    to: TO,
    subject: SUBJECT,
    text: BODY,
    html: `<p>${BODY}</p>`,
    ...fields,
  };
}

async function signed(body, { secret = SECRET, timestamp = Math.floor(NOW / 1000), headers = {} } = {}) {
  const raw = typeof body === "string" ? body : JSON.stringify(body);
  return new Request(URL_SEND, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-cogore-timestamp": String(timestamp),
      "x-cogore-signature": await sign(secret, String(timestamp), raw),
      ...headers,
    },
    body: raw,
  });
}

test("wrangler.jsonc binds the sender allow-list, the replay guard and fixed hosts", () => {
  const config = wrangler();
  assert.equal(config.main, "worker.mjs");
  assert.equal(config.workers_dev, false);
  assert.equal(config.preview_urls, false);
  assert.equal(config.addresses, undefined, "Email Routing stays off: Zoho receives cogore.com mail");
  assert.deepEqual(config.migrations, [{ tag: "v1", new_sqlite_classes: ["SendLog"] }]);
  const hosts = { "": undefined, staging: "staging-mailer.cogore.com", production: "mailer.cogore.com" };
  for (const [name, host] of Object.entries(hosts)) {
    const scope = name ? config.env[name] : config;
    const senders = scope.vars.ALLOWED_SENDERS.split(",");
    assert.ok(allowedSenders(scope.vars.ALLOWED_SENDERS), name);
    assert.deepEqual(scope.send_email, [{ name: "EMAIL", allowed_sender_addresses: senders }]);
    assert.deepEqual(scope.durable_objects.bindings, [{ name: "SEND_LOG", class_name: "SendLog" }]);
    assert.deepEqual(scope.routes, host ? [{ pattern: host, custom_domain: true }] : undefined);
  }
  assert.ok(!JSON.stringify(config).match(/account_id|api_token|secret/i));
});

test("the main module exports only the handler and the Durable Object class", () => {
  assert.deepEqual(Object.keys(main).sort(), ["SendLog", "default"]);
  assert.equal(main.SendLog, SendLog);
  assert.equal(typeof main.default.fetch, "function");
});

test("the sender allow-list holds only mail.cogore.com addresses", () => {
  assert.deepEqual([...allowedSenders(" Play@mail.cogore.com, alerts@mail.cogore.com ")], [
    "play@mail.cogore.com",
    "alerts@mail.cogore.com",
  ]);
  // The root domain is Zoho mail: app mail from it shows an unauthenticated sender.
  for (const bad of ["", "play@cogore.com", "play@example.com", "play@mail.cogore.com.evil.test", "play@x.mail.cogore.com", "a@b@mail.cogore.com", "*@mail.cogore.com"])
    assert.equal(allowedSenders(bad), undefined, bad);
});

test("signatures cover the timestamp and the body, and accept the previous secret", async () => {
  const header = await sign(SECRET, "100", "{}");
  assert.match(header, /^v1=[0-9a-f]{64}$/);
  assert.equal(await verify([SECRET], "100", "{}", header), true);
  assert.equal(await verify([SECRET], "101", "{}", header), false);
  assert.equal(await verify([SECRET], "100", "{ }", header), false);
  assert.equal(await verify(["x".repeat(43)], "100", "{}", header), false);
  assert.equal(await verify(["x".repeat(43), SECRET], "100", "{}", header), true);
  for (const bad of [undefined, "", header.toUpperCase(), header.slice(3), `${header}0`])
    assert.equal(await verify([SECRET], "100", "{}", bad), false);
});

test("a signed message goes to the binding once and returns its id", async () => {
  const { sent, call } = environment();
  const response = await call(
    await signed(message({ unsubscribe: "https://api.cogore.com/v1/unsubscribe/v1.k1.a.b" })),
  );
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), { messageId: "msg-1", duplicate: false });
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.deepEqual(sent, [
    {
      from: { email: "play@mail.cogore.com", name: "Cogore" },
      to: TO,
      subject: SUBJECT,
      text: BODY,
      html: `<p>${BODY}</p>`,
      headers: {
        "List-Unsubscribe": "<https://api.cogore.com/v1/unsubscribe/v1.k1.a.b>",
        "List-Unsubscribe-Post": "List-Unsubscribe=One-Click",
      },
    },
  ]);
});

test("a wrong, missing or old signature sends nothing", async () => {
  const { sent, call } = environment();
  const seconds = Math.floor(NOW / 1000);
  const cases = [
    await signed(message(), { secret: "x".repeat(43) }),
    await signed(message(), { timestamp: seconds - WINDOW_SECONDS - 1 }),
    await signed(message(), { timestamp: seconds + WINDOW_SECONDS + 1 }),
    await signed(message(), { headers: { "x-cogore-signature": "" } }),
    await signed(message(), { headers: { "x-cogore-timestamp": "" } }),
    await signed(message(), { headers: { "x-cogore-timestamp": "1e9" } }),
  ];
  // A changed body with the first body's signature.
  const good = await signed(message());
  cases.push(
    new Request(URL_SEND, {
      method: "POST",
      headers: good.headers,
      body: JSON.stringify(message({ to: "attacker@example.org" })),
    }),
  );
  for (const request of cases) {
    const response = await call(request);
    assert.equal(response.status, 401);
    assert.deepEqual(await response.json(), { error: "unauthorized" });
  }
  assert.equal(sent.length, 0);
  // The edge of the window is still valid.
  assert.equal((await call(await signed(message(), { timestamp: seconds - WINDOW_SECONDS }))).status, 200);
});

test("the previous secret works during a rotation", async () => {
  const { sent, call } = environment({ EMAIL_WORKER_SECRET_PREVIOUS: PREVIOUS });
  assert.equal((await call(await signed(message(), { secret: PREVIOUS }))).status, 200);
  assert.equal(sent.length, 1);
});

test("a replayed or retried id does not send twice", async () => {
  const { sent, clock, call } = environment();
  const request = await signed(message());
  const replay = request.clone();
  assert.equal((await call(request)).status, 200);
  const second = await call(replay);
  assert.equal(second.status, 200);
  assert.deepEqual(await second.json(), { messageId: "msg-1", duplicate: true });
  // A retry signs again with a new time but keeps the id.
  clock.now += 30_000;
  const retry = await call(await signed(message(), { timestamp: Math.floor(clock.now / 1000) }));
  assert.deepEqual(await retry.json(), { messageId: "msg-1", duplicate: true });
  assert.equal(sent.length, 1);
  // After the record ends, the old signature is far outside the time window.
  clock.now += KEEP_MS;
  assert.equal((await call(await signed(message()))).status, 401);
  assert.equal(sent.length, 1);
});

test("a second request while the first one sends gets 409", async () => {
  const { env, sent, call } = environment();
  let release;
  const gate = new Promise((resolve) => {
    release = resolve;
  });
  const send = env.EMAIL.send;
  env.EMAIL.send = async (input) => {
    await gate;
    return send(input);
  };
  const first = call(await signed(message()));
  await new Promise((resolve) => setTimeout(resolve, 10));
  const busy = await call(await signed(message()));
  assert.equal(busy.status, 409);
  assert.equal(busy.headers.get("retry-after"), "2");
  release();
  assert.equal((await first).status, 200);
  assert.equal(sent.length, 1);
});

test("only allow-listed mail.cogore.com senders can send", async () => {
  const { sent, call } = environment();
  for (const email of ["play@cogore.com", "contact@cogore.com", "play@example.com", "play@mail.cogore.com.example"]) {
    const response = await call(await signed(message({ from: { email, name: "Cogore" } })));
    assert.equal(response.status, 403, email);
    assert.deepEqual(await response.json(), { error: "sender_not_allowed" });
  }
  assert.equal(sent.length, 0);
  const upper = await call(await signed(message({ from: { email: "PLAY@mail.cogore.com" } })));
  assert.equal(upper.status, 200);
  assert.equal(sent[0].from, "play@mail.cogore.com");
});

test("the Worker fails closed without a strong secret, a mail.cogore.com allow-list or bindings", async () => {
  for (const overrides of [
    { EMAIL_WORKER_SECRET: undefined },
    { EMAIL_WORKER_SECRET: "short" },
    { EMAIL_WORKER_SECRET_PREVIOUS: "short" },
    { ALLOWED_SENDERS: "" },
    { ALLOWED_SENDERS: "play@example.com" },
    { ALLOWED_SENDERS: "play@cogore.com" },
    { EMAIL: undefined },
    { SEND_LOG: undefined },
  ]) {
    const { sent, call } = environment(overrides);
    const response = await call(await signed(message()));
    assert.equal(response.status, 500, JSON.stringify(Object.keys(overrides)));
    assert.deepEqual(await response.json(), { error: "not_configured" });
    assert.equal(sent.length, 0);
  }
});

test("bad shapes, methods, paths, types and sizes are rejected before a send", async () => {
  const { sent, call } = environment();
  for (const fields of [
    { extra: true },
    { id: "short" },
    { id: "A".repeat(22) + "/" },
    { from: "play@mail.cogore.com" },
    { from: { email: "play@mail.cogore.com", name: "Cogore <x@example.com>" } },
    { from: { email: "play@mail.cogore.com", extra: "x" } },
    { to: "a@example.com, b@example.com" },
    { to: "Name <a@example.com>" },
    { to: "a@example.com\r\nBcc: b@example.com" },
    { to: "" },
    { subject: "Code\r\nBcc: x@example.com" },
    { subject: "" },
    { text: "" },
    { text: undefined },
    { html: 5 },
    { unsubscribe: "http://api.cogore.com/v1/unsubscribe/x" },
    { unsubscribe: "https://user:pass@api.cogore.com/x" },
    { unsubscribe: "https://api.cogore.com/x>, <https://evil.test" },
    { unsubscribe: "javascript:alert(1)" },
  ]) {
    const response = await call(await signed(message(fields)));
    assert.equal(response.status, 400, JSON.stringify(fields));
  }
  assert.equal((await call(await signed("[]"))).status, 400);
  assert.equal((await call(await signed("{"))).status, 400);
  assert.equal((await call(new Request(URL_SEND))).status, 405);
  assert.equal((await call(new Request("https://mailer.cogore.test/"))).status, 404);
  assert.equal(
    (await call(await signed(message(), { headers: { "content-type": "text/plain" } }))).status,
    415,
  );
  const large = await signed(message({ html: "x".repeat(300_000) }));
  assert.equal((await call(large)).status, 413);
  assert.equal(sent.length, 0);
});

test("binding errors map to stable answers and free the id for a retry", async () => {
  const cases = [
    ["E_RATE_LIMIT_EXCEEDED", 429, "rate_limited"],
    ["E_DAILY_LIMIT_EXCEEDED", 429, "daily_limit"],
    ["E_INTERNAL_SERVER_ERROR", 503, "unavailable"],
    ["E_DELIVERY_FAILED", 502, "delivery_failed"],
    ["E_RECIPIENT_SUPPRESSED", 422, "recipient_rejected"],
    ["E_SENDER_NOT_VERIFIED", 500, "not_configured"],
    ["E_SENDER_DOMAIN_NOT_AVAILABLE", 500, "not_configured"],
    ["E_HEADER_VALUE_INVALID", 422, "message_rejected"],
    ["E_SOMETHING_NEW", 503, "unavailable"],
    [undefined, 503, "unavailable"],
  ];
  for (const [code, status, error] of cases) {
    const { env, sent, call } = environment();
    env.failure = code ?? "not a code";
    const response = await call(await signed(message()));
    assert.equal(response.status, status, code);
    assert.deepEqual(await response.json(), { error }, code);
    env.failure = undefined;
    const retry = await call(await signed(message()));
    assert.deepEqual(await retry.json(), { messageId: "msg-2", duplicate: false }, code);
    assert.equal(sent.length, 2);
  }
});

test("a broken replay guard sends nothing", async () => {
  const { env, sent, call } = environment();
  env.logDown = true;
  const response = await call(await signed(message()));
  assert.equal(response.status, 503);
  assert.equal(sent.length, 0);
});

test("logs never hold an address, a subject or a body", async () => {
  const lines = [];
  const saved = { log: console.log, error: console.error, warn: console.warn, info: console.info };
  for (const name of Object.keys(saved)) console[name] = (...args) => lines.push(args.join(" "));
  try {
    const { env, call } = environment();
    await call(await signed(message(), { secret: "x".repeat(43) }));
    await call(await signed(message({ from: { email: "spy@example.com" } })));
    await call(await signed(message({ subject: "bad\nline" })));
    env.failure = "E_RECIPIENT_SUPPRESSED";
    await call(await signed(message()));
    env.failure = undefined;
    await call(await signed(message()));
  } finally {
    Object.assign(console, saved);
  }
  assert.ok(lines.length > 0);
  for (const line of lines) {
    for (const secret of [TO, "player.private", SUBJECT, BODY, "482913", "spy@example.com", SECRET])
      assert.ok(!line.includes(secret), line);
    assert.match(line, /^\{"event":"email\.[a-z_]+","code":"[A-Za-z_]+"\}$/);
  }
});

test("SendLog claims once, keeps sent ids and deletes old ones", async () => {
  const storage = new Storage();
  let now = NOW;
  const log = new SendLog({ storage }, {}, () => now);
  const call = async (body) => (await log.fetch(new Request("https://send-log.internal/", { method: "POST", body: JSON.stringify(body) }))).json();
  const id = "BBBBBBBBBBBBBBBBBBBBBB";
  assert.deepEqual(await call({ op: "claim", id }), { state: "new" });
  assert.deepEqual(await call({ op: "claim", id }), { state: "busy" });
  assert.equal(storage.alarm, NOW + KEEP_MS);
  // A pending claim that never finished frees the id.
  now += PENDING_MS + 1;
  assert.deepEqual(await call({ op: "claim", id }), { state: "new" });
  assert.deepEqual(await call({ op: "finish", id, messageId: "m1" }), { state: "sent" });
  assert.deepEqual(await call({ op: "claim", id }), { state: "sent", messageId: "m1" });
  assert.deepEqual(await call({ op: "release", id: "CCCCCCCCCCCCCCCCCCCCCC" }), { state: "released" });
  assert.deepEqual(await call({ op: "claim", id: "short" }), { error: "bad_request" });
  assert.deepEqual(await call({ op: "other", id }), { error: "bad_request" });
  await call({ op: "claim", id: "DDDDDDDDDDDDDDDDDDDDDD" });
  now += KEEP_MS - PENDING_MS;
  await log.alarm();
  assert.deepEqual([...storage.data.keys()], [id]);
  assert.equal(storage.alarm, storage.data.get(id).until);
  now = storage.data.get(id).until;
  await log.alarm();
  assert.equal(storage.data.size, 0);
});
