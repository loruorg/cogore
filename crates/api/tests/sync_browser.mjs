// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Local integration test configuration.
// Real browser provider, HTTP, SMTP, Redis, Postgres, and S3 tests. No request mocks.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { cp, mkdir, mkdtemp, rm } from "node:fs/promises";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, firefox, webkit, devices } from "@playwright/test";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const require = createRequire(path.join(root, "packages/api-client/package.json"));
const { build } = require("esbuild");
const bundle = await build({ stdin: {
  contents: `export * as Y from "yjs"; export { createSyncProvider } from "./src/sync/provider"; export { createDocument, createId } from "../board/src/doc/document"; export { openLocalBoard } from "../board/src/doc/persistence";`,
  resolveDir: path.join(root, "packages/api-client"), loader: "ts",
}, bundle: true, write: false, format: "iife", globalName: "SyncFixture", target: "es2022" });
const siteServer = http.createServer((request, response) => {
  if (request.url === "/client.js") { response.writeHead(200, { "Content-Type": "text/javascript" }); response.end(bundle.outputFiles[0].text); }
  else { response.writeHead(200, { "Content-Type": "text/html" }); response.end('<!doctype html><title>Local sync test</title><script src="/client.js"></script>'); }
});
await new Promise((resolve) => siteServer.listen(0, "127.0.0.1", resolve));
const site = `http://localhost:${siteServer.address().port}`;
const api = `http://localhost:${process.env.TEST_SYNC_API_PORT ?? "8281"}`;
await mkdir(path.join(root, ".local"), { recursive: true });
const local = await mkdtemp(path.join(root, ".local/sync-browser-"));
const secret = () => randomBytes(32).toString("base64url");
const env = { ...process.env, APP_ENV: "dev", TEST_SITE_URL: site, TEST_API_URL: api,
  TEST_PROVIDER_PORT: process.env.TEST_SYNC_PROVIDER_PORT ?? "8299",
  SESSION_PEPPER: secret(), EMAIL_CODE_PEPPER: secret(), TOTP_ENC_KEY: secret(), DOC_TOKEN_KEY: secret(),
  TURNSTILE_SECRET: secret(), GITHUB_CLIENT_SECRET: secret(),
  TEST_REDIS_NAMESPACE: `sync-browser-${secret()}`,
  TEST_S3_ENDPOINT: process.env.TEST_S3_ENDPOINT ?? "http://127.0.0.1:59000",
  TEST_S3_ACCESS_KEY_ID: process.env.TEST_S3_ACCESS_KEY_ID ?? "cogore-local",
  TEST_S3_SECRET_ACCESS_KEY: process.env.TEST_S3_SECRET_ACCESS_KEY ?? "local-development-only",
  CARGO_BUILD_JOBS: "4",
};
let backend;
async function stop(signal = "SIGTERM") {
  if (!backend || backend.exitCode !== null || backend.signalCode !== null) return;
  const child = backend; const ended = once(child, "exit");
  process.kill(-child.pid, signal); await ended; backend = undefined;
}
async function start() {
  backend = spawn(process.execPath, ["tests/e2e/support/start-backend.mjs"], { cwd: root, env, detached: true, stdio: ["ignore", "ignore", "inherit"] });
  for (let count = 0; count < 200; count++) {
    if (backend.exitCode !== null) throw Error("The local sync API stopped.");
    try { if ((await fetch(`${api}/readyz`)).ok) return; } catch {}
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw Error("The local sync API did not become ready.");
}
async function request(page, route, method = "POST", body) {
  return page.evaluate(async ({ api, route, method, body }) => {
    const response = await fetch(api + route, { method, credentials: "include", headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) });
    return { status: response.status, body: response.status === 204 ? null : await response.json() };
  }, { api, route, method, body });
}
async function code(email) {
  const mail = process.env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025";
  for (let count = 0; count < 100; count++) {
    const result = await (await fetch(`${mail}/api/v1/search?query=${encodeURIComponent(`to:${email}`)}`)).json();
    const value = result.messages?.find((message) => message.Subject.includes("Cogore code"))?.Subject.match(/\b(\d{6})\b/)?.[1];
    if (value) return value;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw Error("The real test email did not arrive.");
}
async function open(page, id, localBoard, roomId) {
  await page.evaluate(async ({ api, id, localBoard, roomId }) => {
    const { Y, createSyncProvider, openLocalBoard } = window.SyncFixture;
    const local = localBoard ? await openLocalBoard(id) : null;
    const doc = local?.doc ?? new Y.Doc();
    for (const name of ["meta", "nodes", "links"]) doc.getMap(name);
    window.documentState = "offline";
    window.roomEvents = [];
    const provider = createSyncProvider(doc, { docId: id, onRoomEvent: (event) => window.roomEvents.push(event), onState: (state) => { window.documentState = state; }, token: async () => {
      const response = await fetch(roomId ? `${api}/v1/rooms/${roomId}/token` : `${api}/v1/boards/${id}/token`, { method: "POST", credentials: "include", headers: { "X-Cogore-CSRF": "1" } });
      if (!response.ok) throw Error(`Token request failed: ${response.status}`); return response.json();
    } });
    window.syncTest = { doc, local, provider }; await provider.connect();
  }, { api, id, localBoard, roomId });
  await page.waitForFunction(() => window.documentState === "connected");
}
const profiles = [
  ["desktop-chromium", chromium, {}], ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]], ["desktop-firefox", firefox, {}],
];
try {
  if (!process.env.TEST_API_BINARY) {
    const args = [...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []), "build", "-p", "cogore-api", "--bin", "cogore-api"];
    const builder = spawn("cargo", args, { cwd: root, env, stdio: "inherit" });
    const [status] = await once(builder, "exit"); assert.equal(status, 0, "API build failed");
  }
  const binary = path.join(local, "cogore-api");
  await cp(process.env.TEST_API_BINARY ?? path.resolve(root, process.env.CARGO_TARGET_DIR ?? "target", "debug/cogore-api"), binary);
  env.TEST_API_BINARY = binary;
  await start();
  for (const [name, browserType, options] of profiles) {
    const browser = await browserType.launch();
    try {
      const context = await browser.newContext(options); const page = await context.newPage(); await page.goto(site);
      const email = `sync-${randomBytes(8).toString("hex")}@example.test`;
      assert.equal((await request(page, "/v1/auth/email/start", "POST", { email, locale: "en", turnstile: "local-browser-test-proof" })).status, 202);
      assert.equal((await request(page, "/v1/auth/email/verify", "POST", { email, code: await code(email), ageConfirmed: true })).status, 200);
      const guest = await page.evaluate(async () => {
        const { Y, createId, openLocalBoard } = window.SyncFixture; const id = createId(); const local = await openLocalBoard(id, undefined, { title: "Guest cloud notes" });
        const note = new Y.Map(); for (const [key, value] of Object.entries({ kind: "note", type: "note.text", x: 5, y: 10, z: "00000001", parent: null, locked: false, v: 1 })) note.set(key, value);
        note.set("label", new Y.Text("Saved offline")); note.set("props", new Y.Map()); note.set("futureFlag", true); local.doc.getMap("nodes").set("Note00000001", note);
        await local.save(); const update = Y.encodeStateAsUpdateV2(local.doc); await local.destroy();
        return { id, update: btoa(String.fromCharCode(...update)).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "") };
      });
      const created = await request(page, `/v1/boards/${guest.id}/claim`, "POST", { title: "Guest cloud notes", kind: "sandbox", snapshot: {}, syncUpdateV2: guest.update });
      assert.equal(created.status, 201, JSON.stringify(created));
      await open(page, guest.id, true);
      const secondContext = await browser.newContext(options); await secondContext.addCookies(await context.cookies());
      const second = await secondContext.newPage(); await second.goto(site); await open(second, guest.id, false);
      assert.equal(await second.evaluate(() => window.syncTest.doc.getMap("nodes").get("Note00000001").get("label").toString()), "Saved offline");
      await page.evaluate(() => window.syncTest.doc.getMap("meta").set("title", "First shared edit"));
      await second.waitForFunction(() => window.syncTest.doc.getMap("meta").get("title") === "First shared edit");
      await page.evaluate(() => window.syncTest.provider.disconnect()); await context.setOffline(true);
      await page.evaluate(async () => { window.syncTest.doc.getMap("meta").set("offlineFlag", "offline edit"); await window.syncTest.local.save(); });
      await second.evaluate(() => window.syncTest.doc.getMap("meta").set("otherFlag", "online edit"));
      await context.setOffline(false); await page.evaluate(() => window.syncTest.provider.connect());
      await second.waitForFunction(() => window.syncTest.doc.getMap("meta").get("offlineFlag") === "offline edit");
      await page.waitForFunction(() => window.syncTest.doc.getMap("meta").get("otherFlag") === "online edit");
      // Another client's received update proves the Redis append completed. Kill every API process
      // in this isolated process group before the 30-second snapshot interval.
      await page.evaluate(() => window.syncTest.doc.getMap("meta").set("durableFlag", "before process kill"));
      await second.waitForFunction(() => window.syncTest.doc.getMap("meta").get("durableFlag") === "before process kill");
      await stop("SIGKILL"); await start();
      await page.waitForFunction(() => window.documentState === "connected", null, { timeout: 35_000 });
      await second.waitForFunction(() => window.documentState === "connected", null, { timeout: 35_000 });
      const third = await secondContext.newPage(); await third.goto(site); await open(third, guest.id, false);
      assert.equal(await third.evaluate(() => window.syncTest.doc.getMap("meta").get("durableFlag")), "before process kill");
      await page.evaluate(async () => { window.syncTest.provider.destroy(); await window.syncTest.local.destroy(); });
      await page.reload(); await open(page, guest.id, true);
      assert.equal(await page.evaluate(() => window.syncTest.doc.getMap("nodes").get("Note00000001").get("futureFlag")), true);
      assert.equal((await request(page, `/v1/boards/${guest.id}`, "DELETE")).status, 204);
      await third.waitForFunction(() => window.documentState === "closed");
      const room = await request(page, "/v1/rooms", "POST", { title: "Shared provider test", levelRef: "signal-01", maxMembers: 3 });
      assert.equal(room.status, 201, JSON.stringify(room));
      await page.evaluate(() => window.syncTest.provider.destroy());
      await second.evaluate(() => window.syncTest.provider.destroy());
      await open(page, room.body.boardId, false, room.body.id);
      await open(second, room.body.boardId, false, room.body.id);
      await page.evaluate(() => window.syncTest.provider.sendRoomCommand({ type: "take_control" }));
      await second.waitForFunction(() => window.roomEvents.some((event) => event.type === "state" && event.data.driverId));
      // Commands flush queued CRDT edits first. The captured input must include this change.
      const editedPart = await page.evaluate(() => {
        const { Y, createId } = window.SyncFixture;
        const nodes = window.syncTest.doc.getMap("nodes");
        const id = createId();
        const part = new Y.Map();
        for (const [key, value] of Object.entries({ kind: "part", type: "svc.api.node", x: 0, y: 0, z: "00000001", parent: null, locked: false, v: 1 })) part.set(key, value);
        part.set("label", new Y.Text("Local test service"));
        const props = new Y.Map(); props.set("replicas", 2); part.set("props", props);
        nodes.set(id, part);
        window.syncTest.provider.sendRoomCommand({ type: "start", data: { levelRef: "signal-01" } });
        return id;
      });
      await second.waitForFunction(() => window.roomEvents.some((event) => event.type === "state" && event.data.run?.status === "running"));
      const initialRun = await second.evaluate(() => window.roomEvents.findLast((event) => event.type === "state" && event.data.run)?.data.run);
      assert.equal(initialRun.input.board.parts.find((part) => part.id === editedPart).props.replicas, 2);
      await page.evaluate(() => window.syncTest.provider.sendRoomCommand({ type: "pause" }));
      await second.waitForFunction(() => window.roomEvents.some((event) => event.type === "state" && event.data.run?.status === "paused"));
      const pausedTick = await second.evaluate(() => window.roomEvents.findLast((event) => event.type === "state").data.run.tick);
      await page.evaluate(() => window.syncTest.provider.sendRoomCommand({ type: "step", data: { ticks: 10 } }));
      await second.waitForFunction((tick) => window.roomEvents.some((event) => event.type === "state" && event.data.run?.tick === tick + 10), pausedTick);
      await page.evaluate(() => window.syncTest.provider.sendRoomCommand({ type: "scrub", data: { tick: 0 } }));
      await second.waitForFunction(() => window.roomEvents.findLast((event) => event.type === "state")?.data.run?.tick === 0);
      await second.reload(); await open(second, room.body.boardId, false, room.body.id);
      const restored = await second.evaluate(() => window.roomEvents.findLast((event) => event.type === "state").data.run);
      assert.equal(restored.runId, initialRun.runId); assert.equal(restored.tick, 0); assert.equal(restored.status, "paused");
      assert.deepEqual(restored.input, initialRun.input);
      const held = await request(page, `/v1/rooms/${room.body.id}/chat`, "POST", { text: "Local provider is absent; hold this message." });
      assert.equal(held.status, 201); assert.equal(held.body.status, "hidden");
      assert.equal(await second.evaluate(() => window.roomEvents.some((event) => event.type === "chat")), false);
      assert.equal((await request(page, `/v1/rooms/${room.body.id}`, "DELETE")).status, 204);
      await context.close(); await secondContext.close();
      console.log(`${name}: real guest claim, sync, offline merge, process restart, local reload, deletion, room commands, captured edits, reconnect, and held chat passed`);
    } finally { await browser.close(); }
  }
} finally { await stop(); await new Promise((resolve) => siteServer.close(resolve)); await rm(local, { recursive: true, force: true }); }
