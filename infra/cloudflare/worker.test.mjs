import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  createHandler,
  isAgent,
  isApiPage,
  isRoomPage,
  LOCALES,
  visitPath,
  workerFirstPatterns,
} from "./worker.mjs";

/** JSONC: drop line comments that start a line. The file has no comment inside a string. */
function wrangler() {
  const text = readFileSync(new URL("wrangler.jsonc", import.meta.url), "utf8");
  return JSON.parse(text.replace(/^\s*\/\/.*$/gm, ""));
}

test("the Worker locales are the product locales", () => {
  const source = readFileSync(new URL("../../packages/i18n/src/index.ts", import.meta.url), "utf8");
  const list = source.match(/export const locales = \[([^\]]+)\]/)?.[1];
  assert.deepEqual(LOCALES, JSON.parse(`[${list}]`));
});

test("wrangler.jsonc sends every address but the page files to the Worker", () => {
  const config = wrangler();
  assert.deepEqual(config.assets.run_worker_first, workerFirstPatterns());
  assert.equal(workerFirstPatterns()[0], "/*");
  assert.equal(config.assets.html_handling, "drop-trailing-slash");
  assert.equal(config.assets.not_found_handling, "404-page");
  assert.equal(config.assets.binding, "ASSETS");
  assert.equal(config.workers_dev, false);
  assert.equal(config.vars.API_ORIGIN, "");
  assert.equal(config.env.production.vars.API_ORIGIN, "https://api.cogore.com");
  assert.equal(config.env.staging.vars.API_ORIGIN, "https://staging-api.cogore.com");
  assert.ok(!JSON.stringify(config).match(/account_id|api_token|secret/i));
});

test("the API page matcher follows the API routes", () => {
  for (const path of [
    "/u/ada",
    "/u/ada/preview.png",
    "/daily",
    "/daily/12",
    "/fr/daily",
    "/tr/daily/3",
    "/s/abc",
    "/embed/abc",
    "/ja/s/abc",
    "/ko/embed/abc",
    "/d/41",
    "/ru/d/41",
  ])
    assert.ok(isApiPage(path), path);
  for (const path of [
    "/",
    "/u",
    "/u/ada/other",
    "/daily/1/2",
    "/xx/daily",
    "/s",
    "/play/signal-01",
    "/packs/manifest.json",
    "/fr/play/s/x",
  ])
    assert.ok(!isApiPage(path), path);
});

function harness(apiOrigin, reply = () => new Response("api", { status: 200 })) {
  const calls = [];
  const handler = createHandler(async (url, init) => {
    calls.push({ url: String(url), init });
    return reply(url, init);
  });
  const env = {
    API_ORIGIN: apiOrigin,
    ASSETS: { fetch: async (request) => new Response(`asset ${new URL(request.url).pathname}`) },
  };
  return { calls, call: (url, init) => handler.fetch(new Request(url, init), env) };
}

test("API pages go to the API origin with the query and no Host", async () => {
  const { calls, call } = harness("https://api.cogore.com");
  const response = await call("https://cogore.com/fr/s/abc?x=1", {
    headers: { "accept-language": "fr", "cf-connecting-ip": "203.0.113.9" },
  });
  assert.equal(await response.text(), "api");
  assert.equal(calls[0].url, "https://api.cogore.com/fr/s/abc?x=1");
  assert.equal(calls[0].init.redirect, "manual");
  assert.equal(calls[0].init.headers.get("x-forwarded-host"), "cogore.com");
  assert.equal(calls[0].init.headers.get("accept-language"), "fr");
  assert.equal(calls[0].init.headers.get("host"), null);
  assert.equal(await (await call("https://cogore.com/about")).text(), "asset /about");
  assert.equal(calls.length, 1);
});

test("a trailing slash redirects, other methods are refused, and a down API gives 503", async () => {
  const { call } = harness("https://api.cogore.com", () => {
    throw new Error("down");
  });
  const redirect = await call("https://cogore.com/daily/");
  assert.equal(redirect.status, 308);
  assert.equal(redirect.headers.get("location"), "https://cogore.com/daily");
  assert.equal((await call("https://cogore.com/s/abc", { method: "POST" })).status, 405);
  const down = await call("https://cogore.com/s/abc");
  assert.equal(down.status, 503);
  assert.equal(down.headers.get("cache-control"), "no-store");
});

test("a static-only release serves every path from the assets", async () => {
  const { calls, call } = harness("");
  assert.equal(await (await call("https://cogore.com/s/abc")).text(), "asset /s/abc");
  assert.equal(calls.length, 0);
  const off = harness("off");
  assert.equal(await (await off.call("https://cogore.com/daily")).text(), "asset /daily");
  assert.equal(off.calls.length, 0);
  const plain = harness("http://api.example.com");
  assert.equal((await plain.call("https://cogore.com/s/abc")).status, 503);
});

test("a room address serves the room page file with or without the API", async () => {
  for (const path of ["/room/r1AbCdEf", "/room/a", `/room/${"r".repeat(64)}`, "/room/a_b-C9"])
    assert.ok(isRoomPage(path), path);
  for (const path of ["/room", "/room/", "/room/a/b", "/room/a.b", `/room/${"r".repeat(65)}`])
    assert.ok(!isRoomPage(path), path);
  for (const origin of ["https://api.cogore.com", ""]) {
    const { calls, call } = harness(origin);
    const page = await call("https://cogore.com/room/r1AbCdEf?x=1", {
      headers: { "accept-language": "fr" },
    });
    assert.equal(await page.text(), "asset /room");
    const redirect = await call("https://cogore.com/room/r1AbCdEf/?x=1");
    assert.equal(redirect.status, 308);
    assert.equal(redirect.headers.get("location"), "https://cogore.com/room/r1AbCdEf?x=1");
    assert.equal(await (await call("https://cogore.com/room/a/b")).text(), "asset /room/a/b");
    assert.equal(calls.length, 0);
  }
});

test("only crawlers and AI agents are reported, signed and without ids", async () => {
  const person = "Mozilla/5.0 (Linux; Android 14; CUBOT KINGKONG) Chrome/140.0 Mobile Safari/537.36";
  for (const name of ["Googlebot/2.1", "ChatGPT-User/1.0", "Claude-User/1.0", "bingbot/2.0"])
    assert.ok(isAgent(name), name);
  for (const name of [person, "", null]) assert.ok(!isAgent(name), String(name));
  assert.equal(visitPath("/u/ada"), "/u/*");
  assert.equal(visitPath("/fr/s/abc"), "/fr/s/*");
  assert.equal(visitPath("/daily/12"), "/daily/12");

  const sent = [];
  const waits = [];
  const handler = createHandler(async (url, init) => {
    if (String(url).includes("micaforge")) sent.push(init);
    return new Response("api");
  });
  const env = { API_ORIGIN: "https://api.cogore.com", MICAFORGE_INGEST_KEY: "test-key" };
  const call = (agent) =>
    handler.fetch(
      new Request("https://cogore.com/u/ada?x=1", { headers: { "user-agent": agent } }),
      env,
      { waitUntil: (promise) => waits.push(promise) },
    );
  assert.equal(await (await call(person)).text(), "api");
  assert.equal(waits.length, 0);
  assert.equal(await (await call("Googlebot/2.1")).text(), "api");
  await Promise.all(waits);
  assert.equal(sent.length, 1);
  const [, time, hash] = sent[0].headers["x-micaforge-signature"].match(/^t=(\d+),v1=([0-9a-f]+)$/);
  assert.equal(
    hash,
    createHmac("sha256", "test-key").update(`${time}.${sent[0].body}`).digest("hex"),
  );
  assert.ok(!sent[0].body.includes("ada"));
});

test("an embedded lab serves a static file without a visit report",async()=>{
 const handler=createHandler(()=>assert.fail("Unexpected request to the API"));
 const env={API_ORIGIN:"https://api.cogore.com",MICAFORGE_INGEST_KEY:"test-key",ASSETS:{fetch:async()=>new Response("lab")}};
 const result=await handler.fetch(new Request("https://cogore.com/embed/labs/load-latency",{headers:{"user-agent":"Googlebot/2.1"}}),env,{waitUntil:()=>assert.fail("Unexpected visit report")});
 assert.equal(await result.text(),"lab");
});

test("the edge shares one star count for an hour and keeps it if the API fails", async () => {
  const calls = [];
  const page = "https://cogore.com/stars.json";
  const env = { API_ORIGIN: "https://api.cogore.com" };
  let entry;
  const cache = {
    async match(key) {
      assert.equal(key.url, page);
      return entry && Response.json(entry);
    },
    async put(key, response) {
      assert.equal(key.url, page);
      assert.equal(response.headers.get("cache-control"), "public, max-age=604800");
      entry = await response.json();
    },
  };
  const replies = [
    Response.json({ stars: 987, etag: "private" }),
    Response.error(),
    Response.json({ stars: -1 }),
    Response.json({ stars: null }),
    new Response("invalid"),
    new Error("timeout"),
    Response.json({ stars: 0 }),
  ];
  const handler = createHandler(async (url, init) => {
    calls.push({ url: String(url), init });
    const next = replies.shift();
    if (next instanceof Error) throw next;
    return next;
  }, cache);
  const call = (method = "GET") =>
    handler.fetch(new Request(page + "?x=1", { method, headers: { cookie: "ignored" } }), env);
  const before = Date.now();
  const first = await call();
  assert.equal(first.headers.get("cache-control"), "public, max-age=3600");
  assert.deepEqual(await first.json(), { stars: 987 });
  assert.ok(entry.refreshAt >= before + 3_600_000 && entry.refreshAt <= Date.now() + 3_600_000);
  assert.equal(calls[0].url, "https://api.cogore.com/v1/github/stars");
  assert.equal(calls[0].init.headers, undefined);
  assert.equal(calls[0].init.redirect, "error");
  assert.ok(calls[0].init.signal instanceof AbortSignal);
  assert.deepEqual(await (await call()).json(), { stars: 987 });
  assert.equal(await (await call("HEAD")).text(), "");
  assert.equal((await call("POST")).status, 405);
  assert.equal(calls.length, 1);
  for (const expected of [987, 987, 987, 987, 987, 0]) {
    entry.refreshAt = 0;
    assert.deepEqual(await (await call()).json(), { stars: expected });
    assert.ok(entry.refreshAt > Date.now());
  }
  assert.equal(calls.length, 7);
});

test("the star link survives a cold cache and a static release", async () => {
  const page = "https://cogore.com/stars.json";
  const cold = harness("https://api.cogore.com", () => Response.error());
  assert.deepEqual(await (await cold.call(page)).json(), { stars: null });
  const off = harness("off");
  assert.equal(await (await off.call(page)).text(), "asset /stars.json");
  assert.equal(off.calls.length, 0);
});
