// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Local integration test configuration.
// Real browser transport, two accounts, Postgres, Redis, Mailpit, and S3. No HTTP mocks.
import assert from "node:assert/strict";
import { spawn, execFile } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { cp, mkdir, mkdtemp, readFile, writeFile, rm } from "node:fs/promises";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { chromium, firefox, webkit, devices } from "@playwright/test";
const exec = promisify(execFile);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const require = createRequire(path.join(root, "packages/api-client/package.json"));
const { build } = require("esbuild");
const bundle = await build({ stdin: { contents: 'export * as Y from "yjs"; export { createSyncProvider } from "./src/sync/provider"; export { createDuelConnection } from "./src/duel/provider";', resolveDir: path.join(root, "packages/api-client"), loader: "ts" }, bundle: true, write: false, format: "iife", globalName: "DuelFixture", target: "es2022" });
const siteServer = http.createServer((request, response) => {
  response.writeHead(200, { "Content-Type": request.url === "/client.js" ? "text/javascript" : "text/html" });
  response.end(request.url === "/client.js" ? bundle.outputFiles[0].text : '<!doctype html><title>Local duel test</title><script src="/client.js"></script>');
});
await new Promise((resolve) => siteServer.listen(0, "127.0.0.1", resolve));
const site = `http://localhost:${siteServer.address().port}`;
const api = `http://localhost:${process.env.TEST_DUEL_API_PORT ?? "8281"}`;
await mkdir(path.join(root, ".local"), { recursive: true });
const local = await mkdtemp(path.join(root, ".local/duel-browser-"));
const database = `cogore_duel_browser_${randomBytes(8).toString("hex")}`;
const found = await exec("docker", ["ps", "--filter", "label=com.docker.compose.service=postgres", "--format", "{{.ID}}\t{{.Ports}}"], { timeout: 15_000 });
const container = found.stdout.split("\n").find((line) => line.includes("127.0.0.1:55432->5432"))?.split("\t")[0];
if (!container || !/^[a-f0-9]+$/.test(container)) throw Error("The local test Postgres container is required.");
async function sql(query, name = database) {
  return (await exec("docker", ["exec", container, "psql", "-U", "cogore", "-d", name, "-v", "ON_ERROR_STOP=1", "-At", "-c", query], { timeout: 15_000 })).stdout.trim();
}
const manifest = JSON.parse(await readFile(path.join(root, "apps/web/public/packs/manifest.json"), "utf8"));
const core = JSON.parse(await readFile(path.join(root, "apps/web/public/packs", manifest.core.path), "utf8"));
core.duelPool = ["signal-01", "signal-10", "wire-21", "wire-04"];
const pack = path.join(local, "core.json"); await writeFile(pack, JSON.stringify(core));
const secret = () => randomBytes(32).toString("base64url");
const env = { ...process.env, APP_ENV: "dev", TEST_SITE_URL: site, TEST_API_URL: api,
  TEST_PROVIDER_PORT: process.env.TEST_DUEL_PROVIDER_PORT ?? "8299", CONTENT_PACK_PATH: pack,
  SESSION_PEPPER: secret(), EMAIL_CODE_PEPPER: secret(), TOTP_ENC_KEY: secret(), DOC_TOKEN_KEY: secret(), TURNSTILE_SECRET: secret(), GITHUB_CLIENT_SECRET: secret(),
  TEST_DATABASE_URL: `postgres://cogore:local-development-only@127.0.0.1:55432/${database}`,
  TEST_REDIS_NAMESPACE: database, TEST_S3_ENDPOINT: process.env.TEST_S3_ENDPOINT ?? "http://127.0.0.1:59000",
  TEST_S3_ACCESS_KEY_ID: process.env.TEST_S3_ACCESS_KEY_ID ?? "cogore-local", TEST_S3_SECRET_ACCESS_KEY: process.env.TEST_S3_SECRET_ACCESS_KEY ?? "local-development-only", CARGO_BUILD_JOBS: "4" };
const workerEnv = { ...env, DATABASE_URL: env.TEST_DATABASE_URL, REDIS_URL: process.env.TEST_REDIS_URL ?? "redis://127.0.0.1:56379", REDIS_NAMESPACE: database, R2_ENDPOINT: env.TEST_S3_ENDPOINT, R2_ACCESS_KEY_ID: env.TEST_S3_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY: env.TEST_S3_SECRET_ACCESS_KEY };
let backend;
async function stop() { if (!backend || backend.exitCode !== null || backend.signalCode !== null) return; const ended = once(backend, "exit"); process.kill(-backend.pid, "SIGTERM"); await ended; backend = undefined; }
async function start() {
  backend = spawn(process.execPath, ["tests/e2e/support/start-backend.mjs"], { cwd: root, env, detached: true, stdio: ["ignore", "ignore", "inherit"] });
  for (let i = 0; i < 200; i++) { if (backend.exitCode !== null) throw Error("Duel API stopped."); try { if ((await fetch(`${api}/readyz`)).ok) return; } catch {} await new Promise((resolve) => setTimeout(resolve, 100)); }
  throw Error("Duel API did not start.");
}
async function request(page, route, method = "POST", body) {
  return page.evaluate(async ({ api, route, method, body }) => { const response = await fetch(api + route, { method, credentials: "include", headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) }); return { status: response.status, body: response.status === 204 ? null : await response.json() }; }, { api, route, method, body });
}
async function login(page) {
  const email = `duel-${randomBytes(8).toString("hex")}@example.test`;
  assert.equal((await request(page, "/v1/auth/email/start", "POST", { email, locale: "en", turnstile: "local-browser-test-proof" })).status, 202);
  let code;
  for (let i = 0; i < 100; i++) { const result = await (await fetch(`${process.env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025"}/api/v1/search?query=${encodeURIComponent(`to:${email}`)}`)).json(); code = result.messages?.find((m) => m.Subject.includes("Cogore code"))?.Subject.match(/\b(\d{6})\b/)?.[1]; if (code) break; await new Promise((resolve) => setTimeout(resolve, 100)); }
  assert.ok(code, "Mailpit must receive the actual email"); assert.equal((await request(page, "/v1/auth/email/verify", "POST", { email, code, ageConfirmed: true })).status, 200);
}
async function connect(page, mode = "live") {
  await page.evaluate(({ api, mode }) => { window.duelEvents = []; window.duelProvider = window.DuelFixture.createDuelConnection({ ticket: async () => { const response = await fetch(`${api}/v1/duels/queue`, { method: "POST", credentials: "include", headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" }, body: JSON.stringify({ mode }) }); if (!response.ok) throw Error(`Queue failed: ${response.status}`); return response.json(); }, onState: (value) => { window.duelConnectionState = value; }, onEvent: (value) => { window.duelEvents.push(value); } }); window.duelProvider.connect(); }, { api, mode });
}
async function waitDuel(page) { await page.waitForFunction(() => window.duelEvents.some((event) => event.type === "matched")); return page.evaluate(() => window.duelEvents.find((event) => event.type === "matched").data); }
async function openBoard(page, id) {
  await page.evaluate(({ api, id }) => { const { Y, createSyncProvider } = window.DuelFixture; const doc = new Y.Doc(); for (const root of ["meta", "nodes", "links"]) doc.getMap(root); const provider = createSyncProvider(doc, { docId: id, onState: (state) => { window.boardState = state; }, token: async () => { const response = await fetch(`${api}/v1/boards/${id}/token`, { method: "POST", credentials: "include", headers: { "X-Cogore-CSRF": "1" } }); if (!response.ok) throw Error(`Board token failed: ${response.status}`); return response.json(); } }); window.duelBoard = { doc, provider }; void provider.connect(); }, { api, id });
  await page.waitForFunction(() => window.boardState === "connected" && window.duelBoard.doc.getMap("meta").get("title"));
}
const profiles = [["desktop-chromium", chromium, {}], ["mobile-chromium", chromium, devices["Pixel 7"]], ["mobile-webkit", webkit, devices["iPhone 15"]], ["desktop-firefox", firefox, {}]];
let created = false;
try {
  await sql(`CREATE DATABASE ${database}`, "cogore"); created = true;
  if (!process.env.TEST_API_BINARY || !process.env.TEST_WORKER_BINARY) {
    const builder = spawn("cargo", ["+stable", "build", "-p", "cogore-api", "-p", "cogore-worker", "--bins"], { cwd: root, env, stdio: "inherit" }); const [status] = await once(builder, "exit"); assert.equal(status, 0);
  }
  const target = path.resolve(root, process.env.CARGO_TARGET_DIR ?? "target", "debug");
  for (const value of [process.env.TEST_API_BINARY,process.env.TEST_WORKER_BINARY]) if (value && (!path.isAbsolute(value) || !value.startsWith(path.join(root,".local/")))) throw Error("Test binaries must be absolute workspace .local paths.");
  await cp(process.env.TEST_API_BINARY ?? path.join(target, "cogore-api"), path.join(local, "cogore-api")); await cp(process.env.TEST_WORKER_BINARY ?? path.join(target, "cogore-worker"), path.join(local, "cogore-worker")); env.TEST_API_BINARY = path.join(local, "cogore-api");
  await start();
  for (const [name, browserType, options] of profiles) {
    const browser = await browserType.launch();
    try {
      const first = await browser.newContext(options); const second = await browser.newContext(options); const a = await first.newPage(); const b = await second.newPage(); await Promise.all([a.goto(site), b.goto(site)]); await login(a); await login(b); await connect(a); await connect(b);
      const [ad, bd] = await Promise.all([waitDuel(a), waitDuel(b)]); assert.equal(ad.id, bd.id); assert.notEqual(ad.myBoardId, bd.myBoardId); assert.equal(Date.parse(ad.endsAt) - Date.parse(ad.startedAt), 240_000); assert.ok(!JSON.stringify(ad).includes(bd.myBoardId)); assert.equal((await request(a, `/v1/boards/${bd.myBoardId}/token`)).status, 403); assert.equal((await request(a, `/v1/duels/${ad.id}/replay`, "GET")).status, 400);
      await openBoard(a, ad.myBoardId); await a.evaluate(async () => { window.duelBoard.doc.getMap("meta").set("title", "Browser duel edit"); await window.duelBoard.provider.flush(); });
      for (let i = 0; i < 30; i++) { const list = await request(a, "/v1/boards", "GET"); if (list.body.items?.find((board) => board.id === ad.myBoardId)?.title === "Browser duel edit") break; await new Promise((resolve) => setTimeout(resolve, 100)); }
      assert.equal((await request(a, "/v1/boards", "GET")).body.items.find((board) => board.id === ad.myBoardId)?.title, "Browser duel edit");
      await a.evaluate(async () => { const provider=window.duelBoard.provider; window.duelBoard.doc.getMap("meta").set("flushDisconnect",true); const wait=provider.flush().then(()=>false,()=>true);provider.disconnect();if(!await wait)throw Error("A disconnected flush must reject.");await provider.connect(); });
      await a.waitForFunction(()=>window.boardState==="connected");await a.evaluate(()=>window.duelBoard.provider.flush());
      if (name === "desktop-chromium") {
        const lock = sql("BEGIN; LOCK TABLE boards IN ACCESS EXCLUSIVE MODE; SELECT pg_sleep(12); COMMIT;");
        for (let i=0;i<40;i++) { if (await sql("SELECT EXISTS(SELECT 1 FROM pg_locks WHERE relation='boards'::regclass AND mode='AccessExclusiveLock' AND granted)") === "t") break; await new Promise((resolve)=>setTimeout(resolve,50)); }
        const timedOut = await a.evaluate(() => window.duelBoard.provider.flush().then(()=>false,(error)=>error.message.includes("timed out")));
        assert.equal(timedOut,true,"A stored-edit wait must reject after its real timeout"); await lock;
        await a.evaluate(()=>window.duelBoard.provider.flush());
      }
      await stop(); await start(); await a.waitForFunction(() => window.duelConnectionState === "connected"); await b.waitForFunction(() => window.duelConnectionState === "connected"); await a.waitForFunction(() => window.duelEvents.filter((event) => event.type === "state" && event.data.duel).length >= 2);
      assert.match(ad.id, /^[0-9a-f-]{36}$/); await new Promise((resolve) => setTimeout(resolve, 1100)); await sql(`UPDATE duels SET ends_at=date_trunc('second',NOW()) WHERE id='${ad.id}'; UPDATE jobs SET run_at=NOW()-INTERVAL '1 second' WHERE dedupe_key='duel.judge:${ad.id}';`);
      await exec(path.join(local, "cogore-worker"), ["--once"], { cwd: root, env: workerEnv, timeout: 60_000 });
      await a.waitForFunction(() => window.duelEvents.some((event) => event.type === "finished")); await b.waitForFunction(() => window.duelEvents.some((event) => event.type === "finished"));
      const replay = await request(a, `/v1/duels/${ad.id}/replay`, "GET"); assert.equal(replay.status, 200); assert.equal(replay.body.players.length, 2); assert.equal(typeof replay.body.burnInSeed, "string");
      assert.equal(await a.evaluate(() => window.duelConnectionState), "closed");
      await a.evaluate(()=>window.duelBoard.provider.destroy());
      await connect(a,"chaos");await connect(b,"chaos");
      const [ac,bc]=await Promise.all([waitDuel(a),waitDuel(b)]);assert.equal(ac.mode,"chaos");assert.notEqual(ac.levelRef,ad.levelRef);assert.ok(!JSON.stringify(ac).includes(bc.myBoardId));
      assert.equal((await request(a,`/v1/boards/${bc.myBoardId}/token`)).status,403);
      await new Promise((resolve)=>setTimeout(resolve,1100));
      await sql(`UPDATE duels SET ends_at=date_trunc('second',NOW()) WHERE id='${ac.id}'; UPDATE jobs SET run_at=NOW()-INTERVAL '1 second' WHERE dedupe_key='duel.judge:${ac.id}';`);
      await exec(path.join(local,"cogore-worker"),["--once"],{cwd:root,env:workerEnv,timeout:60_000});
      await a.waitForFunction(()=>window.duelEvents.some((event)=>event.type==="state"&&event.data.chaos));
      const chaos=await a.evaluate(()=>window.duelEvents.find((event)=>event.type==="state"&&event.data.chaos).data.chaos);
      assert.equal(chaos.swappedBoardId,bc.myBoardId);assert.equal(Date.parse(chaos.endsAt)-Date.parse(chaos.startsAt),60_000);assert.equal(chaos.cards.length,3);
      assert.equal((await request(a,`/v1/boards/${bc.myBoardId}/token`)).body.role,"viewer");
      const card=chaos.cards.find((value)=>value.kind==="spike_traffic");assert.ok(card.allowedTargetIds.length);
      await a.evaluate((card)=>{const command={type:"chaos",data:{card_id:card.id,target_id:card.allowedTargetIds[0]}};window.duelProvider.send(command);window.duelProvider.send(command);},card);
      await a.waitForFunction((id)=>window.duelEvents.some((event)=>event.type==="state"&&event.data.chaos?.cards.some((card)=>card.id===id&&card.usedAt)),card.id);
      await stop();await start();
      await a.waitForFunction(()=>window.duelConnectionState==="connected");
      await a.waitForFunction(()=>window.duelEvents.filter((event)=>event.type==="state"&&event.data.chaos?.cards.some((card)=>card.usedAt)).length>=2);
      assert.equal((await request(a,`/v1/duels/${ac.id}/replay`,"GET")).status,400);
      await sql(`UPDATE duels SET chaos_ends_at=NOW()-INTERVAL '1 second' WHERE id='${ac.id}'; UPDATE jobs SET run_at=NOW()-INTERVAL '1 second' WHERE kind='duel.chaos.tick' AND payload->>'duelId'='${ac.id}' AND status='pending';`);
      await exec(path.join(local,"cogore-worker"),["--once"],{cwd:root,env:workerEnv,timeout:60_000});
      await a.waitForFunction(()=>window.duelEvents.some((event)=>event.type==="finished"));
      const chaosReplay=await request(a,`/v1/duels/${ac.id}/replay`,"GET");assert.equal(chaosReplay.status,200);assert.ok(chaosReplay.body.players.every((player)=>player.replay.simulationSeconds===60));assert.equal(chaosReplay.body.players.reduce((n,player)=>n+player.replay.injectedEvents.length,0),1);
      await first.close(); await second.close(); console.log(`${name}: live and Chaos matches, private boards, flush, cards, reconnect, native judge, and replay passed`);
    } finally { await browser.close(); }
  }
} finally {
  await stop();
  if (created) {
    try { if (await sql("SELECT to_regclass('public.boards')")) { await sql("UPDATE boards SET deleted_at=NOW(); UPDATE duels SET core_key=NULL; UPDATE jobs SET run_at=NOW() WHERE kind IN ('storage.delete','storage.delete_unclaimed') AND status='pending';"); const count = Number(await sql("SELECT count(*) FROM jobs WHERE status='pending' AND run_at<=NOW()")); for (let i = 0; i < count; i++) await exec(path.join(local, "cogore-worker"), ["--once"], { cwd: root, env: workerEnv, timeout: 60_000 }); } } catch (error) { console.error("Local duel object cleanup failed.", error.message); }
    await sql(`DROP DATABASE ${database} WITH (FORCE)`, "cogore");
  }
  siteServer.close(); await rm(local, { recursive: true, force: true });
}
