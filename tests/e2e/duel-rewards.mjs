// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Local test host configuration.
// Real browser transport and services. This does not test the missing /duel product UI.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
import { createInterface } from "node:readline";
import { chromium, devices, firefox, webkit } from "@playwright/test";
import { testStorage } from "../../tools/e2e-origins.mjs";

const root = path.resolve(".");
const output = path.resolve(process.env.DUEL_REWARD_OUTPUT ?? ".local/duel-reward-browser");
const api = "http://localhost:8081";
const manifestPath = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? ".local/api-test-pack/manifest.json",
);
const manifestBytes = await readFile(manifestPath);
const manifest = JSON.parse(manifestBytes);
const coreBytes = await readFile(path.resolve(path.dirname(manifestPath), manifest.core.path));
const core = JSON.parse(coreBytes);
core.duelPool = ["signal-01", "signal-10", "wire-21", "wire-04"];
// This fixture pack has no Path pack index next to it, so the API would refuse its Path
// challenge stages. Duels need no challenges: leave the Path challenges out.
for (const [id, challenge] of Object.entries(core.challenges ?? {}))
  if (Object.values(challenge.stages ?? {}).some((stage) => stage.spec?.lab?.kind === "path"))
    delete core.challenges[id];
for (const id of core.duelPool) assert.ok(core.levels[id], `The held pack needs ${id}.`);
await mkdir(output, { recursive: true });
const packPath = path.join(output, "fixture-core.json");
await writeFile(packPath, JSON.stringify(core));
const require = createRequire(path.join(root, "packages/api-client/package.json"));
const { build } = require("esbuild");
const bundle = await build({
  stdin: {
    contents:
      'export * as Y from "yjs"; export { createSyncProvider } from "./src/sync/provider"; export { createDuelConnection } from "./src/duel/provider";',
    resolveDir: path.join(root, "packages/api-client"),
    loader: "ts",
  },
  bundle: true,
  write: false,
  format: "iife",
  globalName: "DuelFixture",
  target: "es2022",
});
const client = bundle.outputFiles[0].text;
const server = http.createServer((req, res) => {
  if (!["/", "/client.js"].includes(req.url)) {
    res.writeHead(404);
    res.end();
    return;
  }
  res.writeHead(200, {
    "Content-Type": req.url === "/client.js" ? "text/javascript" : "text/html",
    "Cache-Control": "no-store",
  });
  res.end(
    req.url === "/client.js"
      ? client
      : '<!doctype html><html lang="en"><title>Local duel transport test</title><body><p>Local transport test. This is not the duel page.</p><script src="/client.js"></script></body></html>',
  );
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const site = `http://localhost:${server.address().port}`;
const profiles = [
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
].filter(([name]) => !process.env.DUEL_REWARD_PROFILE || name === process.env.DUEL_REWARD_PROFILE);
assert.ok(profiles.length);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const sourceFiles = [
  "crates/db/migrations/202610030026_b3_retention_rewards.sql",
  "crates/worker/src/duel.rs",
  "crates/worker/src/duel/rewards.rs",
  "crates/worker/src/lib.rs",
  "crates/api/examples/duel_rewards_e2e.rs",
  "packages/api-client/src/duel/provider.ts",
  "packages/api-client/src/sync/provider.ts",
  "tests/e2e/duel-rewards.mjs",
];
const sources = Object.fromEntries(
  await Promise.all(sourceFiles.map(async (file) => [file, sha(await readFile(file))])),
);
const binary = path.join(output, "duel_rewards_e2e");
const original = path.resolve(
  process.env.DUEL_REWARD_BINARY ??
    path.join(process.env.CARGO_TARGET_DIR ?? "target", "debug/examples/duel_rewards_e2e"),
);
const results = [];
const cleanups = [];
async function startHost(fault) {
  const child = spawn(binary, [], {
    cwd: root,
    env: {
      ...process.env,
      ...testStorage(process.env),
      TEST_SITE_URL: site,
      TEST_API_URL: api,
      TEST_CONTENT_MANIFEST: packPath,
    },
    stdio: ["pipe", "pipe", "inherit"],
  });
  const lines = createInterface({ input: child.stdout });
  const queue = [];
  let pending,
    ended = false,
    cleanup,
    objectCleanup;
  const exited = new Promise((resolve) =>
    child.once("close", (code) => {
      ended = true;
      pending?.reject(Error(`Duel host exited (${code}).`));
      resolve(code);
    }),
  );
  child.once("error", (error) => pending?.reject(error));
  lines.on("line", (line) => {
    try {
      const value = JSON.parse(line);
      if (Object.hasOwn(value, "objectsRemoved")) {
        objectCleanup = value.objectsRemoved;
        return;
      }
      if (value.stopped) cleanup = value;
      if (value.ready && fault === "timeout") return;
      if (value.ready && fault === "invalid-json") throw Error("Test readiness failure");
      if (pending) {
        const next = pending;
        pending = undefined;
        next.resolve(value);
      } else queue.push(value);
    } catch {
      const next = pending;
      pending = undefined;
      next?.reject(Error("The duel host returned invalid JSON."));
    }
  });
  function next() {
    if (queue.length) return Promise.resolve(queue.shift());
    if (ended) return Promise.reject(Error("The duel host stopped."));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => {
          pending = undefined;
          reject(Error("The duel host timed out."));
        },
        fault === "timeout" ? 100 : 60_000,
      );
      pending = {
        resolve: (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(timer);
          reject(error);
        },
      };
    });
  }
  function checkCleanup() {
    assert.deepEqual(cleanup, { stopped: true, databaseRemoved: true, namespaceRemoved: true });
    assert.equal(typeof objectCleanup, "number");
    cleanups.push({ ...cleanup, objectsRemoved: objectCleanup, fault: fault ?? null });
  }
  try {
    const ready = await next();
    assert.equal(ready.ready, true);
    assert.match(ready.database, /^cogore_duel_reward_e2e_[0-9a-f]{32}$/);
    assert.ok(ready.now > ready.activatedAt);
  } catch (error) {
    child.stdin.end();
    await exited;
    lines.close();
    checkCleanup();
    throw error;
  }
  return {
    send(value) {
      child.stdin.write(`${JSON.stringify(value)}\n`);
      return next();
    },
    async stop() {
      if (!ended) {
        child.stdin.write('{"type":"stop"}\n');
        await next();
        child.stdin.end();
      }
      assert.equal(await exited, 0);
      lines.close();
      checkCleanup();
    },
  };
}
async function request(page, route, method = "POST", body) {
  return page.evaluate(
    async ({ api, route, method, body }) => {
      const response = await fetch(api + route, {
        method,
        credentials: "include",
        headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      });
      return {
        status: response.status,
        body: response.status === 204 ? null : await response.json(),
      };
    },
    { api, route, method, body },
  );
}
async function checked(page, route, method, body, expected = 200) {
  const response = await request(page, route, method, body);
  assert.equal(response.status, expected, `${method} ${route}: ${JSON.stringify(response.body)}`);
  return response.body;
}
async function code(host, email) {
  for (let n = 0; n < 100; n++) {
    const { letters } = await host.send({ type: "inspect" });
    const letter = letters.findLast(
      (value) => value.includes(email) && /Subject: Your Cogore code: \d{6}/.test(value),
    );
    if (letter) return letter.match(/Subject: Your Cogore code: (\d{6})/)[1];
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  throw Error("The local SMTP server did not receive the code.");
}
async function login(host, page) {
  const email = `duel-${randomUUID()}@example.test`;
  await checked(
    page,
    "/v1/auth/email/start",
    "POST",
    { email, locale: "en", turnstile: "local-browser-test-proof" },
    202,
  );
  await checked(page, "/v1/auth/email/verify", "POST", {
    email,
    code: await code(host, email),
    ageConfirmed: true,
  });
  return { email, ...(await checked(page, "/v1/me", "GET")) };
}
async function connect(page) {
  await page.evaluate(
    ({ api }) => {
      window.duelProvider?.close();
      window.duelEvents = [];
      window.duelProvider = window.DuelFixture.createDuelConnection({
        ticket: async () => {
          const r = await fetch(`${api}/v1/duels/queue`, {
            method: "POST",
            credentials: "include",
            headers: { "Content-Type": "application/json", "X-Cogore-CSRF": "1" },
            body: JSON.stringify({ mode: "live" }),
          });
          if (!r.ok) throw Error(`Queue failed: ${r.status}`);
          return r.json();
        },
        onState: (state) => {
          window.duelState = state;
        },
        onEvent: (event) => {
          window.duelEvents.push(event);
        },
      });
      window.duelProvider.connect();
    },
    { api },
  );
  await page.waitForFunction(() => window.duelState === "connected");
}
async function matched(page) {
  await page.waitForFunction(() =>
    window.duelEvents.some((event) => event.type === "matched" || event.type === "error"),
  );
  const event = await page.evaluate(() =>
    window.duelEvents.find((event) => ["matched", "error"].includes(event.type)),
  );
  assert.equal(event.type, "matched", JSON.stringify(event));
  return event.data;
}
async function pair(a, b, host) {
  await connect(a);
  await connect(b);
  if (host) await host.send({ type: "advance", seconds: 10 });
  const [x, y] = await Promise.all([matched(a), matched(b)]);
  assert.equal(x.id, y.id);
  return [x, y];
}
async function edit(page, id, reference) {
  await page.evaluate(
    ({ api, id }) => {
      window.board?.provider.destroy();
      window.board?.doc.destroy();
      window.boardState = "opening";
      const { Y, createSyncProvider } = window.DuelFixture;
      const doc = new Y.Doc();
      for (const key of ["meta", "nodes", "links"]) doc.getMap(key);
      const provider = createSyncProvider(doc, {
        docId: id,
        onState: (value) => {
          window.boardState = value;
        },
        token: async () => {
          const r = await fetch(`${api}/v1/boards/${id}/token`, {
            method: "POST",
            credentials: "include",
            headers: { "X-Cogore-CSRF": "1" },
          });
          if (!r.ok) throw Error(`Board token failed: ${r.status}`);
          return r.json();
        },
      });
      window.board = { doc, provider };
      void provider.connect();
    },
    { api, id },
  );
  await page.waitForFunction(
    () => window.boardState === "connected" && window.board.doc.getMap("meta").get("title"),
  );
  await page.evaluate(async (board) => {
    const { Y } = window.DuelFixture;
    const { doc, provider } = window.board;
    doc.transact(() => {
      const nodes = doc.getMap("nodes"),
        links = doc.getMap("links");
      nodes.clear();
      links.clear();
      for (const [kind, values] of [
        ["part", board.parts],
        ["zone", board.zones],
      ]) {
        values.forEach((node, index) => {
          const map = new Y.Map();
          nodes.set(node.id, map);
          for (const [key, value] of Object.entries(node))
            if (!["id", "props", "label"].includes(key)) map.set(key, value);
          map.set("kind", kind);
          map.set("v", 1);
          map.set("z", String(index).padStart(8, "0"));
          if (!map.has("parent")) map.set("parent", null);
          if (!map.has("locked")) map.set("locked", false);
          map.set("label", new Y.Text());
          const props = new Y.Map();
          map.set("props", props);
          for (const [key, value] of Object.entries(node.props)) props.set(key, value);
        });
      }
      for (const link of board.connections) {
        const map = new Y.Map();
        links.set(link.id, map);
        for (const [key, value] of Object.entries(link)) if (key !== "id") map.set(key, value);
      }
    });
    await provider.flush();
  }, reference);
}
async function settle(host, duel, rating = "rated") {
  for (let n = 0; n < 20; n++) {
    const state = await host.send({ type: "inspect" });
    if (state.duels.find((value) => value.id === duel)?.ratingStatus === rating) return state;
    assert.equal((await host.send({ type: "tick" })).worked, true, JSON.stringify(state.jobs));
  }
  throw Error("The real worker did not settle the duel.");
}
async function xp(page) {
  return (await checked(page, "/v1/me", "GET")).xp;
}
async function moderator(host, page, account) {
  await checked(
    page,
    "/v1/me/step-up/email/start",
    "POST",
    { turnstile: "local-browser-test-proof" },
    202,
  );
  await checked(page, "/v1/me/step-up", "POST", {
    method: "email",
    code: await code(host, account.email),
  });
  const setup = await checked(page, "/v1/me/totp/setup", "POST");
  await checked(
    page,
    "/v1/me/totp/confirm",
    "POST",
    await host.send({ type: "totp", secret: setup.secret }),
  );
  await host.send({ type: "advance", seconds: 30 });
  await checked(page, "/v1/me/step-up", "POST", {
    method: "totp",
    ...(await host.send({ type: "totp", secret: setup.secret })),
  });
  await host.send({ type: "moderator", user_id: account.id });
}
try {
  if (!process.env.DUEL_REWARD_BINARY) {
    const build = spawn(
      "cargo",
      [
        ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
        "build",
        "--locked",
        "-p",
        "cogore-api",
        "--features",
        "integration-tests",
        "--example",
        "duel_rewards_e2e",
      ],
      { cwd: root, env: { ...process.env, CARGO_BUILD_JOBS: "4" }, stdio: "inherit" },
    );
    assert.equal(
      await new Promise((resolve, reject) => {
        build.once("error", reject);
        build.once("exit", resolve);
      }),
      0,
      "The current test host must build.",
    );
  }
  await copyFile(original, binary);
  await writeFile(
    path.join(output, "checkpoint.json"),
    JSON.stringify(
      {
        sources,
        binary: sha(await readFile(binary)),
        manifest: sha(manifestBytes),
        core: sha(coreBytes),
        fixtureCore: sha(await readFile(packPath)),
        browserClient: sha(client),
        productUi: false,
      },
      null,
      2,
    ),
  );
  for (const fault of ["timeout", "invalid-json"]) await assert.rejects(startHost(fault));
  for (const [name, type, options] of profiles) {
    const host = await startHost();
    let browser;
    try {
      browser = await type.launch();
      const pages = [];
      for (let n = 0; n < 4; n++) {
        const context = await browser.newContext({ ...options, serviceWorkers: "block" });
        const page = await context.newPage();
        await context.route("**/*", async (route) => {
          const u = new URL(route.request().url());
          assert.ok(
            [new URL(site).origin, api].includes(u.origin),
            `Unexpected origin: ${u.origin}`,
          );
          await route.continue();
        });
        await page.goto(site);
        pages.push(page);
      }
      const [a, b, player, peer] = pages;
      const accounts = [];
      for (const page of pages) accounts.push(await login(host, page));
      for (const page of [a, b]) await checked(page, "/v1/me", "PATCH", { publicProfile: true });
      for (let n = 0; n < 2; n++) {
        const [one, two] = await pair(a, b);
        await host.send({ type: "advance", seconds: 6 });
        const reference = await host.send({ type: "reference", level: one.levelRef });
        await edit(a, one.myBoardId, reference);
        await edit(b, two.myBoardId, reference);
        await host.send({ type: "advance", seconds: 234 });
        await settle(host, one.id);
      }
      const sourceXp = [await xp(a), await xp(b)];
      const earned = [];
      for (let index = 0; index < 6; index++) {
        let duel;
        if (index < 3) {
          await connect(player);
          await host.send({ type: "advance", seconds: 25 });
          await player.waitForFunction(() =>
            window.duelEvents.some((event) => event.type === "state" && event.data.ghostOffer),
          );
          await player.evaluate(() => {
            const offer = window.duelEvents.find(
              (event) => event.type === "state" && event.data.ghostOffer,
            ).data.ghostOffer;
            window.duelProvider.send({ type: "accept_ghost", data: { ghost_id: offer.id } });
          });
          duel = await matched(player);
          assert.equal(duel.isGhost, true);
        } else {
          [duel] = await pair(player, peer, host);
        }
        await host.send({ type: "advance", seconds: 240 });
        const state = await settle(host, duel.id);
        const event = state.rewards.find(
          (value) => value.duel_id === duel.id && value.user_id === accounts[2].id,
        );
        assert.equal(event.daily_ordinal, index + 1);
        assert.equal(event.xp_delta, [2, 5].includes(index) ? 0 : 10);
        assert.equal(event.reason, index === 2 ? "ghostCap" : index === 5 ? "dayCap" : "eligible");
        assert.equal(await xp(player), [10, 20, 20, 30, 40, 40][index]);
        earned.push(event);
      }
      assert.deepEqual([await xp(a), await xp(b)], sourceXp);
      assert.equal(await xp(peer), 30);
      await player.reload();
      assert.equal(await xp(player), 40, "Rewards persist after browser reload.");
      // A real early bulk edit creates a review. A real second-factor admin accepts it.
      await moderator(host, a, accounts[0]);
      const [held] = await pair(a, b);
      const reference = await host.send({ type: "reference", level: held.levelRef });
      const invalid = {
        ...reference,
        parts: [
          ...reference.parts,
          ...[0, 1, 2].map((i) => ({
            id: `bulk${i}`,
            type: "unknown.part",
            x: 0,
            y: 0,
            props: {},
          })),
        ],
      };
      await edit(a, held.myBoardId, invalid);
      await host.send({ type: "advance", seconds: 240 });
      const pending = await settle(host, held.id, "review");
      assert.equal(
        pending.rewards.some((value) => value.duel_id === held.id),
        false,
      );
      const flag = pending.flags.find((value) => value.duel === held.id);
      assert.ok(flag);
      for (let n = 0; n < 2; n++)
        await checked(a, `/v1/admin/moderation/${flag.id}/resolve`, "POST", {
          action: "allow",
          reason: "The exact local test replay was checked.",
        });
      const accepted = await settle(host, held.id);
      const decision = accepted.rewards.find(
        (value) => value.duel_id === held.id && value.user_id === accounts[0].id,
      );
      assert.equal(decision.daily_ordinal, 3);
      assert.equal(decision.xp_delta, 10);
      assert.equal(await xp(a), sourceXp[0] + 10);
      assert.equal(await xp(b), sourceXp[1] + 10);
      assert.equal(await xp(player), 40);
      assert.equal(accepted.rewards.filter((value) => value.duel_id === held.id).length, 2);
      results.push({
        profile: name,
        passed: true,
        productUi: false,
        ratedMixedResults: earned,
        acceptedReview: decision,
      });
      console.log(`${name}: duel reward transport passed`);
    } finally {
      await browser?.close();
      await host.stop();
    }
    await writeFile(
      path.join(output, "result.json"),
      JSON.stringify({ results, cleanups, complete: results.length === profiles.length }, null, 2),
    );
  }
  for (const file of sourceFiles)
    assert.equal(sha(await readFile(file)), sources[file], `Source changed: ${file}`);
} finally {
  await new Promise((resolve) => server.close(resolve));
  await writeFile(path.join(output, "cleanup.json"), JSON.stringify(cleanups, null, 2));
}
