// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Standalone local service proof.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { createInterface } from "node:readline";
import AxeBuilder from "@axe-core/playwright";
import { chromium, devices, expect, firefox, request, webkit } from "@playwright/test";
import { testStorage } from "../../tools/e2e-origins.mjs";
import { answerAge } from "./support/age.mjs";
import { motionDone } from "./support/motion-done.mjs";
import { fixedServiceHost, localServiceSite } from "./support/service-inputs.mjs";
import { openSignedInSettings } from "./support/settings.mjs";

const root = path.resolve(".");
const output = path.resolve(process.env.FRIEND_OUTPUT ?? ".local/friend-browser");
const site = localServiceSite(process.env.TEST_SITE_URL);
const api = "http://localhost:8081";
const manifest = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? ".local/api-test-pack/manifest.json",
);
await readFile(manifest);
await readFile("apps/web/dist/u.html");
const appHash = createHash("sha256")
  .update(await readFile("apps/web/dist/index.html"))
  .digest("hex");
await mkdir(output, { recursive: true });
const profiles = [
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
].filter(([name]) => !process.env.FRIEND_PROFILE || name === process.env.FRIEND_PROFILE);
assert.ok(profiles.length, "Select a known browser profile.");
async function command(file, args, env = process.env) {
  const child = spawn(file, args, { cwd: root, env, stdio: "inherit" });
  const code = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", resolve);
  });
  assert.equal(code, 0, `${file} must pass`);
}
const fixedBinary = await fixedServiceHost(process.env, "REPORT");
if (!fixedBinary)
  await command(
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
      "report_e2e",
    ],
    { ...process.env, CARGO_BUILD_JOBS: "4" },
  );
const binary =
  fixedBinary ??
  path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "debug/examples/report_e2e");
async function startHost(fault) {
  const child = spawn(binary, [], {
    cwd: root,
    env: {
      ...process.env,
      ...testStorage(process.env),
      TEST_SITE_URL: site,
      TEST_API_URL: api,
      TEST_CONTENT_MANIFEST: manifest,
    },
    stdio: ["pipe", "pipe", "inherit"],
  });
  const lines = createInterface({ input: child.stdout });
  const queue = [];
  let pending,
    ended = false;
  let cleanup;
  const exited = new Promise((resolve) =>
    child.once("close", (code) => {
      ended = true;
      pending?.reject(Error(`Report host exited (${code}).`));
      resolve(code);
    }),
  );
  child.once("error", (error) => pending?.reject(error));
  lines.on("line", (line) => {
    try {
      const data = JSON.parse(line);
      if (data.stopped) cleanup = data;
      if (data.ready && fault === "timeout") return;
      if (data.ready && fault === "invalid-json") throw Error("Test invalid readiness JSON");
      if (pending) {
        const next = pending;
        pending = undefined;
        next.resolve(data);
      } else queue.push(data);
    } catch {
      const next = pending;
      pending = undefined;
      next?.reject(Error("The report host returned invalid JSON."));
    }
  });
  function next() {
    if (queue.length) return Promise.resolve(queue.shift());
    if (ended) return Promise.reject(Error("The report host stopped."));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => {
          pending = undefined;
          reject(Error("The report host timed out."));
        },
        // A debug build on a busy host can need more than a minute to load the content pack.
        fault === "timeout" ? 100 : 120_000,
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
  try {
    const ready = await next();
    assert.equal(ready.ready, true);
    assert.match(ready.database, /^cogore_report_e2e_[0-9a-f]{32}$/);
  } catch (error) {
    // EOF is a cleanup request even if startup has not reached its control loop.
    // Keep the pipe closed and wait for the host's checked DB/namespace cleanup.
    child.stdin.end();
    await exited;
    lines.close();
    assert.deepEqual(
      cleanup,
      { stopped: true, databaseRemoved: true, namespaceRemoved: true },
      "A failed readiness check must still remove its isolated state.",
    );
    throw error;
  }
  return {
    async send(value) {
      child.stdin.write(`${JSON.stringify(value)}\n`);
      return next();
    },
    async stop() {
      if (ended) {
        assert.equal(await exited, 0);
        return;
      }
      child.stdin.write('{"type":"stop"}\n');
      const stopped = await next();
      assert.deepEqual(stopped, { stopped: true, databaseRemoved: true, namespaceRemoved: true });
      child.stdin.end();
      assert.equal(await exited, 0);
      lines.close();
    },
  };
}
const front = spawn(process.execPath, ["tests/e2e/support/reminder-frontdoor.mjs"], {
  cwd: root,
  env: { ...process.env, TEST_SHARE_PORT: new URL(site).port, TEST_API_URL: api },
  stdio: ["pipe", "inherit", "inherit"],
});
const frontExited = new Promise((resolve) => front.once("exit", resolve));
const results = [];
const headers = { Origin: site, "X-Cogore-CSRF": "1" };
async function codeFor(host, email) {
  let code;
  await expect
    .poll(async () => {
      const data = await host.send({ type: "inspect" });
      code = data.letters
        .findLast((letter) => letter.includes(email))
        ?.match(/Subject:.*?\b(\d{6})\b/)?.[1];
      return code?.length;
    })
    .toBe(6);
  return code;
}
async function account(host, handle) {
  const client = await request.newContext({ baseURL: api, extraHTTPHeaders: headers });
  const email = `friend-owner-${randomUUID()}@example.test`;
  assert.equal(
    (
      await client.post("/v1/auth/email/start", {
        data: { email, locale: "en", turnstile: "local-browser-test-proof" },
      })
    ).status(),
    202,
  );
  const verified = await client.post("/v1/auth/email/verify", {
    data: { email, code: await codeFor(host, email), ageConfirmed: true },
  });
  assert.equal(verified.status(), 200);
  await verified.json();
  // Accounts start private; these players opt in to ranks, as the privacy settings allow.
  const user = await checked(
    await client.patch("/v1/me", { data: { handle, showOnLeaderboards: true } }),
  );
  return { client, email, user };
}
async function checked(response, status = 200) {
  assert.equal(response.status(), status, await response.text());
  assert.equal(response.headers()["cache-control"], "no-store");
  return status === 204 ? null : response.json();
}
async function rank(client, count) {
  const value = await checked(
    await client.get(`${api}/v1/leaderboards/level:signal-01:cost?friends=1`),
  );
  assert.equal(value.items.length, count);
}
async function empty(client) {
  assert.deepEqual(await checked(await client.get(`${api}/v1/me/friend-requests`)), {
    incoming: [],
    outgoing: [],
  });
}
const heldRoutes = new Set();
async function hold(page, url) {
  let release,
    entered = false,
    failure;
  const pending = new Set();
  const wait = new Promise((resolve) => {
    release = resolve;
  });
  const handler = async (route) => {
    entered = true;
    const task = (async () => {
      await wait;
      await route.continue();
    })();
    pending.add(task);
    try {
      await task;
    } catch (error) {
      failure = error;
    } finally {
      pending.delete(task);
    }
  };
  const finish = async () => {
    release();
    await Promise.allSettled(pending);
    await page.unroute(url, handler);
    heldRoutes.delete(finish);
    if (failure && !page.isClosed()) throw failure;
  };
  heldRoutes.add(finish);
  await page.route(url, handler);
  return { entered: () => entered, release: finish };
}
async function holdResponse(page, url) {
  let release,
    entered = false,
    failure;
  const pending = new Set();
  const wait = new Promise((resolve) => {
    release = resolve;
  });
  const handler = async (route) => {
    const task = (async () => {
      const response = await route.fetch();
      assert.equal(response.status(), 200);
      assert.equal((await response.json()).items.length, 1);
      entered = true;
      await wait;
      await route.fulfill({ response });
    })();
    pending.add(task);
    try {
      await task;
    } catch (error) {
      failure = error;
    } finally {
      pending.delete(task);
    }
  };
  const finish = async () => {
    release();
    await Promise.allSettled(pending);
    await page.unroute(url, handler);
    heldRoutes.delete(finish);
    if (failure && !page.isClosed()) throw failure;
  };
  heldRoutes.add(finish);
  await page.route(url, handler);
  return { entered: () => entered, release: finish };
}
try {
  await expect
    .poll(async () => {
      try {
        return (await fetch(`${site}/settings`)).status;
      } catch {
        return 0;
      }
    })
    .toBe(200);
  for (const [name, kind, options] of profiles) {
    const host = await startHost();
    let browser, owner, replacement, contextA, contextB;
    try {
      owner = await account(host, "friend-owner");
      browser = await kind.launch();
      contextA = await browser.newContext({
        ...options,
        storageState: await owner.client.storageState(),
        serviceWorkers: "block",
      });
      // LAND-08: the app asks /v1/me only when the signed-in marker exists.
      await contextA.addInitScript(
        (id) => localStorage.setItem("cogore:signed-in", id),
        owner.user.id,
      );
      contextB = await browser.newContext({ ...options, serviceWorkers: "block" });
      for (const context of [contextA, contextB])
        await context.tracing.start({ screenshots: true, snapshots: true });
      const a = await contextA.newPage(),
        b = await contextB.newPage();
      const remote = [];
      for (const context of [contextA, contextB])
        context.on("request", (r) => {
          if (!["localhost", "127.0.0.1"].includes(new URL(r.url()).hostname)) remote.push(r.url());
        });
      await openSignedInSettings(a, `${site}/settings`);
      const publicSaved = a.waitForResponse(
        (r) => r.url() === `${api}/v1/me` && r.request().method() === "PATCH",
      );
      await a.getByRole("checkbox", { name: "Public profile", exact: true }).check();
      await checked(await publicSaved);
      await a.getByRole("link", { name: "Public profile", exact: true }).click();
      await expect(a.getByRole("button", { name: "Share profile", exact: true })).toBeVisible();
      await expect(a.getByRole("button", { name: "Send friend request", exact: true })).toHaveCount(
        0,
      );
      const profileUrl = `${site}/u/${owner.user.handle}`;
      await b.goto(profileUrl);
      let sends = 0;
      b.on("request", (r) => {
        if (r.url() === `${api}/v1/me/friend-requests` && r.method() === "POST") sends++;
      });
      const signIn = b.getByRole("button", { name: "Sign in to add a friend", exact: true });
      await signIn.click();
      await b
        .getByRole("dialog", { name: "Sign in", exact: true })
        .getByRole("button", { name: "Close", exact: true })
        .click();
      await expect(signIn).toBeFocused();
      await signIn.click();
      const auth = b.getByRole("dialog", { name: "Sign in", exact: true });
      const email = `friend-reader-${randomUUID()}@example.test`;
      await auth.getByRole("textbox", { name: "Email", exact: true }).fill(email);
      await auth.getByRole("button", { name: "Send code", exact: true }).click();
      const held = await hold(b, `${api}/v1/profiles/${owner.user.handle}`);
      await auth.getByRole("textbox", { name: "Six-digit code" }).fill(await codeFor(host, email));
      await answerAge(b);
      await expect(auth).not.toBeVisible();
      await expect.poll(held.entered).toBe(true);
      assert.equal(sends, 0, "Sign-in and access refresh must not send an invitation.");
      await expect(b.getByRole("button", { name: "Send friend request", exact: true })).toHaveCount(
        0,
      );
      await held.release();
      const send = b.getByRole("button", { name: "Send friend request", exact: true });
      await expect(send).toBeEnabled();
      const member = await checked(await contextB.request.get(`${api}/v1/me`));
      // Accounts start private. B opts in to ranks too, as account() does for the owner, so
      // the friend boards below show whose runs a friendship adds or removes.
      await checked(
        await contextB.request.patch(`${api}/v1/me`, {
          headers,
          data: { showOnLeaderboards: true },
        }),
      );
      for (const client of [contextA.request, contextB.request])
        await checked(
          await client.post(`${api}/v1/runs`, {
            headers,
            data: await host.send({ type: "provenRun" }),
          }),
          201,
        );
      await rank(contextA.request, 1);
      await rank(contextB.request, 1);
      await empty(contextB.request);
      // Failure leaves an explicit retry; the next request uses the real route.
      let failed = false;
      const failOnce = async (route) => {
        if (route.request().method() !== "POST") return route.continue();
        failed = true;
        await route.fulfill({
          status: 503,
          contentType: "application/json",
          body: JSON.stringify({
            error: "not_ready",
            detail: "Friend request test failure",
            requestId: "local-fixture",
          }),
        });
      };
      await b.route(`${api}/v1/me/friend-requests`, failOnce);
      await send.click();
      await expect(b.locator(".friend-entry [role=alert]")).toBeVisible();
      await expect(b.locator(".friend-entry [role=alert]")).toContainText(
        "Friend request test failure",
      );
      assert.equal(failed, true);
      await b.unroute(`${api}/v1/me/friend-requests`, failOnce);
      await b
        .locator(".friend-entry")
        .getByRole("button", { name: "Try again", exact: true })
        .click();
      await expect(send).toBeEnabled();
      const sent = b.waitForResponse(
        (r) => r.url() === `${api}/v1/me/friend-requests` && r.request().method() === "POST",
      );
      const delayed = await hold(b, `${api}/v1/me/friend-requests`);
      await send.click();
      await expect.poll(delayed.entered).toBe(true);
      await expect(send).toBeDisabled();
      await delayed.release();
      const response = await sent;
      assert.deepEqual(response.request().postDataJSON(), {
        handle: owner.user.handle,
        expectedUserId: owner.user.id,
      });
      await checked(response, 201);
      await expect(b.locator(".friend-entry [role=status]")).toHaveText("Request sent");
      await rank(contextA.request, 1);
      await b.goto(`${site}/settings#friends`);
      const listB = b.locator("#friends"),
        listA = a.locator("#friends");
      await expect(
        listB.getByRole("button", { name: "Cancel request", exact: true }),
      ).toBeEnabled();
      await listB.getByRole("button", { name: "Cancel request", exact: true }).click();
      await expect(listB.getByRole("status")).toHaveText("Request removed.");
      await expect(listB.locator("h2")).toBeFocused();
      await empty(contextA.request);
      await empty(contextB.request);
      // A second request is explicitly declined. It grants no rank access.
      await b.goto(profileUrl);
      await b.getByRole("button", { name: "Send friend request", exact: true }).click();
      await expect(b.locator(".friend-entry [role=status]")).toHaveText("Request sent");
      await a.goto(`${site}/settings#friends`);
      await listA.getByRole("button", { name: "Decline", exact: true }).click();
      await expect(listA.getByRole("status")).toHaveText("Request removed.");
      await expect(listA.locator("h2")).toBeFocused();
      await rank(contextA.request, 1);
      await empty(contextB.request);
      // A pending request survives reload, then the recipient alone accepts it.
      await b.reload();
      await b.getByRole("button", { name: "Send friend request", exact: true }).click();
      await expect(b.locator(".friend-entry [role=status]")).toHaveText("Request sent");
      await b.reload();
      await expect(b.locator(".friend-entry [role=status]")).toHaveText("Request sent");
      await a.reload();
      await listA.getByRole("button", { name: "Accept", exact: true }).click();
      await expect(listA.getByRole("status")).toHaveText("Friend added.");
      await expect(listA.getByRole("button", { name: "Remove friend", exact: true })).toBeFocused();
      await b.reload();
      await expect(b.locator(".friend-entry [role=status]")).toHaveText("Friends");
      for (const client of [contextA.request, contextB.request]) await rank(client, 2);
      await empty(contextA.request);
      await empty(contextB.request);
      await b.goto(`${site}/settings#friends`);
      await expect(listB.locator(".friend-identity strong")).toHaveText(owner.user.handle);
      await expect(listA.locator(".friend-identity strong")).toHaveText(member.handle);
      // A completed private response from the old session must not revive its
      // rows after sign-out. The response is real; only delivery is delayed.
      const stalePage = await contextA.newPage();
      const stale = await holdResponse(stalePage, `${api}/v1/me/friends`);
      await stalePage.goto(`${site}/settings#friends`);
      await expect.poll(stale.entered).toBe(true);
      await stalePage.getByRole("button", { name: "Sign out", exact: true }).click();
      await expect(stalePage.locator("#friends")).toHaveCount(0);
      await stale.release();
      await expect(stalePage.locator("#friends")).toHaveCount(0);
      await expect(stalePage.getByText(member.handle, { exact: true })).toHaveCount(0);
      await stalePage.close();
      await host.send({ type: "advance", seconds: 61 });
      await checked(
        await contextA.request.post(`${api}/v1/auth/email/start`, {
          headers,
          data: { email: owner.email, locale: "en", turnstile: "local-browser-test-proof" },
        }),
        202,
      );
      await checked(
        await contextA.request.post(`${api}/v1/auth/email/verify`, {
          headers,
          data: { email: owner.email, code: await codeFor(host, owner.email), ageConfirmed: true },
        }),
      );
      await a.reload();
      for (const theme of ["Night", "Day"]) {
        const saved = a.waitForResponse(
          (r) => r.url() === `${api}/v1/me` && r.request().method() === "PATCH",
        );
        await a.getByRole("button", { name: theme, exact: true }).click();
        await checked(await saved);
        await listA.scrollIntoViewIfNeeded();
        await motionDone(a);
        assert.deepEqual(
          (
            await new AxeBuilder({ page: a })
              .include("#friends")
              .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
              .analyze()
          ).violations,
          [],
        );
        assert.ok(
          (await listA.getByRole("button", { name: "Remove friend", exact: true }).boundingBox())
            .height >= 44,
        );
        assert.equal(
          await a.evaluate(() => document.documentElement.scrollWidth > innerWidth),
          false,
        );
        await a.screenshot({
          path: path.join(output, `${name}-${theme.replaceAll(" ", "-")}.png`),
          fullPage: true,
        });
      }
      // Profile privacy remains separate from accepted minimal identity.
      const optedOut = a.waitForResponse(
        (r) => r.url() === `${api}/v1/me` && r.request().method() === "PATCH",
      );
      await a.getByRole("checkbox", { name: "Public profile", exact: true }).uncheck();
      await checked(await optedOut);
      assert.equal((await contextB.request.get(profileUrl)).status(), 404);
      await b.reload();
      await expect(listB.locator(".friend-identity strong")).toHaveText(owner.user.handle);
      const hiddenRank = a.waitForResponse(
        (r) => r.url() === `${api}/v1/me` && r.request().method() === "PATCH",
      );
      await a.getByRole("checkbox", { name: "Show me on ranks", exact: true }).uncheck();
      await checked(await hiddenRank);
      await rank(contextB.request, 1);
      await listB.getByRole("button", { name: "Remove friend", exact: true }).click();
      await expect(listB.getByRole("status")).toHaveText("Friend removed.");
      await expect(listB.locator("h2")).toBeFocused();
      await a.reload();
      for (const list of [listA, listB])
        await expect(list.getByText("No accepted friends yet.", { exact: true })).toBeVisible();
      for (const client of [contextA.request, contextB.request])
        assert.deepEqual((await checked(await client.get(`${api}/v1/me/friends`))).items, []);
      // A checked old page must not follow its handle to a replacement account.
      await checked(
        await contextA.request.patch(`${api}/v1/me`, { headers, data: { publicProfile: true } }),
      );
      await b.goto(profileUrl);
      await expect(
        b.getByRole("button", { name: "Send friend request", exact: true }),
      ).toBeEnabled();
      replacement = await account(host, "friend-replacement");
      await checked(
        await contextA.request.patch(`${api}/v1/me`, {
          headers,
          data: { handle: "friend-moved" },
        }),
      );
      await checked(
        await replacement.client.patch(`${api}/v1/me`, {
          data: { handle: owner.user.handle, publicProfile: true },
        }),
      );
      const rejected = b.waitForResponse(
        (r) => r.url() === `${api}/v1/me/friend-requests` && r.request().method() === "POST",
      );
      await b.getByRole("button", { name: "Send friend request", exact: true }).click();
      assert.equal((await rejected).status(), 404);
      await expect(b.locator(".friend-entry [role=alert]")).toBeVisible();
      await empty(replacement.client);
      await empty(contextB.request);
      await b
        .locator(".friend-entry")
        .getByRole("button", { name: "Try again", exact: true })
        .click();
      await expect(
        b.getByRole("button", { name: "Send friend request", exact: true }),
      ).toBeEnabled();
      // Relation retry alone never changes the checked profile ID. It must
      // continue to fail safely until a fresh profile access check occurs.
      await b.evaluate(() => window.dispatchEvent(new Event("online")));
      await expect(b.locator("#profile-initial")).toBeHidden();
      await expect(b.getByRole("button", { name: "Send friend request", exact: true })).toHaveCount(
        0,
      );
      // Sign-out removes all private friend rows and controls from this page.
      await a.getByRole("button", { name: "Sign out", exact: true }).click();
      await expect(listA).toHaveCount(0);
      await expect(a.getByRole("link", { name: "Friends", exact: true })).toHaveCount(0);
      assert.deepEqual(remote, []);
      for (const [who, context] of [
        ["sender", contextB],
        ["recipient", contextA],
      ])
        await context.tracing.stop({ path: path.join(output, `${name}-${who}-trace.zip`) });
      results.push({
        profile: name,
        pass: true,
        accounts: 2,
        replacementAccount: true,
        consent: "send, cancel, decline, accept",
        identity: "checked UUID and real reused-handle rejection",
        staleAccount: "delayed private response after sign-out",
        privacy: "public profile and rank opt-outs stay separate",
        errors: "failed POST then real retry",
        focus: true,
        touchTargets: true,
        themes: ["oxblood", "white-mask"],
        cleanup: true,
      });
      console.log(
        `${name}: two-account friend requests, consent, removal, privacy, ranks, focus and error retry pass.`,
      );
    } catch (error) {
      await Promise.allSettled([...heldRoutes].map((release) => release()));
      for (const [who, context] of [
        ["sender", contextB],
        ["recipient", contextA],
      ]) {
        const focus = await context
          ?.pages()[0]
          ?.evaluate(() => ({
            active: document.activeElement?.outerHTML,
            hasFocus: document.hasFocus(),
            visibility: document.visibilityState,
          }))
          .catch(() => null);
        await writeFile(
          path.join(output, `${name}-${who}-failed-focus.json`),
          JSON.stringify(focus ?? null, null, 2),
        );
        await context?.tracing
          .stop({ path: path.join(output, `${name}-${who}-failed-trace.zip`) })
          .catch(() => {});
        await context
          ?.pages()[0]
          ?.screenshot({ path: path.join(output, `${name}-${who}-failed.png`), fullPage: true })
          .catch(() => {});
      }
      throw error;
    } finally {
      await contextA?.close();
      await contextB?.close();
      await browser?.close();
      await owner?.client.dispose();
      await replacement?.client.dispose();
      await host.stop();
    }
  }
  assert.equal(
    createHash("sha256")
      .update(await readFile("apps/web/dist/index.html"))
      .digest("hex"),
    appHash,
  );
  await writeFile(
    path.join(output, "result.json"),
    JSON.stringify({ pass: true, appHash, results }, null, 2),
  );
} finally {
  front.stdin.end();
  assert.equal(await frontExited, 0);
}
