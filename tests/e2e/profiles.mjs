// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Standalone local service proof.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { createInterface } from "node:readline";
import AxeBuilder from "@axe-core/playwright";
import { chromium, devices, expect, firefox, request, webkit } from "@playwright/test";
import { testStorage } from "../../tools/e2e-origins.mjs";
import { answerAge } from "./support/age.mjs";
import { assertLocalApiBuild } from "./support/local-api-build.mjs";
import { motionDone } from "./support/motion-done.mjs";
import { fixedServiceHost, localServiceSite } from "./support/service-inputs.mjs";
import { openSignedInSettings } from "./support/settings.mjs";

const root = path.resolve(".");
const output = path.resolve(process.env.PROFILE_OUTPUT ?? ".local/profile-browser");
const site = localServiceSite(process.env.TEST_SITE_URL);
const api = "http://localhost:8081";
const manifest = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? ".local/api-test-pack/manifest.json",
);
await readFile(manifest);
await readFile("apps/web/dist/u.html");
await mkdir(output, { recursive: true });
const fileHash = async (file) =>
  createHash("sha256")
    .update(await readFile(file))
    .digest("hex");
async function appFiles(directory = "apps/web/dist") {
  const files = {};
  for (const entry of (await readdir(directory, { withFileTypes: true })).sort((a, b) =>
    a.name.localeCompare(b.name),
  )) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) Object.assign(files, await appFiles(file));
    else files[file] = await fileHash(file);
  }
  return files;
}
const fixedApp = await appFiles();
const apiBuild = await assertLocalApiBuild({
  dist: "apps/web/dist",
  manifest: ".local/bundle-sizes.json",
  api,
});
const remoteRequests = [];
async function localOnly(context) {
  await context.route(
    (url) => !["localhost", "127.0.0.1", "[::1]"].includes(url.hostname),
    (route) => {
      const url = new URL(route.request().url());
      remoteRequests.push(url.origin + url.pathname);
      return route.abort("blockedbyclient");
    },
  );
}
const profiles = [
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
].filter(([name]) => !process.env.PROFILE_PROFILE || name === process.env.PROFILE_PROFILE);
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
const checkpoint = {
  appFiles: fixedApp,
  apiBuild,
  host: { binary, sha256: await fileHash(binary) },
  manifest: { path: manifest, sha256: await fileHash(manifest) },
  marks:
    "Seeded historical rows test display, persistence and privacy. Real award triggers have separate HTTP and worker tests.",
};
await writeFile(path.join(output, "checkpoint.json"), JSON.stringify(checkpoint, null, 2));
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
        .find((letter) => letter.includes(email))
        ?.match(/Subject:.*?\b(\d{6})\b/)?.[1];
      return code?.length;
    })
    .toBe(6);
  return code;
}
async function owner(host, suffix) {
  const client = await request.newContext({ baseURL: api, extraHTTPHeaders: headers });
  const email = `report-owner-${suffix}-${randomUUID()}@example.test`;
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
  const user = (await verified.json()).user;
  assert.equal((await client.patch("/v1/me", { data: { publicProfile: true } })).status(), 200);
  let share;
  for (let attempt = 0; attempt < 15; attempt++) {
    const response = await client.post("/v1/shares", {
      data: { kind: "profile", userId: user.id, public: true },
    });
    if (response.status() === 503) {
      assert.equal(response.headers()["retry-after"], "2");
      await new Promise((resolve) => setTimeout(resolve, 2000));
      continue;
    }
    assert.equal(response.status(), 201, await response.text());
    share = await response.json();
    break;
  }
  assert.ok(share?.id);
  return { client, user, share, url: `${site}/s/${share.id}` };
}
async function emailFromReport(page, host, email) {
  await page.getByRole("button", { name: "Report profile", exact: true }).click();
  const report = page.getByRole("dialog", { name: "Report content", exact: true });
  await expect(report.getByRole("textbox")).toHaveCount(0);
  await report.getByRole("button", { name: "Sign in to report", exact: true }).click();
  const auth = page.getByRole("dialog", { name: "Sign in", exact: true });
  await auth.getByRole("textbox", { name: "Email", exact: true }).fill(email);
  await auth.getByRole("button", { name: "Send code", exact: true }).click();
  await auth.getByRole("textbox", { name: "Six-digit code" }).fill(await codeFor(host, email));
  await answerAge(page);
  await expect(auth).not.toBeVisible();
  return report;
}
const markLabels = [
  "Three stars across a world",
  "30-day Daily streak",
  "100 rated duel wins",
  "Daily top 1%",
];
async function checkMarks(page, marks) {
  const list = page.locator(".profile-marks");
  await expect(list.locator("li")).toHaveCount(4);
  await expect(list.locator("svg[aria-hidden=true]")).toHaveCount(4);
  for (const label of markLabels)
    await expect(list.getByText(label, { exact: true })).toBeVisible();
  for (const mark of marks) {
    const row = list.locator(`[data-mark="${mark.id}"]`);
    await expect(row.locator("time")).toHaveAttribute("datetime", mark.earnedAt);
    await expect(row.locator("time")).toHaveText(mark.earnedAt.slice(0, 10));
  }
  const safe = await list
    .locator("svg")
    .evaluateAll((nodes) =>
      nodes.every(
        (node) =>
          !node.querySelector("script,foreignObject,image,use") &&
          [...node.querySelectorAll("*")].every((child) =>
            [...child.attributes].every(
              (attr) => !attr.name.startsWith("on") && !attr.name.includes("href"),
            ),
          ),
      ),
    );
  assert.equal(safe, true, "Mark symbols must contain fixed local drawing data only.");
}
const heldRoutes = new Set();
function holdRequest(page, url, replacement) {
  let release,
    entered = false,
    failure;
  const active = new Set();
  const wait = new Promise((resolve) => {
    release = resolve;
  });
  const handler = async (route) => {
    entered = true;
    const handled = (async () => {
      await wait;
      if (replacement) await route.fulfill({ response: await route.fetch({ url: replacement }) });
      else await route.continue();
    })();
    active.add(handled);
    try {
      await handled;
    } catch (error) {
      failure = error;
    } finally {
      active.delete(handled);
    }
  };
  const finish = async () => {
    release();
    await Promise.allSettled(active);
    await page.unroute(url, handler);
    heldRoutes.delete(finish);
    if (failure && !page.isClosed()) throw failure;
  };
  heldRoutes.add(finish);
  return page.route(url, handler).then(() => ({
    entered: () => entered,
    release: finish,
  }));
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
    let browser, context, cacheContext, a;
    try {
      a = await owner(host, "profile");
      const verified = await a.client.post("/v1/runs", {
        data: await host.send({ type: "provenRun" }),
      });
      assert.equal(verified.status(), 201, await verified.text());
      assert.equal(
        (
          await a.client.patch("/v1/me", {
            data: { country: "AM" },
          })
        ).status(),
        200,
      );
      assert.equal(
        (await host.send({ type: "historicalMarks", user_id: a.user.id })).marksStored,
        4,
      );
      const profileUrl = `${site}/u/${a.user.handle}`;
      const profileApi = `${api}/v1/profiles/${a.user.handle}`;
      const publicData = await (await a.client.get(profileApi)).json();
      assert.equal(publicData.progression.stats.levelsPassed, 1);
      assert.equal(publicData.progression.marks.length, 4);
      for (const mark of publicData.progression.marks)
        assert.deepEqual(Object.keys(mark).sort(), ["earnedAt", "id"]);
      assert.ok(publicData.recentRuns.length >= 1);
      assert.ok(publicData.progression.concepts.some((value) => value.mastery >= 0.6));
      browser = await kind.launch();
      const nojs = await browser.newContext({ ...options, javaScriptEnabled: false });
      await localOnly(nojs);
      try {
        const page = await nojs.newPage();
        const response = await page.goto(profileUrl);
        assert.equal(response.status(), 200);
        assert.equal(response.headers()["cache-control"], "no-store");
        await expect(page.getByRole("heading", { name: a.user.handle, exact: true })).toBeVisible();
        for (const heading of ["Concept board", "Stats", "Recent runs", "Marks"])
          await expect(page.getByRole("heading", { name: heading, exact: true })).toBeVisible();
        await expect(page.locator(".profile-display")).toHaveText(a.user.displayName);
        await expect(page.locator(".profile-footprint")).toHaveCount(
          publicData.progression.concepts.length,
        );
        await expect(page.locator(".profile-runs li")).toHaveCount(publicData.recentRuns.length);
        await expect(page.getByText("Country: AM", { exact: true })).toBeVisible();
        await checkMarks(page, publicData.progression.marks);
        await expect(page.getByRole("button", { name: "Report profile", exact: true })).toHaveCount(
          0,
        );
        const structured = JSON.parse(
          await page.locator('script[type="application/ld+json"]').textContent(),
        );
        assert.equal(structured.mainEntity.identifier, a.user.id);
        assert.equal(structured.mainEntity.name, a.user.displayName);
        // The board shows the core concepts; each one keeps its sub-concepts in a closed
        // details that opens with JavaScript off too. A full board stays short on a phone.
        const groups = page.locator(".profile-concepts details.profile-group");
        await expect(page.locator(".profile-concepts details[open]")).toHaveCount(0);
        if ((await groups.count()) > 0) {
          const sub = groups.first().locator(".profile-subs > li").first();
          await expect(sub).toBeHidden();
          await groups.first().locator("summary").click();
          await expect(sub).toBeVisible();
          await groups.first().locator("summary").click();
          await expect(sub).toBeHidden();
        }
        if (options.isMobile)
          assert.ok(
            (await page.evaluate(() => document.documentElement.scrollHeight)) < 3000,
            "the phone profile page is under 3,000 CSS px",
          );
        // CSS scale keeps a long full-page shot under the 32,767 px screenshot limit.
        await page.screenshot({
          path: path.join(output, `${name}-no-js.png`),
          fullPage: true,
          scale: "css",
        });
      } finally {
        await nojs.close();
      }
      context = await browser.newContext({
        ...options,
        storageState: await a.client.storageState(),
        serviceWorkers: "block",
      });
      // LAND-08: the app asks /v1/me only when the signed-in marker exists.
      await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), a.user.id);
      await localOnly(context);
      await context.tracing.start({ screenshots: true, snapshots: true });
      const page = await context.newPage();
      const remote = [];
      context.on("request", (request) => {
        if (!["localhost", "127.0.0.1"].includes(new URL(request.url()).hostname))
          remote.push(request.url());
      });
      for (const theme of ["oxblood", "white-mask"]) {
        await openSignedInSettings(page, `${site}/settings`);
        const saved = page.waitForResponse(
          (response) =>
            response.url() === `${api}/v1/me` && response.request().method() === "PATCH",
        );
        await page
          .getByRole("button", {
            name: theme === "oxblood" ? "Night" : "Day",
            exact: true,
          })
          .click();
        assert.equal((await saved).status(), 200);
        await expect(page.locator(".settings-status")).toHaveText("Settings saved and synced.");
        await page.reload();
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        const profileLink = page.getByRole("link", { name: "Public profile", exact: true });
        await expect(profileLink).toHaveAttribute("href", `/u/${a.user.handle}`);
        assert.ok((await profileLink.boundingBox()).height >= 44);
        await profileLink.click();
        await expect(page).toHaveURL(profileUrl);
        await expect(
          page.getByRole("button", { name: "Share profile", exact: true }),
        ).toBeVisible();
        // RET-11: only the owner sees a number, in the slot of every concept, core and sub.
        await expect(
          page.getByText("Only you see the percentages.", { exact: true }),
        ).toBeVisible();
        await expect
          .poll(() =>
            page
              .locator("#profile-initial [data-percent]")
              .evaluateAll(
                (slots) => slots.filter((slot) => slot.textContent.endsWith("%")).length,
              ),
          )
          .toBe(publicData.progression.concepts.length);
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        await checkMarks(page, publicData.progression.marks);
        await page.reload();
        await checkMarks(page, publicData.progression.marks);
        await motionDone(page);
        assert.deepEqual(
          (
            await new AxeBuilder({ page })
              .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
              .analyze()
          ).violations,
          [],
        );
        assert.equal(
          await page.evaluate(() => document.documentElement.scrollWidth > innerWidth),
          false,
        );
        const targets = await page
          .locator(".profile-actions button,.profile-nav a")
          .evaluateAll((items) => items.map((item) => item.getBoundingClientRect().height));
        assert.ok(targets.every((height) => height >= 44));
        await page.screenshot({
          path: path.join(output, `${name}-${theme}.png`),
          fullPage: true,
          scale: "css",
        });
      }
      // The owner uses the real profile action, image and download paths.
      await page.getByRole("button", { name: "Share profile", exact: true }).click();
      const sheet = page.getByRole("dialog", { name: "Share your system", exact: true });
      const made = page.waitForResponse(
        (response) =>
          response.url() === `${api}/v1/shares` && response.request().method() === "POST",
      );
      await sheet.getByRole("button", { name: "Prepare share", exact: true }).click();
      const created = await (await made).json();
      assert.equal(created.payload.userId, a.user.id);
      assert.equal(new URL(created.ogUrl).pathname, `/u/${a.user.handle}/preview.png`);
      await expect(sheet.getByRole("button", { name: "Save image", exact: true })).toBeEnabled();
      // The card preview image; the sheet also has hidden icon svgs.
      await expect(sheet.getByRole("img").first()).toBeVisible();
      const download = page.waitForEvent("download");
      await sheet.getByRole("button", { name: "Save image", exact: true }).click();
      assert.equal((await download).suggestedFilename().endsWith(".png"), true);
      await expect(sheet.getByRole("status")).toHaveText("Image download started.");
      await sheet.getByRole("button", { name: "Close", exact: true }).click();
      await page.goto(created.url);
      await expect(
        page.getByRole("link", { name: `Public profile · ${a.user.handle}`, exact: true }),
      ).toHaveAttribute("href", `/u/${a.user.handle}`);
      await expect(
        page.getByRole("img", { name: "Public profile card", exact: true }),
      ).toBeVisible();
      // A guest must sign in. The pending target check cannot submit the reason.
      const guest = await browser.newContext({ ...options, serviceWorkers: "block" });
      await localOnly(guest);
      try {
        const reader = await guest.newPage();
        await reader.goto(profileUrl);
        await expect(
          reader.getByRole("button", { name: "Report profile", exact: true }),
        ).toBeVisible();
        const held = await holdRequest(reader, profileApi);
        const report = await emailFromReport(
          reader,
          host,
          `profile-reader-${randomUUID()}@example.test`,
        );
        await expect.poll(held.entered).toBe(true);
        await report
          .getByRole("textbox", { name: "What is wrong?", exact: true })
          .fill("Private profile report test reason.");
        await expect(
          report.getByRole("button", { name: "Send report", exact: true }),
        ).toBeDisabled();
        await held.release();
        await report.getByRole("button", { name: "Send report", exact: true }).click();
        await expect(
          reader.getByRole("dialog", { name: "Report received", exact: true }),
        ).toBeVisible();
        await host.send({ type: "tick" });
        const inspection = await host.send({ type: "inspect" });
        assert.equal(inspection.reports.length, 1);
        assert.equal(inspection.reports[0].subjectId, a.user.id);
        assert.equal(inspection.providerCalls, 0);
        assert.equal(
          (await (await reader.request.get(profileUrl)).text()).includes(
            "Private profile report test reason",
          ),
          false,
        );
      } finally {
        await guest.close();
      }
      await page.goto(profileUrl);
      await expect(page.getByRole("button", { name: "Share profile", exact: true })).toBeVisible();
      await context.setOffline(true);
      await page.evaluate(() => window.dispatchEvent(new Event("online")));
      await expect(page.locator(".profile-actions").getByRole("alert")).toContainText(
        "This profile is not public.",
      );
      await expect(page.locator("#profile-initial")).toBeHidden();
      await expect(page.getByRole("button", { name: "Share profile", exact: true })).toHaveCount(0);
      await context.setOffline(false);
      await page.evaluate(() => window.dispatchEvent(new Event("online")));
      await expect(page.locator("#profile-initial")).toBeVisible();
      // Old cached identity pages are removed at activation, and current reads stay network only.
      cacheContext = await browser.newContext({
        ...options,
        storageState: await a.client.storageState(),
        serviceWorkers: "allow",
      });
      await cacheContext.addInitScript(
        (id) => localStorage.setItem("cogore:signed-in", id),
        a.user.id,
      );
      await localOnly(cacheContext);
      const cachePage = await cacheContext.newPage();
      await cachePage.goto(`${site}/robots.txt`);
      await cachePage.evaluate(
        async ({ profileUrl, profileApi, image }) => {
          for (const registration of await navigator.serviceWorker.getRegistrations())
            await registration.unregister();
          const cache = await caches.open("cogore-old-profile");
          for (const url of [profileUrl, profileApi, image])
            await cache.put(url, new Response("Old private identity"));
          const registered = await navigator.serviceWorker.register("/sw.js");
          const worker = registered.installing ?? registered.waiting ?? registered.active;
          if (worker && worker.state !== "activated")
            await new Promise((resolve, reject) => {
              const timer = setTimeout(
                () => reject(Error("Profile service worker activation timed out")),
                30_000,
              );
              worker.addEventListener("statechange", () => {
                if (worker.state === "activated") {
                  clearTimeout(timer);
                  resolve();
                }
                if (worker.state === "redundant") {
                  clearTimeout(timer);
                  reject(Error("Profile service worker installation failed"));
                }
              });
            });
        },
        { profileUrl, profileApi, image: created.ogUrl },
      );
      await expect
        .poll(() =>
          cachePage.evaluate(
            async () => (await (await caches.open("cogore-old-profile")).keys()).length,
          ),
        )
        .toBe(0);
      await cachePage.goto(profileUrl);
      await expect
        .poll(() => cachePage.evaluate(() => !!navigator.serviceWorker.controller))
        .toBe(true);
      await expect(
        cachePage.getByRole("button", { name: "Share profile", exact: true }),
      ).toBeVisible();
      assert.deepEqual(
        await cachePage.evaluate(
          async ({ image, api }) => [
            (await fetch(image)).status,
            (await fetch(api, { credentials: "include" })).status,
          ],
          { image: created.ogUrl, api: profileApi },
        ),
        [200, 200],
      );
      assert.deepEqual(
        await cachePage.evaluate(async () => {
          const kept = [];
          for (const name of await caches.keys())
            for (const request of await (await caches.open(name)).keys()) {
              const path = new URL(request.url).pathname;
              if (/^\/u\//.test(path) || path.startsWith("/v1/profiles/")) kept.push(request.url);
            }
          return kept;
        }),
        [],
      );
      // Keep the public document controlled by the service worker open while
      // the owner changes the setting. The earlier tab has already gone offline.
      await expect(cachePage.locator("#profile-initial")).toBeVisible();
      const settings = await cacheContext.newPage();
      await openSignedInSettings(settings, `${site}/settings`);
      const optedOut = settings.waitForResponse(
        (response) => response.url() === `${api}/v1/me` && response.request().method() === "PATCH",
      );
      const privacy = settings.getByRole("checkbox", { name: "Public profile", exact: true });
      await expect(privacy).toBeChecked();
      await privacy.click();
      assert.equal((await optedOut).status(), 200);
      await expect(privacy).not.toBeChecked();
      await expect(settings.getByRole("link", { name: "Public profile", exact: true })).toHaveCount(
        0,
      );
      await settings.reload();
      await expect(
        settings.getByRole("checkbox", { name: "Public profile", exact: true }),
      ).not.toBeChecked();
      await expect(settings.getByRole("link", { name: "Public profile", exact: true })).toHaveCount(
        0,
      );
      await settings.close();
      await cachePage.bringToFront();
      const refreshed = cachePage.waitForResponse(
        (response) => response.url() === profileApi && response.request().method() === "GET",
      );
      await cachePage.evaluate(() => window.dispatchEvent(new Event("online")));
      assert.equal((await refreshed).status(), 404);
      await expect(cachePage.locator("#profile-initial")).toBeHidden();
      await expect(
        cachePage.getByRole("button", { name: "Share profile", exact: true }),
      ).toHaveCount(0);
      for (const url of [profileUrl, created.ogUrl, `${api}/v1/shares/${created.id}`]) {
        const response = await page.request.get(url);
        assert.equal(response.status(), 404);
        assert.equal(response.headers()["cache-control"], "no-store");
      }
      await cachePage.goto(`${site}/settings`);
      await cacheContext.setOffline(true);
      await cachePage.goto(profileUrl).catch(() => {});
      await expect(
        cachePage.getByRole("heading", { name: a.user.handle, exact: true }),
      ).toHaveCount(0);
      await cacheContext.setOffline(false);
      assert.deepEqual(remote, []);
      await context.tracing.stop({ path: path.join(output, `${name}-trace.zip`) });
      results.push({
        profile: name,
        pass: true,
        jsOff: true,
        populated: "real verified run",
        marks: "four seeded historical awards, JS-off, both themes and reload",
        report: "guest sign-in to private worker queue",
        privacy: "opt-out closes HTML, image and share",
        cache: "activation cleanup and offline exclusion",
        themes: ["oxblood", "white-mask"],
        cleanup: true,
      });
      console.log(
        `${name}: public profile, JS-off, run stats, share, report, privacy and cache pass.`,
      );
    } catch (error) {
      await Promise.allSettled([...heldRoutes].map((release) => release()));
      await context?.tracing
        .stop({ path: path.join(output, `${name}-failed-trace.zip`) })
        .catch(() => {});
      await context
        ?.pages()[0]
        ?.screenshot({
          path: path.join(output, `${name}-failed.png`),
          fullPage: true,
          scale: "css",
        })
        .catch(() => {});
      throw error;
    } finally {
      await cacheContext?.close();
      await context?.close();
      await browser?.close();
      await a?.client.dispose();
      await host.stop();
    }
  }
} finally {
  front.stdin.end();
  assert.equal(await frontExited, 0);
  assert.deepEqual(await appFiles(), fixedApp, "The full app build must stay fixed during proof.");
  assert.deepEqual(remoteRequests, [], "The local proof must make no remote request.");
}
await writeFile(
  path.join(output, "result.json"),
  JSON.stringify({ pass: true, checkpoint: "checkpoint.json", results }, null, 2),
);
