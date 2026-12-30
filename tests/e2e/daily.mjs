// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Standalone local service proof.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, realpath, writeFile } from "node:fs/promises";
import path from "node:path";
import { createInterface } from "node:readline";
import AxeBuilder from "@axe-core/playwright";
import { chromium, devices, expect, firefox, webkit } from "@playwright/test";
import { testStorage } from "../../tools/e2e-origins.mjs";
import { answerAge } from "./support/age.mjs";
import { assertLocalApiBuild } from "./support/local-api-build.mjs";
import { motionDone } from "./support/motion-done.mjs";
import { localServiceSite } from "./support/service-inputs.mjs";
import { openSignedInSettings } from "./support/settings.mjs";

const root = path.resolve(".");
const output = path.resolve(process.env.DAILY_OUTPUT ?? ".local/daily-browser");
const site = localServiceSite(process.env.TEST_SITE_URL);
const api = "http://localhost:8081";
const manifest = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? "apps/web/public/packs/manifest.json",
);
await readFile(manifest);
await readFile("apps/web/dist/daily.html");
await mkdir(output, { recursive: true });
/** The Daily result line: "First ranked pass" and the star pads of the ranked run. */
const rankedLine = (page) =>
  page.locator("[data-daily-result] p[role='status']", { hasText: /^First ranked pass/ });
const fileHash = async (file) =>
  createHash("sha256")
    .update(await readFile(file))
    .digest("hex");
const appSha256 = await fileHash("apps/web/dist/index.html");
const apiBuild = await assertLocalApiBuild({
  dist: "apps/web/dist",
  manifest: ".local/bundle-sizes.json",
  api,
});
const profiles = [
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
].filter(([name]) => !process.env.DAILY_PROFILE || name === process.env.DAILY_PROFILE);
assert.ok(profiles.length, "Select a known browser profile.");
async function command(file, args, env = process.env) {
  const child = spawn(file, args, { cwd: root, env, stdio: "inherit" });
  const code = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", resolve);
  });
  assert.equal(code, 0, `${file} must pass`);
}
let binary;
if (process.env.DAILY_HOST_BINARY) {
  binary = await realpath(process.env.DAILY_HOST_BINARY);
  assert.ok(
    binary.startsWith((await realpath(".local")) + path.sep),
    "A saved Daily host must stay in .local.",
  );
  assert.match(
    process.env.DAILY_HOST_SHA256 ?? "",
    /^[0-9a-f]{64}$/,
    "A saved Daily host needs its exact hash.",
  );
  assert.equal(await fileHash(binary), process.env.DAILY_HOST_SHA256);
} else {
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
      "daily_e2e",
    ],
    { ...process.env, CARGO_BUILD_JOBS: "4" },
  );
  binary = path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "debug/examples/daily_e2e");
}
await command(process.execPath, ["tools/e2e-storage.mjs"]);
await writeFile(
  path.join(output, "checkpoint.json"),
  JSON.stringify(
    {
      appSha256,
      apiBuild,
      host: { binary, sha256: await fileHash(binary) },
      manifest: { path: manifest, sha256: await fileHash(manifest) },
      source: Object.fromEntries(
        await Promise.all(
          [
            "crates/api/src/handlers/runs.rs",
            "crates/api/examples/daily_e2e.rs",
            "crates/api/tests/support/daily_rewards.rs",
            "tests/e2e/daily.mjs",
            "Cargo.lock",
          ].map(async (file) => [file, await fileHash(file)]),
        ),
      ),
      rewardProof:
        "Only prior streak and balance are fixture state. Real UI submissions earn current Daily XP.",
    },
    null,
    2,
  ),
);
async function startHost(fault) {
  const child = spawn(binary, [], {
    cwd: root,
    env: {
      ...process.env,
      ...testStorage(process.env),
      TEST_SITE_URL: site,
      TEST_API_URL: api,
      TEST_CONTENT_MANIFEST: manifest,
      WEB_DIST_PATH: path.resolve("apps/web/dist"),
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
      pending?.reject(Error(`Daily host exited (${code}).`));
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
      next?.reject(Error("The daily host returned invalid JSON."));
    }
  });
  function next() {
    if (queue.length) return Promise.resolve(queue.shift());
    if (ended) return Promise.reject(Error("The daily host stopped."));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => {
          pending = undefined;
          reject(Error("The daily host timed out."));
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
    assert.match(ready.database, /^cogore_daily_e2e_[0-9a-f]{32}$/);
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
let front, frontExited;
function startFront() {
  assert.equal(front, undefined);
  front = spawn(process.execPath, ["tests/e2e/support/reminder-frontdoor.mjs"], {
    cwd: root,
    env: { ...process.env, TEST_SHARE_PORT: new URL(site).port, TEST_API_URL: api },
    stdio: ["pipe", "inherit", "inherit"],
  });
  frontExited = new Promise((resolve) => front.once("exit", resolve));
}
async function stopFront() {
  if (!front) return;
  front.stdin.end();
  assert.equal(await frontExited, 0);
  front = undefined;
}
startFront();
const results = [];
const startupCleanup = { timeout: false, invalidJson: false };
// A passing live check records nothing until the player starts a scored run.
async function submit(page, pass) {
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expectReport(page, pass);
}
async function expectReport(page, pass) {
  await expect(page.locator(".play-report h2")).toContainText(pass ? "Passed" : "Failed", {
    timeout: 30_000,
  });
}
async function closeReport(page) {
  // A pointer press ends the entrance animation. The button must be in its final position.
  await motionDone(page);
  await page.getByRole("button", { name: "Close report", exact: true }).click();
  await expect(page.locator(".play-report")).toBeHidden();
}
async function back(page) {
  await closeReport(page);
  await page.getByRole("button", { name: "Back to Daily", exact: true }).click();
  await expect(page.locator(".daily-intro")).toBeVisible();
}
async function play(page) {
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible({
    timeout: 30_000,
  });
}
async function solve(page) {
  // On phones a closed report selects the part that broke first, and its settings take
  // the place of the parts tray. Close the settings to show the tray again.
  const tile = page.locator(".tray-part", { hasText: "Redis cache" });
  const settings = page.getByRole("button", { name: "Close settings", exact: true });
  if (!(await tile.isVisible()) && (await settings.isVisible())) await settings.click();
  await tile.click();
  await expect(page.getByText("All goals met. Press Run.", { exact: true })).toBeVisible({
    timeout: 30_000,
  });
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expectReport(page, true);
}
/** A play action: in the bar on wide screens, in the More actions menu on phones. */
async function playAction(page, name) {
  const direct = page.locator(".game-top, .play-bar").getByRole("button", { name, exact: true });
  if (await direct.isVisible()) return direct.click();
  await page.getByRole("button", { name: "More actions", exact: true }).click();
  await page.getByRole("menu").getByRole("menuitem", { name, exact: true }).click();
}
async function signIn(page, host, hasProgress) {
  const email = `daily-${randomUUID()}@example.test`;
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await sheet.getByRole("textbox", { name: "Email", exact: true }).fill(email);
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  let code;
  await expect
    .poll(async () => {
      code = (await host.send({ type: "inspect" })).letters
        .find((letter) => letter.includes(email))
        ?.match(/Subject:.*?\b(\d{6})\b/)?.[1];
      return code?.length;
    })
    .toBe(6);
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill(code);
  await answerAge(page);
  if (hasProgress) {
    const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
    await choice.getByRole("button", { name: "Keep this device only", exact: true }).click();
    await expect(choice).not.toBeVisible();
  } else await expect(sheet).not.toBeVisible();
}
async function account(context) {
  const response = await context.request.get(`${api}/v1/me`);
  assert.equal(response.status(), 200);
  return response.json();
}
async function noPrivateCache(page) {
  return page.evaluate(async () => {
    const found = [];
    for (const name of await caches.keys()) {
      for (const request of await (await caches.open(name)).keys()) {
        if (/\/v1\/(daily(?:\/|$)|me\/daily\/|leaderboards\/)/.test(new URL(request.url).pathname))
          found.push(`${name}:${request.url}`);
      }
    }
    return found;
  });
}
try {
  await expect
    .poll(async () => {
      try {
        return (await fetch(`${site}/settings/`)).status;
      } catch {
        return 0;
      }
    })
    .toBe(200);
  await assert.rejects(startHost("timeout"), /timed out/);
  startupCleanup.timeout = true;
  await assert.rejects(startHost("invalid-json"), /invalid JSON/);
  startupCleanup.invalidJson = true;
  for (const [name, kind, options] of profiles) {
    const host = await startHost();
    let browser, context, page, queuedContext, queuedPage, releaseQueued;
    const reportChecks = [],
      matchedReports = [],
      reportErrors = [];
    function checkReports(target) {
      target.on("response", (response) => {
        const request = response.request();
        if (request.url() !== `${api}/v1/runs` || request.method() !== "POST") return;
        const sent = request.postDataJSON();
        if (!sent.clientReport?.pass) return;
        reportChecks.push(
          (async () => {
            assert.equal(response.status(), 201);
            const accepted = await response.json();
            assert.equal(accepted.verified, true);
            assert.deepEqual(
              accepted.report,
              sent.clientReport,
              "The fixed browser report must equal the current native report for the actual published Daily.",
            );
            matchedReports.push({
              levelRef: sent.levelRef,
              mode: sent.mode,
              runId: accepted.id,
              reportSha256: createHash("sha256")
                .update(JSON.stringify(accepted.report))
                .digest("hex"),
            });
          })().catch((error) => {
            reportErrors.push(String(error));
          }),
        );
      });
    }
    try {
      browser = await kind.launch();
      context = await browser.newContext(options);
      checkReports(context);
      await context.tracing.start({ screenshots: true, snapshots: true });
      page = await context.newPage();
      const remote = [];
      page.on("request", (request) => {
        if (!["localhost", "127.0.0.1"].includes(new URL(request.url()).hostname))
          remote.push(request.url());
      });
      const initial = await host.send({ type: "inspect" });
      const day = initial.days.at(-1).n;
      assert.equal(initial.days.length, 36);
      const html = await context.request.get(`${site}/daily`);
      assert.equal(html.status(), 200);
      assert.equal(html.headers()["cache-control"], "no-store");
      const source = await html.text();
      for (const text of [
        'rel="canonical"',
        'property="og:image"',
        'name="robots"',
        'id="cogore-daily"',
      ])
        assert.ok(source.includes(text));
      for (const text of ['"serverTime"', "referenceBoard", "translationProofs", "cache.redis"])
        assert.ok(!source.includes(text), text);
      const plain = await browser.newContext({ ...options, javaScriptEnabled: false });
      const plainPage = await plain.newPage();
      await plainPage.goto(`${site}/daily/${day}`);
      await expect(plainPage.getByRole("heading", { level: 1 })).toBeVisible();
      await expect(plainPage.getByRole("img")).toBeVisible();
      await plain.close();
      // Keep the seed document alive until activation. WebKit's ephemeral test
      // cache is otherwise lost when its last pre-worker document navigates.
      const cacheSeed = await context.newPage();
      const seedUrl = `${site}/__test/daily-cache-seed`;
      await cacheSeed.route(seedUrl, (route) =>
        route.fulfill({
          status: 200,
          contentType: "text/html",
          body: "<!doctype html><title>Cache setup</title>",
        }),
      );
      await cacheSeed.goto(seedUrl);
      await cacheSeed.unroute(seedUrl);
      await cacheSeed.evaluate(async (api) => {
        const cache = await caches.open("cogore-public-api");
        for (const path of [
          "/v1/daily/today",
          "/v1/me/daily/1",
          "/v1/leaderboards/daily:1",
          "/v1/levels/signal-01/histogram",
        ]) {
          await cache.put(`${api}${path}`, new Response(JSON.stringify({ legacy: true })));
        }
        const keys = await cache.keys();
        if (keys.length !== 4) throw Error("The cache setup must contain four entries.");
      }, api);
      await page.goto(`${site}/daily`);
      await expect(page.locator(".daily-intro h1")).toHaveText("Harbor listings", {
        timeout: 30_000,
      });
      await expect(page).toHaveURL(`${site}/daily/${day}`);
      // The countdown to the next UTC board ("Next board in 00:00:15").
      await expect(page.locator(".daily-countdown")).toHaveText(/Next board in \d{2}:\d{2}:\d{2}/);
      await page.evaluate(async () => {
        await navigator.serviceWorker.ready;
      });
      await expect.poll(() => page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true);
      // The worker removes legacy private entries while it activates; wait for that end state.
      await expect.poll(() => noPrivateCache(page)).toEqual([]);
      assert.ok(
        await page.evaluate(
          async (api) =>
            !!(await (
              await caches.open("cogore-public-api")
            ).match(`${api}/v1/levels/signal-01/histogram`)),
          api,
        ),
        "Activation keeps unrelated histogram entries.",
      );
      await cacheSeed.close();

      await expect(
        page.getByRole("navigation", { name: "Past boards" }).getByRole("link"),
      ).toHaveCount(31);
      await page.getByRole("button", { name: "More days", exact: true }).click();
      await expect(
        page.getByRole("navigation", { name: "Past boards" }).getByRole("link"),
      ).toHaveCount(36);
      await expect(
        page.getByText("No one has ranked yet. Be the first.", { exact: true }),
      ).toBeVisible();
      await expect(page.locator(".daily-filters")).toHaveCount(0);
      for (const theme of ["oxblood", "white-mask"]) {
        await page.emulateMedia({ colorScheme: theme === "oxblood" ? "dark" : "light" });
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        await expect
          .poll(() =>
            page.evaluate(() =>
              getComputedStyle(document.documentElement).getPropertyValue("--mask").trim(),
            ),
          )
          .toBe(theme === "oxblood" ? "#050505" : "#fafafa");
        await motionDone(page);
        assert.deepEqual(
          (await new AxeBuilder({ page }).include(".daily-page").analyze()).violations,
          [],
        );
        const bounds = await page.locator(".daily-page button,.daily-page a").evaluateAll((items) =>
          items
            .filter((item) => item.getBoundingClientRect().width)
            .map((item) => ({
              text: item.textContent,
              height: item.getBoundingClientRect().height,
            })),
        );
        assert.ok(
          bounds.every((item) => item.height >= 43.9),
          JSON.stringify(bounds),
        );
        assert.ok(
          await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1),
        );
        await page.screenshot({ path: path.join(output, `${name}-${theme}.png`), fullPage: true });
      }
      console.log(`${name}: metadata, archive, empty ranks and both theme checks passed.`);
      await play(page);
      await submit(page, false);
      await closeReport(page);
      await solve(page);
      await page.getByRole("button", { name: "Share", exact: true }).click();
      const shareSheet = page.getByRole("dialog", { name: "Share your system", exact: true });
      await shareSheet.getByRole("button", { name: "Prepare share", exact: true }).click();
      for (let attempt = 0; attempt < 8; attempt++) {
        await expect
          .poll(
            async () =>
              (await shareSheet.getByRole("textbox", { name: "Share link", exact: true }).count()) >
                0 ||
              (await shareSheet.getByRole("button", { name: "Retry share", exact: true }).count()) >
                0,
            { timeout: 20_000 },
          )
          .toBe(true);
        if (await shareSheet.getByRole("textbox", { name: "Share link", exact: true }).count())
          break;
        await page.waitForTimeout(2100);
        await shareSheet.getByRole("button", { name: "Retry share", exact: true }).click();
      }
      const shareUrl = await shareSheet
        .getByRole("textbox", { name: "Share link", exact: true })
        .inputValue();
      const shareId = new URL(shareUrl).pathname.split("/").at(-1);
      await expect(
        shareSheet.getByRole("textbox", { name: "Share text", exact: true }),
      ).toHaveValue(/^Cogore Daily, [A-Z][a-z]{2} \d+, \d{4} · passed/);
      const closedShare = await (await context.request.get(`${api}/v1/shares/${shareId}`)).json();
      assert.equal(closedShare.payload.dailyNumber, day);
      assert.equal(closedShare.result.pass, true);
      assert.equal(closedShare.payload.designAccess, "daily_open");
      assert.equal(closedShare.payload.snapshot, null);
      assert.equal(closedShare.payload.report, null);
      await shareSheet.getByRole("button", { name: "Close", exact: true }).click();
      await back(page);
      await expect(
        page
          .getByRole("status")
          .filter({ hasText: "Saved on this device. This result is not ranked." }),
      ).toBeVisible();
      await expect(
        page.locator('.daily-archive [aria-current="page"]').getByRole("img"),
      ).toHaveAttribute("aria-label", /^[1-3] of 3 stars$/);
      assert.equal((await host.send({ type: "inspect" })).runs.length, 0);
      console.log(`${name}: guest simulation and private Daily share checks passed.`);
      await signIn(page, host, true);
      assert.equal((await host.send({ type: "inspect" })).runs.length, 0);
      const initialAccount = await account(context);
      assert.equal(initialAccount.xp, 0);
      // Accounts start private. This player opts in to ranks, so the board shows its row.
      const optIn = await context.request.patch(`${api}/v1/me`, {
        headers: { Origin: site, "X-Cogore-CSRF": "1" },
        data: { showOnLeaderboards: true },
      });
      assert.equal(optIn.status(), 200);
      await play(page);
      // Start over removes the cache; a scored run on purpose then fails.
      await playAction(page, "Start over");
      await submit(page, false);
      await expect.poll(async () => (await host.send({ type: "inspect" })).runs.length).toBe(1);
      const failedRun = (await host.send({ type: "inspect" })).runs[0];
      assert.equal(failedRun.mode, "practice");
      assert.equal(failedRun.verified, true);
      assert.equal(failedRun.pass, false);
      assert.equal(failedRun.levelRef, `daily:${day}`);
      assert.equal((await host.send({ type: "inspect" })).ranked, 0);
      assert.equal((await account(context)).xp, initialAccount.xp);
      await closeReport(page);
      // Undo brings the cache back; Run records the passing run.
      await page.getByRole("button", { name: "Undo", exact: true }).click();
      await expect(page.getByText("All goals met. Press Run.", { exact: true })).toBeVisible({
        timeout: 30_000,
      });
      await page.getByRole("button", { name: "Run", exact: true }).click();
      await expectReport(page, true);
      await expect.poll(async () => (await host.send({ type: "inspect" })).ranked).toBe(1);
      await expect.poll(async () => (await account(context)).xp).toBe(initialAccount.xp + 100);
      await closeReport(page);
      await submit(page, true);
      await expect.poll(async () => (await host.send({ type: "inspect" })).runs.length).toBe(3);
      const checked = await host.send({ type: "inspect" });
      assert.deepEqual(checked.runs.map((run) => run.mode).sort(), [
        "daily",
        "practice",
        "practice",
      ]);
      assert.equal(checked.runs.filter((run) => run.pass).length, 2);
      assert.deepEqual(
        checked.runs.filter((run) => !run.pass),
        [failedRun],
      );
      assert.ok(checked.runs.every((run) => run.verified && run.levelRef === `daily:${day}`));
      assert.equal((await account(context)).xp, initialAccount.xp + 100);
      await back(page);
      await page.reload();
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      assert.equal((await account(context)).xp, initialAccount.xp + 100);
      await expect(rankedLine(page)).toBeVisible();
      await expect(page.locator(".daily-run-label", { hasText: /^Best practice$/ })).toBeVisible();
      await expect(page.locator('tr[data-current="true"]')).toHaveCount(1);
      const rankedPage = await (
        await context.request.get(`${api}/v1/leaderboards/daily:${day}`)
      ).json();
      assert.equal(rankedPage.items.length, 1);
      assert.equal(rankedPage.me.userId, rankedPage.items[0].userId);
      assert.equal(
        rankedPage.items[0].highlightEligible,
        false,
        "A new account is visible but cannot receive a top-ten highlight.",
      );
      const formContext = await browser.newContext({
        ...options,
        storageState: await context.storageState(),
        serviceWorkers: "block",
      });
      await formContext.tracing.start({ screenshots: true, snapshots: true });
      const formPage = await formContext.newPage();
      try {
        await openSignedInSettings(formPage, `${site}/settings`);
        const formCountry = formPage.getByRole("textbox", {
          name: "Country code (optional)",
          exact: true,
        });
        await formCountry.fill("fr");
        let rejectCountry = true;
        await formPage.route(`${api}/v1/me`, async (route) => {
          if (
            rejectCountry &&
            route.request().method() === "PATCH" &&
            route.request().postDataJSON()?.country
          ) {
            rejectCountry = false;
            await route.fulfill({
              status: 503,
              contentType: "application/problem+json",
              headers: {
                "Access-Control-Allow-Origin": site,
                "Access-Control-Allow-Credentials": "true",
              },
              body: JSON.stringify({ detail: "Local test save failure." }),
            });
          } else await route.continue();
        });
        await formPage.getByRole("button", { name: "Save country", exact: true }).click();
        await expect(
          formPage.getByRole("alert").filter({ hasText: "Local test save failure." }),
        ).toBeVisible();
        const beforeCountry = await context.request.get(`${api}/v1/me`);
        assert.equal((await beforeCountry.json()).country, null);
        await formPage.getByRole("button", { name: "Save country", exact: true }).click();
        await expect(
          formPage.getByRole("status").filter({ hasText: "Country saved." }),
        ).toBeVisible();
        await formPage.unroute(`${api}/v1/me`);
        await formPage.reload();
        await expect(formCountry).toHaveValue("FR");
        assert.ok((await formCountry.boundingBox()).height >= 43.9);
        await formContext.tracing.stop({ path: path.join(output, `${name}-country-trace.zip`) });
      } catch (error) {
        await formPage
          .screenshot({ path: path.join(output, `${name}-country-failure.png`), fullPage: true })
          .catch(() => {});
        await formContext.tracing
          .stop({ path: path.join(output, `${name}-country-failure.zip`) })
          .catch(() => {});
        throw error;
      } finally {
        await formContext.close();
      }
      await openSignedInSettings(page, `${site}/settings`);
      const country = page.getByRole("textbox", { name: "Country code (optional)", exact: true });
      await expect(country).toHaveValue("FR");
      const ranks = page.getByRole("checkbox", { name: "Show me on ranks", exact: true });
      await expect(ranks).toBeChecked();
      await ranks.click();
      await expect(ranks).not.toBeChecked();
      await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
        "Privacy saved.",
      );
      await page.goto(`${site}/daily/${day}`);
      await expect(rankedLine(page)).toBeVisible();
      await expect(page.locator('tr[data-current="true"]')).toHaveCount(0);
      await openSignedInSettings(page, `${site}/settings`);
      await expect(ranks).not.toBeChecked();
      await ranks.click();
      await expect(ranks).toBeChecked();
      await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
        "Privacy saved.",
      );
      await page.goto(`${site}/daily/${day}`);
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      await page.getByRole("button", { name: "My country", exact: true }).click();
      await expect(page.locator('tr[data-current="true"]')).toHaveCount(1);
      await page.getByRole("button", { name: "Friends", exact: true }).click();
      await expect(page.locator('tr[data-current="true"]')).toHaveCount(1);
      await page.getByRole("button", { name: "Global", exact: true }).click();
      await openSignedInSettings(page, `${site}/settings`);
      await country.fill("");
      await page.getByRole("button", { name: "Save country", exact: true }).click();
      await expect(page.getByRole("status").filter({ hasText: "Country saved." })).toBeVisible();
      assert.equal((await (await context.request.get(`${api}/v1/me`)).json()).country, null);
      await page.reload();
      // The empty country field can appear before the reloaded account finishes loading.
      await expect(ranks).toBeChecked();
      await expect(page.locator("#notifications fieldset")).toHaveAttribute("aria-busy", "false");
      await expect(country).toHaveValue("");
      await page.goto(`${site}/daily/${day}`);
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      assert.deepEqual(await noPrivateCache(page), []);
      const stranger = await browser.newContext(options);
      try {
        const strangerPage = await stranger.newPage();
        await strangerPage.goto(`${site}/daily/${day}`);
        await expect(strangerPage.locator(".daily-intro h1")).toBeVisible();
        // The leaderboard shows its filters after the first public ranked pass.
        await expect(strangerPage.locator(".daily-table tbody tr")).toHaveCount(1);
        await strangerPage.getByRole("button", { name: "Friends", exact: true }).click();
        await expect(
          strangerPage.getByText("Sign in to see friends.", { exact: true }),
        ).toBeVisible();
        await strangerPage.getByRole("button", { name: "My country", exact: true }).click();
        await expect(
          strangerPage.getByText("Add a country in Settings to use this filter.", { exact: true }),
        ).toBeVisible();
        await strangerPage.getByRole("button", { name: "Global", exact: true }).click();
        await expect(strangerPage.locator(".daily-table tbody tr")).toHaveCount(1);
        const denied = await stranger.request.get(`${api}/v1/me/daily/${day}`);
        assert.equal(denied.status(), 401);
        await signIn(strangerPage, host, false);
        const own = await stranger.request.get(`${api}/v1/me/daily/${day}`);
        assert.equal(own.headers()["cache-control"], "private, no-store");
        const empty = await own.json();
        assert.equal(empty.ranked, null);
        assert.equal(empty.bestPractice, null);
        await expect(rankedLine(strangerPage)).toHaveCount(0);
        assert.deepEqual(await noPrivateCache(strangerPage), []);
      } finally {
        await stranger.close();
      }
      console.log(`${name}: account ranks, country, privacy and cache checks passed.`);
      queuedContext = await browser.newContext({ ...options, serviceWorkers: "block" });
      checkReports(queuedContext);
      queuedPage = await queuedContext.newPage();
      await queuedContext.tracing.start({ screenshots: true, snapshots: true });
      await queuedPage.goto(`${site}/daily`);
      await expect(queuedPage.locator(".daily-intro h1")).toBeVisible();
      await signIn(queuedPage, host, false);
      assert.equal((await account(queuedContext)).xp, 0);
      await play(queuedPage);
      let queuedRequest = false;
      const releaseRequest = new Promise((resolve) => {
        releaseQueued = resolve;
      });
      await queuedContext.route(`${api}/v1/runs`, async (route) => {
        queuedRequest = true;
        await releaseRequest;
        await route.continue();
      });
      // The cache makes the first passing run, and the live check records it at once.
      const submitting = solve(queuedPage).then(
        () => null,
        (error) => error,
      );
      await expect.poll(() => queuedRequest, { timeout: 30_000 }).toBe(true);
      // The browser made this account's first passing upload before midnight.
      // Hold only its transport. Release it after the real UTC close.
      // Keep one already open page at the exact server time. Advancing its clock
      // proves rollover without navigation, focus, reload, or an online event.
      // Playwright clocks belong to a context. Keep this clock separate so it
      // cannot pause React timers in the later offline simulation check.
      const rolloverContext = await browser.newContext(options);
      const rollover = await rolloverContext.newPage();
      await rollover.clock.install({ time: new Date("2026-10-03T23:59:40Z") });
      await rollover.clock.pauseAt(new Date("2026-10-03T23:59:40Z"));
      await rollover.goto(`${site}/daily`);
      await expect(rollover.locator(".daily-intro h1")).toBeVisible();
      await expect(rollover).toHaveURL(`${site}/daily/${day}`);
      // Midnight runs the real queued reserve publication with the test clock at 00:00:01.
      await host.send({ type: "advance", seconds: 21 });
      await host.send({ type: "schedule" });
      let next;
      for (let tick = 0; tick < 100; tick++) {
        const worked = await host.send({ type: "tick" });
        const today = await context.request.get(`${api}/v1/daily/today`);
        if (today.ok()) {
          next = await today.json();
          if (next.n === day + 1) break;
        }
        assert.equal(
          worked.worked,
          true,
          "The queued reserve must publish before the worker is idle.",
        );
      }
      assert.ok(next, "The bounded worker ticks must publish the new day.");
      assert.equal(next.n, day + 1);
      assert.ok(next.serverTime.endsWith("00:00:01Z"));
      const queuedUpload = queuedPage.waitForResponse(
        (response) => response.url() === `${api}/v1/runs` && response.request().method() === "POST",
      );
      releaseQueued();
      releaseQueued = undefined;
      const lateResult = await (await queuedUpload).json();
      assert.equal(await submitting, null);
      assert.equal(lateResult.verified, true);
      assert.equal(lateResult.report.pass, true);
      assert.equal(lateResult.rank, null);
      assert.equal((await account(queuedContext)).xp, 0);
      await back(queuedPage);
      await queuedPage.reload();
      assert.equal((await account(queuedContext)).xp, 0);
      await queuedContext.tracing.stop({
        path: path.join(output, `${name}-queued-midnight-trace.zip`),
      });
      await queuedContext.close();
      queuedContext = undefined;
      queuedPage = undefined;
      await rollover.clock.runFor(21_000);
      await expect(rollover).toHaveURL(`${site}/daily/${day + 1}`);
      await expect(rollover.locator(".daily-intro h1")).toBeVisible();
      await rolloverContext.close();
      console.log(`${name}: real midnight publication and open-page rollover passed.`);
      const openedShare = await (await fetch(`${api}/v1/shares/${shareId}`)).json();
      assert.equal(openedShare.payload.designAccess, "available");
      assert.ok(openedShare.payload.snapshot.parts.some((part) => part.type === "cache.redis"));
      await page.goto(`${site}/daily/${day}`);
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      await play(page);
      await submit(page, true);
      await expect.poll(async () => (await host.send({ type: "inspect" })).runs.length).toBe(5);
      const afterClose = await host.send({ type: "inspect" });
      assert.equal(afterClose.ranked, 1);
      assert.deepEqual(afterClose.runs.map((run) => run.mode).sort(), [
        "daily",
        "practice",
        "practice",
        "practice",
        "practice",
      ]);
      assert.ok(afterClose.runs.every((run) => run.verified));
      assert.equal(afterClose.runs.filter((run) => run.pass).length, 4);
      assert.deepEqual(
        afterClose.runs.filter((run) => !run.pass),
        [failedRun],
      );
      assert.equal((await account(context)).xp, initialAccount.xp + 100);
      await back(page);
      await page.goto(`${site}/daily`);
      await expect(page).toHaveURL(`${site}/daily/${day + 1}`);
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      await play(page);
      await submit(page, false); // A prior day's saved solution cannot replace this given board.
      await back(page);
      await page.evaluate(async () => {
        await navigator.serviceWorker.ready;
      });
      await expect.poll(() => page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true);
      await page.reload();
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      if (name === "mobile-webkit") {
        // Playwright #42775 blocks service-worker replies under WebKit offline
        // emulation. Stop the real local origins, as the existing PWA tests do.
        await stopFront();
        assert.deepEqual(await host.send({ type: "http", enabled: false }), { httpEnabled: false });
        await assert.rejects(fetch(site));
        await assert.rejects(fetch(`${api}/health`));
      } else await context.setOffline(true);
      await page.evaluate(() => window.dispatchEvent(new Event("offline")));
      await expect(
        page.getByText("Saved board. Connect to refresh the day and rankings.", { exact: true }),
      ).toBeVisible();
      await expect(page.locator(".daily-countdown")).toHaveCount(0);
      const offlineResponse = await page.reload();
      assert.equal(offlineResponse.fromServiceWorker(), true);
      await expect(page.locator(".daily-intro h1")).toBeVisible({ timeout: 20_000 });
      await expect(page.locator(".daily-countdown")).toHaveCount(0);
      await expect
        .poll(() =>
          page
            .locator(".daily-preview")
            .evaluate((image) => image.complete && image.naturalWidth > 0),
        )
        .toBe(true);
      await play(page);
      await submit(page, false);
      await back(page);
      await expect(page.locator(".daily-countdown")).toHaveCount(0);
      if (name === "mobile-webkit") {
        assert.deepEqual(await host.send({ type: "http", enabled: true }), { httpEnabled: true });
        startFront();
        await expect
          .poll(async () => {
            try {
              return (await fetch(`${site}/settings`)).status;
            } catch {
              return 0;
            }
          })
          .toBe(200);
      } else await context.setOffline(false);
      await page.evaluate(() => window.dispatchEvent(new Event("online")));
      await expect(page.locator(".daily-countdown")).toBeVisible();
      assert.deepEqual(await noPrivateCache(page), []);
      const fr = await context.request.get(`${site}/fr/daily/${day + 1}`);
      assert.equal(fr.status(), 200);
      assert.ok((await fr.text()).includes('lang="fr"'));
      await page.goto(`${site}/fr/daily/${day + 1}`);
      await expect(page.locator(".daily-intro h1")).toBeVisible();
      await expect(page.getByRole("button", { name: "Jouer", exact: true })).toBeVisible();
      await expect(page.locator("html")).toHaveAttribute("lang", "fr");
      await expect
        .poll(() =>
          page
            .locator(".daily-preview")
            .evaluate((image) => image.complete && image.naturalWidth > 0),
        )
        .toBe(true);
      await host.send({ type: "removeProof", n: day + 1, locale: "fr" });
      assert.equal((await context.request.get(`${site}/fr/daily/${day + 1}`)).status(), 404);
      assert.equal((await context.request.get(`${site}/xx/daily/${day + 1}`)).status(), 404);
      // A separate real account has only prior history seeded. Its current
      // thirtieth-day pass must earn the same amount through normal UI input.
      const streakContext = await browser.newContext({ ...options, serviceWorkers: "block" });
      checkReports(streakContext);
      const streakPage = await streakContext.newPage();
      await streakContext.tracing.start({ screenshots: true, snapshots: true });
      try {
        await streakPage.goto(`${site}/daily`);
        await expect(streakPage.locator(".daily-intro h1")).toBeVisible();
        await signIn(streakPage, host, false);
        const streakAccount = await account(streakContext);
        assert.equal(streakAccount.xp, 0);
        await host.send({
          type: "priorDailyState",
          user_id: streakAccount.id,
          streak: 29,
          balance: 1250,
        });
        assert.equal((await account(streakContext)).xp, 1250);
        await play(streakPage);
        let acceptedRequest;
        streakPage.on("request", (request) => {
          if (request.url() === `${api}/v1/runs` && request.method() === "POST") {
            acceptedRequest = { body: request.postDataJSON(), headers: request.headers() };
          }
        });
        // The passing live check records the run, so no extra submit is needed.
        await solve(streakPage);
        await expect.poll(async () => (await account(streakContext)).xp).toBe(1350);
        assert.ok(acceptedRequest?.headers["idempotency-key"]);
        const replay = await streakContext.request.post(`${api}/v1/runs`, {
          data: acceptedRequest.body,
          headers: {
            Origin: site,
            "X-Cogore-CSRF": "1",
            "Idempotency-Key": acceptedRequest.headers["idempotency-key"],
          },
        });
        assert.equal(replay.status(), 201);
        assert.equal((await account(streakContext)).xp, 1350);
        const progression = await (
          await streakContext.request.get(`${api}/v1/me/progression`)
        ).json();
        assert.ok(progression.marks.some((mark) => mark.id === "thirty-day-streak"));
        await closeReport(streakPage);
        await submit(streakPage, true);
        assert.equal((await account(streakContext)).xp, 1350);
        await back(streakPage);
        await streakPage.reload();
        await expect(streakPage.locator(".daily-intro h1")).toBeVisible();
        assert.equal((await account(streakContext)).xp, 1350);
        await streakContext.tracing.stop({ path: path.join(output, `${name}-flat-xp-trace.zip`) });
      } catch (error) {
        await streakPage
          .screenshot({ path: path.join(output, `${name}-flat-xp-failure.png`), fullPage: true })
          .catch(() => {});
        await streakContext.tracing
          .stop({ path: path.join(output, `${name}-flat-xp-failure.zip`) })
          .catch(() => {});
        throw error;
      } finally {
        await streakContext.close();
      }
      assert.equal((await account(context)).xp, initialAccount.xp + 100);
      await Promise.all(reportChecks);
      assert.deepEqual(reportErrors, []);
      assert.ok(
        matchedReports.length >= 6,
        "Every actual passing browser upload must have a checked native report.",
      );
      console.log(
        `${name}: flat 100 XP for first and thirtieth Daily passes; replay/practice add zero.`,
      );
      assert.deepEqual(remote, []);
      await context.tracing.stop({ path: path.join(output, `${name}-trace.zip`) });
      await context.close();
      context = undefined;
      await browser.close();
      browser = undefined;
      results.push({
        profile: name,
        passed: true,
        day,
        verifiedRuns: afterClose.runs.length,
        dailyXp: { firstPass: 100, thirtiethPass: 100, replay: 0, practice: 0, archive: 0 },
        matchedReports,
        cleanup: true,
      });
      console.log(
        `${name}: Daily guest/account, midnight, offline, locale and cleanup checks passed.`,
      );
    } catch (error) {
      if (queuedContext) {
        await queuedPage
          ?.screenshot({ path: path.join(output, `${name}-queued-failure.png`), fullPage: true })
          .catch(() => {});
        await queuedContext.tracing
          .stop({ path: path.join(output, `${name}-queued-failure.zip`) })
          .catch(() => {});
        await writeFile(
          path.join(output, `${name}-queued-state.json`),
          JSON.stringify(
            {
              account: await account(queuedContext).catch(() => null),
              fixture: await host.send({ type: "inspect" }).catch(() => null),
            },
            null,
            2,
          ),
        );
      }
      if (page)
        await page
          .screenshot({ path: path.join(output, `${name}-failure.png`), fullPage: true })
          .catch(() => {});
      if (context)
        await context.tracing
          .stop({ path: path.join(output, `${name}-failure.zip`) })
          .catch(() => {});
      await writeFile(
        path.join(output, "failed-result.json"),
        JSON.stringify(
          { results, startupCleanup, failedProfile: name, error: String(error) },
          null,
          2,
        ),
      );
      throw error;
    } finally {
      releaseQueued?.();
      await queuedContext?.unrouteAll({ behavior: "wait" });
      await queuedContext?.close();
      await context?.close();
      await browser?.close();
      await host.stop();
    }
  }
  await writeFile(
    path.join(output, "result.json"),
    JSON.stringify({ results, startupCleanup }, null, 2),
  );
} finally {
  await stopFront();
  assert.equal(
    await fileHash("apps/web/dist/index.html"),
    appSha256,
    "The fixed app must not change.",
  );
}
