// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This local runner owns test processes.
// Real API/native/source/current/seal proof. No product response is fabricated.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { createWriteStream } from "node:fs";
import { mkdir, readdir, readFile, realpath, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import AxeBuilder from "@axe-core/playwright";
import { chromium, devices, expect, firefox, webkit } from "@playwright/test";
import { packBuildFlags } from "../../tools/e2e-batches.mjs";
import { checkE2EOrigins, resolveE2EOrigins } from "../../tools/e2e-origins.mjs";
import { answerAge } from "./support/age.mjs";
import { assertLocalApiBuild } from "./support/local-api-build.mjs";
import { motionDone } from "./support/motion-done.mjs";
import { cleanupAll, runNoticeBuild, startNoticeHost } from "./support/notice-host.mjs";
import {
  installPseudoNotice,
  noticeLayoutLocales,
  pseudoNoticeWords,
} from "./support/notice-locales.mjs";

const api = "http://localhost:8081";
const profileDefinitions = [
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
];
const groupNames = [
  "consent",
  "chain-read",
  "pending",
  "current-tie",
  "peer-privacy",
  "friendship",
  "digest-only",
  "app-only",
  "owner-list",
  "owner-read",
  "idle-resume",
  "two-peer-daily",
  "weekly-smtp",
  "localized-layouts",
];
const kinds = {
  source: "notice.record.source",
  current: "notice.current.refresh",
  seal: "notice.record.seal",
  idle: "notice.idle.refresh",
  daily: "email.daily_reminder",
  digest: "email.friend_digest",
};
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const errorText = (error) =>
  error instanceof Error ? (error.stack ?? error.message) : String(error);
async function hashes(directory) {
  const result = {};
  async function walk(folder) {
    for (const item of await readdir(folder, { withFileTypes: true })) {
      const name = path.join(folder, item.name);
      if (item.isSymbolicLink()) throw Error("Held notice assets cannot contain symbolic links.");
      if (item.isDirectory()) await walk(name);
      else if (item.isFile()) result[path.relative(directory, name)] = sha(await readFile(name));
    }
  }
  await walk(directory);
  return result;
}
export async function noticeSourceHashes() {
  const result = {};
  const roots = [
    ...["api", "auth", "common", "content", "db", "worker", "sim", "render", "llm", "sync"].map(
      (name) => `crates/${name}/src`,
    ),
    "crates/db/migrations",
    "crates/sim/build",
    "crates/render/fonts",
    "packages/share/layouts",
    ...[
      "catalog",
      "challenges",
      "concepts",
      "core",
      "daily-reserve",
      "levels",
      "prices",
      "src",
      "text",
    ].map((name) => `packages/content/${name}`),
    "apps/web/src",
    "packages/board/src",
    "packages/i18n/src",
    "packages/i18n/messages",
    "packages/api-client/src",
  ];
  for (const root of roots)
    for (const [name, hash] of Object.entries(await hashes(root))) result[`${root}/${name}`] = hash;
  const files = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".cargo/config.toml",
    "crates/api/examples/notice_e2e.rs",
    "crates/worker/tests/support/smtp.rs",
    "packages/content/levels/signal/signal-01.ref.json",
    "packages/content/package.json",
    "packages/content/duel-pool.json",
    "packages/i18n/package.json",
    "packages/share/package.json",
    "packages/board/package.json",
    "packages/api-client/package.json",
    "apps/web/astro.config.mjs",
    "apps/web/package.json",
    "package.json",
    "pnpm-lock.yaml",
    "tests/e2e/notices.mjs",
    "tests/e2e/support/notice-host.mjs",
    "tests/e2e/support/notice-locales.mjs",
    "tests/e2e/support/local-api-build.mjs",
    "tests/e2e/support/share-frontdoor.mjs",
    "infra/cloudflare/worker.mjs",
    "infra/cloudflare/pages.mjs",
    "tools/notice-host.test.mjs",
    "tools/notice-browser.test.mjs",
    "tools/notice-locales.test.mjs",
    "tools/e2e-origins.mjs",
    "tools/e2e-batches.mjs",
  ];
  for (const crate of await readdir("crates", { withFileTypes: true })) {
    if (!crate.isDirectory()) continue;
    for (const name of ["Cargo.toml", "build.rs"]) {
      const file = `crates/${crate.name}/${name}`;
      if ((await stat(file).catch(() => null))?.isFile()) files.push(file);
    }
  }
  for (const file of files) {
    if (!(await stat(file).catch(() => null))?.isFile()) {
      if (["rust-toolchain.toml", ".cargo/config.toml"].includes(file)) continue;
      throw Error(`The source input is absent: ${file}`);
    }
    result[file] = sha(await readFile(file));
  }
  return result;
}
export async function startNoticeOrigin(dist, directory, origins) {
  const expected = checkE2EOrigins(origins).primary;
  const log = createWriteStream(path.join(directory, "frontdoor.log"), {
    flags: "wx",
    mode: 0o600,
  });
  const child = spawn(process.execPath, ["tests/e2e/support/share-frontdoor.mjs"], {
    env: {
      PATH: process.env.PATH,
      WEB_DIST_PATH: dist,
      TEST_SHARE_PORT: new URL(expected).port,
      TEST_API_URL: api,
      TEST_SITE_URL: expected,
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let ended = false,
    closing = false,
    unexpected = false,
    logError,
    text = "",
    site;
  const exited = new Promise((resolve) =>
    child.once("close", (code) => {
      ended = true;
      unexpected = !closing;
      log.end();
      resolve(code);
    }),
  );
  child.stderr.on("data", (bytes) => log.write(bytes));
  const ready = new Promise((resolve, reject) => {
    log.on("error", (error) => {
      logError = error;
      reject(error);
    });
    child.once("error", reject);
    child.once("exit", () => {
      if (!site) reject(Error("Notice frontdoor exited before readiness."));
    });
    child.stdout.on("data", (bytes) => {
      log.write(bytes);
      text += bytes.toString("utf8");
      if (text.length > 65_536) {
        reject(Error("Frontdoor readiness output is too large."));
        return;
      }
      const match = text.match(/Local share origin is ready on (\d+)\./u);
      if (match) {
        site = `http://localhost:${Number(match[1])}`;
        if (site !== expected) {
          reject(Error("Notice frontdoor differs from the saved E2E origin."));
          return;
        }
        resolve(site);
      }
    });
  });
  async function close() {
    closing = true;
    if (!ended) child.kill("SIGTERM");
    let timer;
    try {
      await Promise.race([
        exited,
        new Promise((_, reject) => {
          timer = setTimeout(() => reject(Error("Notice frontdoor did not stop.")), 5000);
        }),
      ]);
    } catch (error) {
      child.kill("SIGKILL");
      await exited;
      throw error;
    } finally {
      clearTimeout(timer);
    }
    if (unexpected) throw Error("The notice frontdoor closed before cleanup.");
    if (logError) throw logError;
  }
  try {
    const url = await Promise.race([
      ready,
      new Promise((_, reject) => {
        const timer = setTimeout(
          () => reject(Error("Notice frontdoor readiness timed out.")),
          10_000,
        );
        timer.unref();
      }),
    ]);
    const response = await fetch(`${url}/settings`, { signal: AbortSignal.timeout(5000) });
    assert.equal(response.status, 200);
    return { url, close };
  } catch (error) {
    await close();
    throw error;
  }
}
async function checked(response, status = 200) {
  if (response.status() === 204) {
    assert.equal(response.status(), status);
    return null;
  }
  const bytes = await response.text();
  assert.equal(response.status(), status, bytes);
  return bytes ? JSON.parse(bytes) : null;
}
async function send(context, site, method, route, body, status = 200) {
  return checked(
    await context.request.fetch(api + route, {
      method,
      headers: { Origin: site, "x-cogore-csrf": "1" },
      ...(body === undefined ? {} : { data: body }),
    }),
    status,
  );
}
function region(page) {
  return page.getByRole("region", { name: "Your notices", exact: true });
}
async function settled(page) {
  await expect(region(page)).toHaveAttribute("aria-busy", "false");
}
async function refresh(page) {
  await settled(page);
  const button = region(page).getByRole("button", { name: /^(Refresh notices|Try again)$/u });
  await expect(button).toBeEnabled();
  await button.click();
  await settled(page);
}
async function signin(
  page,
  host,
  site,
  suffix,
  email = `notice-${suffix}-${randomUUID()}@example.test`,
) {
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Sign in", exact: true });
  await dialog.getByRole("textbox", { name: "Email", exact: true }).fill(email);
  await dialog.getByRole("button", { name: "Send code", exact: true }).click();
  let code;
  await expect
    .poll(async () => {
      const info = await host.send({ type: "inspect", owners: [] });
      code = info.letters
        .findLast((letter) => letter.includes(email))
        ?.match(/Subject:.*?\b(\d{6})\b/u)?.[1];
      return code?.length;
    })
    .toBe(6);
  await dialog.getByRole("textbox", { name: "Six-digit code", exact: true }).fill(code);
  await answerAge(page);
  await expect(dialog).not.toBeVisible();
  await settled(page);
  const user = await send(page.context(), site, "GET", "/v1/me");
  assert.equal(user.email, email);
  assert.equal(user.emailVerified, true);
  return user;
}
async function setConsent(page, purpose, enabled) {
  const label =
    purpose === "dailyReminder"
      ? "Daily email reminder"
      : purpose === "friendRecordNotices"
        ? "Friend records in the app"
        : "Weekly friend record email";
  const checkbox = page.getByRole("checkbox", { name: label, exact: true });
  await expect(checkbox).toBeEnabled();
  if ((await checkbox.isChecked()) === enabled) return;
  const method = enabled ? "POST" : "PATCH";
  const url = enabled ? `${api}/v1/me/notices/${purpose}/enable` : `${api}/v1/me`;
  const [response] = await Promise.all([
    page.waitForResponse((reply) => reply.url() === url && reply.request().method() === method),
    checkbox.click(),
  ]);
  await checked(response);
  if (enabled) await expect(checkbox).toBeChecked();
  else await expect(checkbox).not.toBeChecked();
  await expect(checkbox).toBeEnabled();
  await settled(page);
}
async function friend(a, b, site) {
  const request = await send(
    b.page.context(),
    site,
    "POST",
    "/v1/me/friend-requests",
    { handle: a.user.handle },
    201,
  );
  await send(a.page.context(), site, "POST", `/v1/me/friend-requests/${request.id}/accept`);
}
async function submit(page, site, body) {
  const reply = await send(page.context(), site, "POST", "/v1/runs", body, 201);
  assert.equal(reply.verified, true);
  assert.deepEqual(reply.report, body.clientReport);
  return reply.id;
}
async function inspection(host, owners = []) {
  let after,
    users,
    jobs = [];
  for (let page = 0; page < 8; page++) {
    const result = await host.send({
      type: "inspect",
      owners: page ? [] : owners,
      ...(after ? { after } : {}),
    });
    users ??= result.users;
    jobs.push(...result.jobs);
    if (!result.nextJobs) return { users, jobs };
    assert.notEqual(result.nextJobs, after);
    after = result.nextJobs;
  }
  throw Error("The fixture exceeded eight raw job pages.");
}
async function drive(host, selected) {
  const accepted = selected.map((key) => kinds[key]);
  for (let count = 0; count < 32; count++) {
    for (const kind of accepted) await host.send({ type: "step", kind });
    const { jobs } = await inspection(host);
    const relevant = jobs.filter((job) => accepted.includes(job.kind));
    assert.ok(
      relevant.every((job) => job.status !== "failed"),
      JSON.stringify(relevant),
    );
    if (!relevant.some((job) => ["pending", "running"].includes(job.status))) return;
    await host.send({ type: "advance", seconds: 5 });
  }
  throw Error("The real notice workers did not finish within 32 steps.");
}
async function crossing(h, app = true, digest = false) {
  const a = await h.account("owner");
  const b = await h.account("peer");
  for (const actor of [a, b]) {
    actor.user = await send(actor.page.context(), h.site, "PATCH", "/v1/me", {
      publicProfile: true,
      showOnLeaderboards: true,
    });
  }
  await friend(a, b, h.site);
  await setConsent(a.page, "friendRecordNotices", app);
  await setConsent(a.page, "friendDigest", digest);
  const native = await h.host.send({ type: "nativeInputs" });
  assert.ok(native.fast.clientReport.p99Ms < native.slow.clientReport.p99Ms);
  const target = await submit(a.page, h.site, native.slow);
  const previous = await submit(b.page, h.site, native.slow);
  const source = await submit(b.page, h.site, native.fast);
  await drive(h.host, ["source"]);
  h.evidence.native = { ...native, target, previous, source };
  return { a, b, native, source };
}
async function seal(h, c, peers = [c.b]) {
  const before = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
  assert.deepEqual(before.items, []);
  await h.host.send({ type: "advance", seconds: 86400 });
  await h.host.send({ type: "scheduleRecords" });
  await drive(h.host, ["current", "seal"]);
  const page = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
  assert.equal(page.pending, false);
  assert.equal(page.items.length, 1);
  assert.deepEqual(
    page.items[0].records.map((record) => record.peer.userId).sort(),
    peers.map((peer) => peer.user.id).sort(),
  );
  for (const record of page.items[0].records) {
    assert.equal(record.levelId, "signal-01");
    assert.deepEqual(record.metrics, ["p99"]);
  }
  await refresh(c.a.page);
  await expect(region(c.a.page).locator(`a[href="/u/${c.b.user.handle}"]`)).toBeVisible();
  const links = region(c.a.page).locator('a[href="/play/signal-01"]');
  await expect(links).toHaveCount(peers.length);
  for (const link of await links.all()) await expect(link).toBeVisible();
  await expect(region(c.a.page).getByText("p99 latency", { exact: true })).toHaveCount(
    peers.length,
  );
  return page.items[0];
}
async function unchangedEvidence(host, owner) {
  const data = (await inspection(host, [owner])).users[0];
  return { display: data.display, purposes: data.purposes };
}
async function layouts(page, directory, evidence) {
  const section = page.locator("#notifications");
  evidence.layouts = [];
  for (const [theme, themeId] of [
    ["Night", "oxblood"],
    ["Day", "white-mask"],
  ]) {
    const choice = page.getByRole("button", { name: theme, exact: true });
    await choice.click();
    await expect(choice).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator("html")).toHaveAttribute("data-theme", themeId);
    await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
      "Settings saved and synced.",
    );
    await section.evaluate((element) => element.scrollIntoView({ block: "start" }));
    assert.equal(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
      true,
    );
    let controls = 0;
    for (const target of await section.locator("label.check-row, select, button").all()) {
      if (!(await target.isVisible())) continue;
      const box = await target.boundingBox();
      assert.ok(box);
      assert.ok(
        Math.round(box.height * 1000) / 1000 >= 44 && Math.round(box.width * 1000) / 1000 >= 44,
      );
      controls++;
    }
    assert.ok(controls > 3);
    await motionDone(page);
    const axe = await new AxeBuilder({ page }).include("#notifications").analyze();
    assert.deepEqual(axe.violations, []);
    await region(page).getByRole("heading", { name: "Your notices", exact: true }).focus();
    const skip = await page.locator(".skip-link").evaluate((element) => ({
      bottom: element.getBoundingClientRect().bottom,
      focused: document.activeElement === element,
    }));
    assert.equal(skip.focused, false);
    assert.ok(skip.bottom <= 0);
    await section.evaluate((element) => element.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: path.join(directory, `controls-${themeId}.png`) });
    await region(page).evaluate((element) => element.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: path.join(directory, `inbox-${themeId}.png`) });
    evidence.layouts.push({ theme, viewport: page.viewportSize(), controls, axe: 0 });
  }
}
// This gate delays the exact real request or reply. It never invents API data.
async function hold(page, url, method, afterResponse) {
  let release,
    entered = false,
    failure,
    response;
  const latch = new Promise((resolve) => {
    release = resolve;
  });
  const active = new Set();
  const handler = async (route) => {
    if (route.request().method() !== method || entered) return route.continue();
    const task = (async () => {
      if (afterResponse) response = await route.fetch();
      entered = true;
      await latch;
      try {
        if (afterResponse) await route.fulfill({ response });
        else await route.continue();
      } catch (error) {
        // Owner change aborts the old page request. Its real server response is
        // still captured; only that known cancellation can end this delivery.
        if (!afterResponse || !/closed|cancel|abort|disposed|intercepted/u.test(String(error)))
          throw error;
      }
    })();
    active.add(task);
    try {
      await task;
    } catch (error) {
      failure = error;
    } finally {
      active.delete(task);
    }
  };
  await page.route(url, handler);
  return {
    entered: () => entered,
    response: () => response,
    async release() {
      release();
      await Promise.allSettled([...active]);
      await page.unroute(url, handler);
      if (failure) throw failure;
    },
  };
}
async function advanceTo(host, target) {
  let { now } = await host.send({ type: "advance", seconds: 0 });
  assert.ok(Number.isSafeInteger(target) && target >= now);
  while (now < target)
    ({ now } = await host.send({ type: "advance", seconds: Math.min(86400, target - now) }));
  assert.equal(now, target);
}
async function dailyLetters(host, email) {
  const result = await host.send({ type: "inspect", owners: [] });
  return result.letters.filter(
    (letter) => letter.includes(email) && /List-Unsubscribe:/u.test(letter),
  );
}
async function dailyState(h, actor) {
  const settings = await send(actor.page.context(), h.site, "GET", "/v1/me/notice-settings");
  const state = settings.items.find((item) => item.purpose === "dailyReminder");
  assert.ok(state);
  return state;
}
async function failingPlay(h, actor, changed = false) {
  await actor.page.addInitScript(() => {
    window.noticePlayerLoaded = false;
    document.addEventListener("cogore:player", () => {
      window.noticePlayerLoaded = true;
    });
  });
  const [identity] = await Promise.all([
    actor.page.waitForResponse(
      (response) => response.url() === `${api}/v1/me` && response.request().method() === "GET",
    ),
    actor.page.goto(`${h.site}/play/signal-01`),
  ]);
  assert.equal((await checked(identity)).id, actor.user.id);
  await actor.page.waitForFunction(() => window.noticePlayerLoaded);
  await expect(actor.page.locator(".tray-part").first()).toBeEnabled({ timeout: 30_000 });
  if (changed) {
    // The play page opens the board parts list from its bar or its More actions menu.
    const play = actor.page.getByRole("region", { name: "Play level", exact: true });
    const direct = play
      .locator(".game-top, .play-bar")
      .getByRole("button", { name: "Board parts", exact: true });
    if (await direct.isVisible()) await direct.click();
    else {
      await play.getByRole("button", { name: "More actions", exact: true }).click();
      await play
        .getByRole("menu")
        .getByRole("menuitem", { name: "Board parts", exact: true })
        .click();
    }
    await actor.page
      .getByRole("complementary", { name: "Board parts", exact: true })
      .locator('[data-link-id="api-db"]')
      .click();
    const inspector = actor.page.getByRole("region", { name: "Trace settings", exact: true });
    await inspector.getByRole("checkbox", { name: "Automatic latency", exact: true }).uncheck();
    const latency = inspector.getByRole("spinbutton", { name: /^Latency/ });
    await latency.fill("2");
    await latency.press("Tab");
    await expect(latency).toHaveValue("2");
    await inspector.getByRole("button", { name: "Close settings", exact: true }).click();
  }
  const [response] = await Promise.all([
    actor.page.waitForResponse(
      (response) => response.url() === `${api}/v1/runs` && response.request().method() === "POST",
      { timeout: 30_000 },
    ),
    actor.page.getByRole("button", { name: "Run", exact: true }).click(),
  ]);
  const body = response.request().postDataJSON();
  assert.equal(body.levelRef, "signal-01");
  assert.equal(body.clientReport.pass, false);
  const accepted = await checked(response, 201);
  assert.equal(accepted.verified, true);
  assert.deepEqual(accepted.report, body.clientReport);
  await expect(actor.page.locator(".play-report h2")).toContainText("Failed");
  await actor.page.goto(`${h.site}/settings`);
  await settled(actor.page);
  return { id: accepted.id, report: accepted.report, body };
}
async function idleResume(h) {
  const a = await h.account("idle-owner");
  await setConsent(a.page, "dailyReminder", true);
  const native = await h.host.send({ type: "nativeInputs" });
  const initialRun = await submit(a.page, h.site, native.slow);
  const initial = (await inspection(h.host, [a.user.id])).users[0];
  assert.equal(initial.state.last_verified_run_id, initialRun);
  const anchor = Date.parse(initial.state.last_verified_run_at) / 1000;
  assert.ok(Number.isSafeInteger(anchor));
  await advanceTo(h.host, Math.floor(anchor / 86400) * 86400 + 9 * 3600);
  const daily = await h.host.send({ type: "prepareDaily" });
  await h.host.send({ type: "scheduleDaily" });
  await drive(h.host, ["daily"]);
  const priorLetters = await dailyLetters(h.host, a.user.email);
  assert.equal(priorLetters.length, 1);
  const unfolded = priorLetters[0].replace(/\r?\n[\t ]+/gu, "");
  const unsubscribe = unfolded.match(/^List-Unsubscribe: <([^>]+)>$/mu)?.[1];
  assert.ok(unsubscribe?.startsWith(`${api}/v1/unsubscribe/v1.`));
  await advanceTo(h.host, anchor + 336 * 3600 - 1);
  assert.equal((await dailyState(h, a)).idlePaused, false);
  assert.equal(
    (await send(a.page.context(), h.site, "GET", "/v1/me/notices")).items.filter(
      (item) => item.kind === "reminderPaused",
    ).length,
    0,
  );
  await advanceTo(h.host, anchor + 336 * 3600);
  const boundary = await dailyState(h, a);
  assert.equal(boundary.idlePaused, true);
  assert.equal(boundary.enabled, true);
  await drive(h.host, ["idle"]);
  const paused = (await inspection(h.host, [a.user.id])).users[0];
  assert.equal(paused.state.last_verified_run_at, initial.state.last_verified_run_at);
  assert.equal(paused.state.pause_notice_epoch, paused.state.idle_epoch);
  assert.equal(paused.display.filter((item) => item.kind === "reminderPaused").length, 1);
  const pause = await send(a.page.context(), h.site, "GET", "/v1/me/notices");
  assert.equal(pause.items.filter((item) => item.kind === "reminderPaused").length, 1);
  await a.page.reload();
  await settled(a.page);
  await expect(
    region(a.page).getByRole("heading", { name: "Daily reminder paused", exact: true }),
  ).toHaveCount(1);
  await expect(
    a.page.getByRole("checkbox", { name: "Daily email reminder", exact: true }),
  ).toBeChecked();
  assert.deepEqual(await dailyState(h, a), boundary);
  const [logout] = await Promise.all([
    a.page.waitForResponse(
      (response) =>
        response.url() === `${api}/v1/auth/logout` && response.request().method() === "POST",
    ),
    a.page.getByRole("button", { name: "Sign out", exact: true }).click(),
  ]);
  await checked(logout, 204);
  const signedIn = await signin(a.page, h.host, h.site, "same-owner", a.user.email);
  assert.equal(signedIn.id, a.user.id);
  assert.deepEqual(await dailyState(h, a), boundary);
  await expect(
    region(a.page).getByRole("heading", { name: "Daily reminder paused", exact: true }),
  ).toHaveCount(1);
  const afterSignin = (await inspection(h.host, [a.user.id])).users[0];
  assert.deepEqual(afterSignin.state, paused.state);
  assert.deepEqual(afterSignin.display, paused.display);
  assert.equal((await dailyLetters(h.host, a.user.email)).length, 1);
  const { now: resumedAt } = await h.host.send({ type: "advance", seconds: 0 });
  const failed = await failingPlay(h, a);
  const resumed = await dailyState(h, a);
  assert.equal(resumed.idlePaused, false);
  assert.equal(resumed.enabled, true);
  assert.equal(resumed.generation, boundary.generation);
  const active = (await inspection(h.host, [a.user.id])).users[0];
  assert.equal(active.state.last_verified_run_id, failed.id);
  assert.equal(Date.parse(active.state.last_verified_run_at) / 1000, resumedAt);
  assert.equal(active.state.idle_epoch, paused.state.idle_epoch);
  assert.equal(active.state.idle_anchor_at, null);
  assert.equal(active.display.filter((item) => item.kind === "reminderPaused").length, 1);
  const confirmation = await a.page.context().newPage();
  try {
    assert.equal((await confirmation.goto(unsubscribe)).status(), 200);
    await expect(
      confirmation.getByRole("heading", { name: "Stop reminders", exact: true }),
    ).toBeVisible();
    assert.equal((await dailyState(h, a)).enabled, true);
    const [stopped] = await Promise.all([
      confirmation.waitForResponse(
        (response) => response.url() === unsubscribe && response.request().method() === "POST",
      ),
      // The form POST answers 204: the page stays, so no navigation finishes.
      confirmation
        .getByRole("button", { name: "Stop reminders", exact: true })
        .click({ noWaitAfter: true }),
    ]);
    await checked(stopped, 204);
  } finally {
    await confirmation.close();
  }
  await a.page.reload();
  await settled(a.page);
  await expect(
    a.page.getByRole("checkbox", { name: "Daily email reminder", exact: true }),
  ).not.toBeChecked();
  const off = await dailyState(h, a);
  assert.equal(off.enabled, false);
  assert.ok(BigInt(off.generation) > BigInt(resumed.generation));
  await h.host.send({ type: "advance", seconds: 1 });
  const afterOptOut = await failingPlay(h, a, true);
  assert.notEqual(afterOptOut.id, failed.id);
  const stillOff = await dailyState(h, a);
  assert.equal(stillOff.enabled, false);
  assert.equal(stillOff.idlePaused, false);
  assert.equal(stillOff.generation, off.generation);
  const final = (await inspection(h.host, [a.user.id])).users[0];
  assert.equal(final.state.last_verified_run_id, afterOptOut.id);
  assert.equal(final.state.idle_epoch, paused.state.idle_epoch);
  assert.equal(final.display.filter((item) => item.kind === "reminderPaused").length, 1);
  await expect(
    a.page.getByRole("checkbox", { name: "Daily email reminder", exact: true }),
  ).not.toBeChecked();
  assert.equal((await dailyLetters(h.host, a.user.email)).length, 1);
  h.evidence.idle = {
    daily,
    initialRun,
    initial,
    boundary,
    paused,
    afterSignin,
    failed,
    resumedAt,
    active,
    resumed,
    off,
    afterOptOut,
    stillOff,
    final,
    priorDailyLetters: 1,
    finalDailyLetters: 1,
  };
}

async function weeklySmtp(h) {
  const c = await crossing(h, true, true);
  await setConsent(c.a.page, "dailyReminder", true);
  const states = () => send(c.a.page.context(), h.site, "GET", "/v1/me/notice-settings");
  const digest = (value) => value.items.find((item) => item.purpose === "friendDigest");
  const { now } = await h.host.send({ type: "advance", seconds: 0 });
  const monday = new Date((Math.floor(now / 86400) + 1) * 86400 * 1000);
  while (monday.getUTCDay() !== 1) monday.setUTCDate(monday.getUTCDate() + 1);
  const slot = monday.getTime() / 1000 + 9 * 3600;
  await advanceTo(h.host, slot - 600);
  await h.host.send({ type: "scheduleRecords" });
  await drive(h.host, ["current", "seal"]);
  await advanceTo(h.host, slot - 1);
  await h.host.send({ type: "scheduleDigest" });
  await drive(h.host, ["current", "digest"]);
  assert.equal((await h.host.send({ type: "advance", seconds: 0 })).now, slot - 1);
  assert.deepEqual(await dailyLetters(h.host, c.a.user.email), []);
  await advanceTo(h.host, slot);
  await h.host.send({ type: "scheduleDigest" });
  await drive(h.host, ["current", "digest"]);
  const letters = await dailyLetters(h.host, c.a.user.email);
  assert.equal(letters.length, 1);
  const unfolded = letters[0].replace(/\r?\n[\t ]+/gu, "");
  assert.match(unfolded, /^Subject: Your weekly friend records$/mu);
  assert.equal(letters[0].includes(c.b.user.email), false);
  assert.equal(letters[0].includes(c.b.user.handle), false);
  assert.match(unfolded, /^List-Unsubscribe-Post: List-Unsubscribe=One-Click$/mu);
  const unsubscribe = unfolded.match(/^List-Unsubscribe: <([^>]+)>$/mu)?.[1];
  assert.ok(unsubscribe?.startsWith(`${api}/v1/unsubscribe/v1.`));
  const earned = (await inspection(h.host, [c.a.user.id])).users[0];
  assert.equal(
    earned.purposes
      .find((item) => item.purpose === "friendDigest")
      .batches.flatMap((batch) => batch.refs).length,
    1,
  );
  const enabled = await states();
  assert.equal(digest(enabled).enabled, true);
  const confirmation = await h.anonymousPage();
  assert.deepEqual(await confirmation.context().cookies(api), []);
  const loaded = await confirmation.goto(unsubscribe);
  assert.equal(loaded.status(), 200);
  assert.equal(loaded.request().headers().cookie, undefined);
  await expect(
    confirmation.getByRole("heading", { name: "Stop reminders", exact: true }),
  ).toBeVisible();
  assert.deepEqual(await states(), enabled, "The token GET must not change consent.");

  // Hold a real browser enable request while the current SMTP token is consumed.
  // A prior disable would change the generation and make that token a no-op.
  const before = await states();
  assert.deepEqual(before, enabled);
  const ownerBefore = await send(c.a.page.context(), h.site, "GET", "/v1/me");
  const enableUrl = `${api}/v1/me/notices/friendDigest/enable`;
  const gate = await hold(c.a.page, enableUrl, "POST", false);
  const reply = c.a.page.waitForResponse(
    (response) => response.url() === enableUrl && response.request().method() === "POST",
  );
  const request = c.a.page
    .evaluate(
      async ({ url, generation }) => {
        const response = await fetch(url, {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json", "x-cogore-csrf": "1" },
          body: JSON.stringify({ expectedGeneration: generation }),
          signal: AbortSignal.timeout(10_000),
        });
        return { status: response.status, body: await response.json() };
      },
      { url: enableUrl, generation: digest(before).generation },
    )
    .then(
      (value) => ({ value }),
      (error) => ({ error }),
    );
  let enableRequest;
  try {
    await expect.poll(gate.entered).toBe(true);
    const [stopped] = await Promise.all([
      confirmation.waitForResponse(
        (response) => response.url() === unsubscribe && response.request().method() === "POST",
      ),
      // The form POST answers 204: the page stays, so no navigation finishes.
      confirmation
        .getByRole("button", { name: "Stop reminders", exact: true })
        .click({ noWaitAfter: true }),
    ]);
    assert.equal(stopped.request().headers().cookie, undefined);
    await checked(stopped, 204);
    await gate.release();
    const stale = await reply;
    assert.equal(stale.request().postDataJSON().expectedGeneration, digest(before).generation);
    assert.equal((await checked(stale, 409)).code, "notice.stale_generation");
    const completed = await request;
    if (completed.error) throw completed.error;
    assert.equal(completed.value.status, 409);
    assert.equal(completed.value.body.code, "notice.stale_generation");
    enableRequest = {
      transport: "browser-fetch",
      expectedGeneration: digest(before).generation,
      status: completed.value.status,
      code: completed.value.body.code,
    };
  } finally {
    await gate.release();
    await request;
    // The 204 form answer leaves this page with a navigation that never finishes. Close it,
    // so the later checks on every open page do not wait for it.
    await confirmation.close();
  }
  const off = await states();
  assert.equal(digest(off).enabled, false);
  assert.ok(BigInt(digest(off).generation) > BigInt(digest(before).generation));
  for (const purpose of ["dailyReminder", "friendRecordNotices"])
    assert.deepEqual(
      off.items.find((item) => item.purpose === purpose),
      before.items.find((item) => item.purpose === purpose),
    );
  const stalePrefs = await send(
    c.a.page.context(),
    h.site,
    "PATCH",
    "/v1/me",
    {
      prefs: { friendRecordDigest: true },
      locale: "fr",
    },
    409,
  );
  assert.equal(stalePrefs.code, "notice.explicit_enable");
  assert.equal(
    (await send(c.a.page.context(), h.site, "GET", "/v1/me")).locale,
    ownerBefore.locale,
  );
  await c.a.page.reload();
  await settled(c.a.page);
  await expect(
    c.a.page.getByRole("checkbox", { name: "Weekly friend record email", exact: true }),
  ).not.toBeChecked();
  await expect(
    c.a.page.getByRole("checkbox", { name: "Friend records in the app", exact: true }),
  ).toBeChecked();
  await expect(
    c.a.page.getByRole("checkbox", { name: "Daily email reminder", exact: true }),
  ).toBeChecked();
  await h.host.send({ type: "scheduleDigest" });
  await drive(h.host, ["current", "digest"]);

  // Earn another real friend record in the next weekly bucket with digest off.
  const laterPeer = await h.account("later-peer");
  laterPeer.user = await send(laterPeer.page.context(), h.site, "PATCH", "/v1/me", {
    publicProfile: true,
    showOnLeaderboards: true,
  });
  await friend(c.a, laterPeer, h.site);
  const laterPrevious = await submit(laterPeer.page, h.site, c.native.slow);
  const laterSource = await submit(laterPeer.page, h.site, c.native.fast);
  await drive(h.host, ["source"]);
  const captured = (await inspection(h.host, [c.a.user.id])).users[0];
  const refs = (purpose) =>
    captured.purposes
      .find((item) => item.purpose === purpose)
      .batches.flatMap((batch) => batch.refs);
  assert.equal(
    refs("friendRecordNotices").filter(
      (ref) => ref.peer_id === laterPeer.user.id && ref.source_run_id === laterSource,
    ).length,
    1,
    "The new record must be eligible for this owner's independent app notices.",
  );
  assert.equal(
    refs("friendDigest").filter((ref) => ref.peer_id === laterPeer.user.id).length,
    0,
    "Digest opt-out must prevent capture of this new eligible record.",
  );
  await advanceTo(h.host, slot + 7 * 86400 - 600);
  await h.host.send({ type: "scheduleRecords" });
  await drive(h.host, ["current", "seal"]);
  const nextWeekNotices = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
  assert.equal(
    nextWeekNotices.items
      .flatMap((item) => item.records)
      .filter(
        (record) => record.peer.userId === laterPeer.user.id && record.levelId === "signal-01",
      ).length,
    1,
  );
  await advanceTo(h.host, slot + 7 * 86400);
  await h.host.send({ type: "scheduleDigest" });
  await drive(h.host, ["current", "digest"]);
  assert.deepEqual(await dailyLetters(h.host, c.a.user.email), letters);
  assert.equal(digest(await states()).enabled, false);
  h.evidence.weekly = {
    slot,
    letterSha256: sha(letters[0]),
    enabled,
    before,
    off,
    enableRequest,
    nextWeek: {
      peer: laterPeer.user.id,
      previous: laterPrevious,
      source: laterSource,
      captured,
      nextWeekNotices,
    },
  };
}
async function localizedLayouts(h) {
  const c = await crossing(h);
  const record = await seal(h, c);
  await setConsent(c.a.page, "dailyReminder", true);
  const { now } = await h.host.send({ type: "advance", seconds: 0 });
  await advanceTo(h.host, now + 14 * 86400);
  assert.equal((await dailyState(h, c.a)).idlePaused, true);
  await drive(h.host, ["idle"]);
  await c.a.page.reload();
  await settled(c.a.page);
  const original = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
  assert.equal(original.items.length, 2);
  assert.ok(original.items.some((item) => item.id === record.id));
  assert.equal(original.items.filter((item) => item.kind === "reminderPaused").length, 1);
  const dictionaries = {};
  for (const locale of ["en", "de", "ru"])
    dictionaries[locale] = JSON.parse(
      await readFile(`packages/i18n/messages/${locale}.json`, "utf8"),
    );
  let page = c.a.page;
  let section = page.locator("#notifications");
  let inbox = section.locator(".notice-inbox");
  async function language(locale) {
    const [response] = await Promise.all([
      page.waitForResponse(
        (reply) => reply.url() === `${api}/v1/me` && reply.request().method() === "PATCH",
      ),
      section.locator('select[name="reminderLanguage"]').selectOption(locale),
    ]);
    assert.equal((await checked(response)).locale, locale);
    await expect(section.locator('select[name="reminderLanguage"]')).toBeEnabled();
  }
  // A delayed real catalog must not replace the language selected after it.
  const stale = await hold(page, "**/_astro/de.*.js", "GET", true);
  try {
    await language("de");
    await expect.poll(stale.entered).toBe(true);
    assert.equal(stale.response().status(), 200);
    await language("ru");
    await expect(section.getByRole("heading", { level: 2 })).toHaveText(
      dictionaries.ru["settings.notifications.title"],
    );
    await stale.release();
    await expect(section).toHaveAttribute("lang", "ru");
    await expect(inbox.getByRole("heading", { level: 3 })).toHaveText(
      dictionaries.ru["settings.inbox.title"],
    );
    h.evidence.staleCatalogRejected = true;
  } finally {
    await stale.release();
  }
  h.evidence.localizedLayouts = [];
  for (const locale of h.layoutLocales) {
    let pseudo;
    const selected = locale === "en-XA" ? "en" : locale;
    const words = locale === "en-XA" ? pseudoNoticeWords(dictionaries.en) : dictionaries[locale];
    await language(selected);
    if (locale === "en-XA") {
      page = await h.retainedPage(page, c.a.user.id);
      section = page.locator("#notifications");
      inbox = section.locator(".notice-inbox");
      pseudo = await installPseudoNotice(page, dictionaries.en);
      h.evidence.pseudoModules = pseudo.modules;
      const expandedReply = page.waitForResponse((reply) =>
        pseudo.modules.some((module) => new URL(reply.url()).pathname === module.path),
      );
      const accountReply = page.waitForResponse(
        (reply) => reply.url() === `${api}/v1/me` && reply.request().method() === "GET",
      );
      await page.goto(`${h.site}/settings`);
      assert.equal((await checked(await accountReply)).id, c.a.user.id);
      const expanded = await expandedReply;
      assert.equal(expanded.status(), 200);
      const module = pseudo.modules.find((item) => new URL(expanded.url()).pathname === item.path);
      assert.equal(sha(await expanded.body()), module.expanded);
      h.evidence.pseudoResponse = { path: module.path, sha256: module.expanded, status: 200 };
    }
    try {
      await expect(section).toHaveAttribute("lang", selected);
      await expect(section.getByRole("heading", { level: 2 })).toHaveText(
        words["settings.notifications.title"],
      );
      await expect(inbox).toHaveAttribute("aria-busy", "false");
      await expect(inbox.getByRole("heading", { level: 3 })).toHaveText(
        words["settings.inbox.title"],
      );
      for (const name of ["daily", "friendRecords", "friendDigest"])
        await expect(
          section.getByRole("checkbox", {
            name: words[`settings.notifications.${name}`],
            exact: true,
          }),
        ).toBeVisible();
      for (const name of ["timezone", "language"])
        await expect(
          section.getByRole("combobox", {
            name: words[`settings.notifications.${name}`],
            exact: true,
          }),
        ).toBeVisible();
      for (const name of ["record", "paused"])
        await expect(
          inbox.getByRole("heading", {
            level: 4,
            name: words[`settings.inbox.${name}`],
            exact: true,
          }),
        ).toBeVisible();
      await expect(inbox.getByText(words["settings.inbox.p99"], { exact: true })).toBeVisible();
      await expect(inbox.locator(`a[href="/u/${c.b.user.handle}"]`)).toBeVisible();
      await expect(inbox.locator('a[href="/play/signal-01"]')).toBeVisible();
      if (pseudo) {
        assert.ok(pseudo.modules.length > 0, "Expanded text must reach the real product module.");
        h.evidence.pseudoModules = pseudo.modules;
      }
      for (const viewport of [
        { width: 390, height: 844 },
        { width: 1440, height: 900 },
      ]) {
        await page.setViewportSize(viewport);
        for (const [theme, themeId] of [
          ["Night", "oxblood"],
          ["Day", "white-mask"],
        ]) {
          await page.getByRole("button", { name: theme, exact: true }).click();
          await expect(page.locator("html")).toHaveAttribute("data-theme", themeId);
          await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
            "Settings saved and synced.",
          );
          await section.locator('input[name="dailyReminder"]').focus();
          // WebKit uses Option+Tab to include controls in keyboard navigation.
          await page.keyboard.press(h.evidence.profile.endsWith("webkit") ? "Alt+Tab" : "Tab");
          const focused = section.locator('input[name="friendRecordNotices"]');
          await expect(focused).toBeFocused();
          const focus = await focused.evaluate((element) => {
            const style = getComputedStyle(element);
            return {
              visible: element.matches(":focus-visible"),
              width: Number.parseFloat(style.outlineWidth),
              style: style.outlineStyle,
            };
          });
          assert.ok(focus.visible && focus.width >= 2 && focus.style !== "none");
          const refresh = inbox.getByRole("button", {
            name: words["settings.inbox.refresh"],
            exact: true,
          });
          await refresh.focus();
          const [read] = await Promise.all([
            page.waitForResponse(
              (reply) =>
                reply.url() === `${api}/v1/me/notices` && reply.request().method() === "GET",
            ),
            page.keyboard.press("Enter"),
          ]);
          assert.deepEqual(await checked(read), original);
          await expect(inbox).toHaveAttribute("aria-busy", "false");
          await expect(inbox.getByRole("heading", { level: 3 })).toBeFocused();
          const boxes = [];
          for (const target of await section
            .locator("label.check-row, select, button, .notice-records a")
            .all()) {
            if (!(await target.isVisible())) continue;
            const box = await target.boundingBox();
            assert.ok(
              box && box.height >= 43.999 && box.width >= 43.999,
              "Every Notice control must have a44px target.",
            );
            boxes.push({ width: box.width, height: box.height });
          }
          assert.ok(boxes.length >= 10);
          const headings = await section.locator("h2,h3,h4").evaluateAll((elements) =>
            elements.map((element) => {
              const range = document.createRange();
              range.selectNodeContents(element);
              const lines = new Set(
                [...range.getClientRects()]
                  .filter((box) => box.width > 0)
                  .map((box) => Math.round(box.top)),
              ).size;
              return {
                text: element.textContent,
                lines,
                scrollWidth: element.scrollWidth,
                clientWidth: element.clientWidth,
              };
            }),
          );
          assert.ok(
            headings.every(
              (heading) =>
                heading.lines >= 1 &&
                heading.lines <= 2 &&
                heading.scrollWidth <= heading.clientWidth + 1,
            ),
            JSON.stringify(headings),
          );
          assert.equal(
            await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
            true,
          );
          assert.equal(
            await section.evaluate((element) => element.scrollWidth <= element.clientWidth),
            true,
          );
          await motionDone(page);
          const axe = await new AxeBuilder({ page }).include("#notifications").analyze();
          assert.deepEqual(axe.violations, []);
          const stem = `${locale}-${viewport.width}-${themeId}`;
          await section.getByRole("heading", { level: 2 }).scrollIntoViewIfNeeded();
          await page.screenshot({ path: path.join(h.directory, `controls-${stem}.png`) });
          await inbox.scrollIntoViewIfNeeded();
          await page.screenshot({ path: path.join(h.directory, `inbox-${stem}.png`) });
          h.evidence.localizedLayouts.push({
            locale,
            themeId,
            viewport,
            headings,
            controls: boxes,
            focus,
            axe: 0,
            overflow: false,
          });
        }
      }
      assert.deepEqual(await send(page.context(), h.site, "GET", "/v1/me/notices"), original);
    } finally {
      await pseudo?.close();
    }
  }
  h.evidence.localizedNoticeIds = original.items.map((item) => item.id);
}

async function runGroup(name, h) {
  if (name === "localized-layouts") return localizedLayouts(h);
  if (name === "weekly-smtp") return weeklySmtp(h);
  if (name === "idle-resume") return idleResume(h);
  if (name === "consent") {
    const a = await h.account("owner");
    for (const purpose of ["friendRecordNotices", "friendDigest"])
      await setConsent(a.page, purpose, true);
    await a.page.reload();
    await settled(a.page);
    for (const label of ["Friend records in the app", "Weekly friend record email"])
      await expect(a.page.getByRole("checkbox", { name: label, exact: true })).toBeChecked();
    await setConsent(a.page, "friendRecordNotices", false);
    await expect(
      a.page.getByRole("checkbox", { name: "Weekly friend record email", exact: true }),
    ).toBeChecked();
    const other = await a.page.context().newPage();
    await other.goto(`${h.site}/settings`);
    await settled(other);
    const before = await send(a.page.context(), h.site, "GET", "/v1/me/notice-settings");
    const gate = await hold(
      a.page,
      `${api}/v1/me/notices/friendRecordNotices/enable`,
      "POST",
      false,
    );
    try {
      const reply = a.page.waitForResponse(
        (response) =>
          response.url() === `${api}/v1/me/notices/friendRecordNotices/enable` &&
          response.request().method() === "POST",
      );
      await a.page
        .getByRole("checkbox", { name: "Friend records in the app", exact: true })
        .click();
      await expect.poll(gate.entered).toBe(true);
      // Enable then disable in the second real tab. This creates a real new
      // generation while the first enable still carries its previous one.
      await setConsent(other, "friendRecordNotices", true);
      await setConsent(other, "friendRecordNotices", false);
      const changed = await send(other.context(), h.site, "GET", "/v1/me/notice-settings");
      const generation = (value) =>
        value.items.find((item) => item.purpose === "friendRecordNotices").generation;
      assert.ok(BigInt(generation(changed)) > BigInt(generation(before)));
      await gate.release();
      await checked(await reply, 409);
      await expect(a.page.locator("#notifications").getByRole("alert")).toBeVisible();
      await expect(
        a.page.getByRole("checkbox", { name: "Friend records in the app", exact: true }),
      ).not.toBeChecked();
      assert.equal(
        (await send(a.page.context(), h.site, "GET", "/v1/me/notice-settings")).items.find(
          (item) => item.purpose === "friendRecordNotices",
        ).enabled,
        false,
      );
      h.evidence.generations = { before, changed };
    } finally {
      await gate.release();
      await other.close();
    }
    await a.page.reload();
    await settled(a.page);
    await setConsent(a.page, "friendRecordNotices", true);
    await setConsent(a.page, "friendDigest", false);
    await expect(
      a.page.getByRole("checkbox", { name: "Friend records in the app", exact: true }),
    ).toBeChecked();
    await layouts(a.page, h.directory, h.evidence);
    return;
  }
  const c = await crossing(h, name !== "digest-only", name === "digest-only");
  if (name === "digest-only" || name === "app-only") {
    const state = (await inspection(h.host, [c.a.user.id])).users[0];
    const counts = Object.fromEntries(
      state.purposes.map((entry) => [
        entry.purpose,
        entry.batches.flatMap((batch) => batch.refs).length,
      ]),
    );
    assert.equal(counts.friendRecordNotices, name === "app-only" ? 1 : 0);
    assert.equal(counts.friendDigest, name === "digest-only" ? 1 : 0);
    if (name === "app-only") await seal(h, c);
    else {
      await h.host.send({ type: "advance", seconds: 86400 });
      await h.host.send({ type: "scheduleRecords" });
      await drive(h.host, ["current", "seal"]);
      await refresh(c.a.page);
      assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
    }
    h.evidence.purposes = state.purposes;
    return;
  }
  if (name === "two-peer-daily") {
    const peer = await h.account("second-peer");
    peer.user = await send(peer.page.context(), h.site, "PATCH", "/v1/me", {
      publicProfile: true,
      showOnLeaderboards: true,
    });
    await friend(c.a, peer, h.site);
    const previous = await submit(peer.page, h.site, c.native.slow);
    const source = await submit(peer.page, h.site, c.native.fast);
    await drive(h.host, ["source"]);
    const notice = await seal(h, c, [c.b, peer]);
    for (const person of [c.b, peer])
      await expect(region(c.a.page).locator(`a[href="/u/${person.user.handle}"]`)).toBeVisible();
    await expect(region(c.a.page).locator(".notice-list > li")).toHaveCount(1);
    const [read] = await Promise.all([
      c.a.page.waitForResponse(
        (response) =>
          response.url() === `${api}/v1/me/notices/${notice.id}/read` &&
          response.request().method() === "POST",
      ),
      region(c.a.page).getByRole("button", { name: "Mark as read", exact: true }).click(),
    ]);
    await checked(read, 204);
    await expect(
      region(c.a.page).getByRole("heading", { name: "Your notices", exact: true }),
    ).toBeFocused();
    await c.a.page.reload();
    await settled(c.a.page);
    await expect(region(c.a.page).getByText("Read", { exact: true })).toBeVisible();
    for (const person of [c.b, peer])
      await expect(region(c.a.page).locator(`a[href="/u/${person.user.handle}"]`)).toBeVisible();
    const readBack = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
    assert.equal(readBack.items.length, 1);
    assert.equal(readBack.items[0].id, notice.id);
    assert.ok(readBack.items[0].readAt);
    await send(c.b.page.context(), h.site, "PATCH", "/v1/me", { publicProfile: false });
    await refresh(c.a.page);
    const visible = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
    assert.equal(visible.items.length, 1);
    assert.equal(visible.items[0].id, notice.id);
    assert.deepEqual(
      visible.items[0].records.map((record) => record.peer.userId),
      [peer.user.id],
    );
    await expect(region(c.a.page).locator(`a[href="/u/${c.b.user.handle}"]`)).toHaveCount(0);
    await expect(region(c.a.page).locator(`a[href="/u/${peer.user.handle}"]`)).toBeVisible();
    await send(
      c.a.page.context(),
      h.site,
      "DELETE",
      `/v1/me/friends/${peer.user.id}`,
      undefined,
      204,
    );
    await refresh(c.a.page);
    assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
    await expect(region(c.a.page).locator(".notice-list > li")).toHaveCount(0);
    h.evidence.twoPeers = {
      first: c.b.user.id,
      second: peer.user.id,
      previous,
      source,
      notice,
      readBack,
      visible,
    };
    return;
  }
  const notice = await seal(h, c);
  if (name === "chain-read") {
    await layouts(c.a.page, h.directory, h.evidence);
    const [reply] = await Promise.all([
      c.a.page.waitForResponse(
        (response) => response.url() === `${api}/v1/me/notices/${notice.id}/read`,
      ),
      region(c.a.page).getByRole("button", { name: "Mark as read", exact: true }).click(),
    ]);
    await checked(reply, 204);
    await settled(c.a.page);
    await expect(region(c.a.page).getByText("Read", { exact: true })).toBeVisible();
    await expect(
      region(c.a.page).getByRole("heading", { name: "Your notices", exact: true }),
    ).toBeFocused();
    const once = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
    assert.ok(once.items[0].readAt);
    await send(
      c.a.page.context(),
      h.site,
      "POST",
      `/v1/me/notices/${notice.id}/read`,
      undefined,
      204,
    );
    await h.host.send({ type: "scheduleRecords" });
    await drive(h.host, ["current", "seal"]);
    assert.deepEqual(await send(c.a.page.context(), h.site, "GET", "/v1/me/notices"), once);
    await c.a.page.reload();
    await settled(c.a.page);
    await expect(region(c.a.page).getByText("Read", { exact: true })).toBeVisible();
    h.evidence.once = once;
    return;
  }
  if (name === "pending" || name === "current-tie") {
    await submit(c.a.page, h.site, name === "pending" ? c.native.slow : c.native.fast);
    const before = await unchangedEvidence(h.host, c.a.user.id);
    const [reply] = await Promise.all([
      c.a.page.waitForResponse(
        (response) => response.url() === `${api}/v1/me/notices/${notice.id}/read`,
      ),
      region(c.a.page).getByRole("button", { name: "Mark as read", exact: true }).click(),
    ]);
    assert.equal((await checked(reply, 409)).code, "notice.pending");
    await expect(region(c.a.page).locator(`a[href="/u/${c.b.user.handle}"]`)).toHaveCount(0);
    assert.deepEqual(await unchangedEvidence(h.host, c.a.user.id), before);
    const pending = await send(c.a.page.context(), h.site, "GET", "/v1/me/notices");
    assert.equal(pending.pending, true);
    assert.deepEqual(pending.items, []);
    await drive(h.host, ["current"]);
    await refresh(c.a.page);
    if (name === "pending") {
      await expect(region(c.a.page).locator(`a[href="/u/${c.b.user.handle}"]`)).toBeVisible();
      await region(c.a.page).getByRole("button", { name: "Mark as read", exact: true }).click();
      await settled(c.a.page);
      await expect(region(c.a.page).getByText("Read", { exact: true })).toBeVisible();
    } else {
      assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
      assert.equal((await unchangedEvidence(h.host, c.a.user.id)).display[0].read_at, null);
    }
    h.evidence.pending = {
      before,
      response: pending,
      after: await unchangedEvidence(h.host, c.a.user.id),
    };
    return;
  }
  if (name === "peer-privacy" || name === "friendship") {
    if (name === "peer-privacy")
      await send(c.b.page.context(), h.site, "PATCH", "/v1/me", { publicProfile: false });
    else
      await send(
        c.a.page.context(),
        h.site,
        "DELETE",
        `/v1/me/friends/${c.b.user.id}`,
        undefined,
        204,
      );
    await refresh(c.a.page);
    assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
    await send(
      c.a.page.context(),
      h.site,
      "POST",
      `/v1/me/notices/${notice.id}/read`,
      undefined,
      404,
    );
    if (name === "peer-privacy")
      await send(c.b.page.context(), h.site, "PATCH", "/v1/me", { publicProfile: true });
    else await friend(c.a, c.b, h.site);
    await refresh(c.a.page);
    assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
    const saved = await unchangedEvidence(h.host, c.a.user.id);
    assert.equal(saved.display[0].read_at, null);
    h.evidence.hidden = saved;
    return;
  }
  const read = name === "owner-read";
  const gate = await hold(
    c.a.page,
    read ? `${api}/v1/me/notices/${notice.id}/read` : `${api}/v1/me/notices`,
    read ? "POST" : "GET",
    true,
  );
  try {
    await region(c.a.page)
      .getByRole("button", { name: read ? "Mark as read" : "Refresh notices", exact: true })
      .click();
    await expect.poll(gate.entered).toBe(true);
    assert.equal(gate.response().status(), read ? 204 : 200);
    const [logout] = await Promise.all([
      c.a.page.waitForResponse(
        (response) =>
          response.url() === `${api}/v1/auth/logout` && response.request().method() === "POST",
      ),
      c.a.page.getByRole("button", { name: "Sign out", exact: true }).click(),
    ]);
    await checked(logout, 204);
    await expect(c.a.page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
    const next = await signin(c.a.page, h.host, h.site, "next-owner");
    assert.notEqual(next.id, c.a.user.id);
    await gate.release();
    await settled(c.a.page);
    await expect(region(c.a.page).locator(`a[href="/u/${c.b.user.handle}"]`)).toHaveCount(0);
    await expect(
      region(c.a.page).getByRole("button", { name: "Mark as read", exact: true }),
    ).toHaveCount(0);
    await expect(
      region(c.a.page).getByRole("button", { name: "Next page", exact: true }),
    ).toHaveCount(0);
    assert.deepEqual((await send(c.a.page.context(), h.site, "GET", "/v1/me/notices")).items, []);
    const saved = await inspection(h.host, [c.a.user.id, next.id]);
    assert.equal(Boolean(saved.users[0].display[0].read_at), read);
    assert.deepEqual(saved.users[1].display, []);
    h.evidence.ownerChange = { old: c.a.user.id, current: next.id, saved };
  } finally {
    await gate.release();
  }
}

export function noticeBrowserSelection(env = {}) {
  const profiles = profileDefinitions.filter(
    ([name]) => !env.NOTICES_PROFILE || env.NOTICES_PROFILE === name,
  );
  const groups = groupNames.filter((name) => !env.NOTICES_GROUP || env.NOTICES_GROUP === name);
  assert.ok(profiles.length && groups.length, "Select known notice profiles and groups.");
  assert.ok(
    !env.NOTICES_LAYOUT_LOCALE ||
      (env.NOTICES_GROUP === "localized-layouts" &&
        noticeLayoutLocales.includes(env.NOTICES_LAYOUT_LOCALE)),
    "A focused locale needs the localized-layouts group and a known locale.",
  );
  const layoutLocales = noticeLayoutLocales.filter(
    (locale) => !env.NOTICES_LAYOUT_LOCALE || env.NOTICES_LAYOUT_LOCALE === locale,
  );
  return { profiles, groups, layoutLocales };
}

export async function runNotices(env = process.env) {
  const { profiles, groups, layoutLocales } = noticeBrowserSelection(env);
  const origins = resolveE2EOrigins(env);
  const output = path.resolve(env.NOTICES_OUTPUT ?? ".local/notices-browser");
  const allowed = [path.resolve(".local"), path.resolve("test-results")];
  assert.ok(
    allowed.some((root) => output.startsWith(root + path.sep)),
    "Use a private local proof directory.",
  );
  let ancestor = output;
  while (!(await stat(ancestor).catch(() => null))) ancestor = path.dirname(ancestor);
  const resolved = path.resolve(await realpath(ancestor), path.relative(ancestor, output));
  const repository = await realpath(".");
  const physicalRoots = [path.join(repository, ".local"), path.join(repository, "test-results")];
  assert.ok(
    physicalRoots.some((root) => resolved.startsWith(root + path.sep)),
    "The proof directory must not escape through a symbolic link.",
  );
  await mkdir(output, { recursive: true });
  const directory = path.join(output, randomUUID());
  await mkdir(directory);
  const dist = path.resolve(env.WEB_DIST_PATH ?? "apps/web/dist");
  const manifest = path.resolve(env.TEST_CONTENT_MANIFEST ?? "apps/web/public/packs/manifest.json");
  const binary = path.resolve(
    env.NOTICES_BINARY ?? path.join(env.CARGO_TARGET_DIR ?? "target", "debug/examples/notice_e2e"),
  );
  const bundle = path.resolve(env.NOTICES_BUNDLE_MANIFEST ?? ".local/bundle-sizes.json");
  const before = {
    assets: await hashes(dist),
    manifest: sha(await readFile(manifest)),
    packFiles: await hashes(path.dirname(manifest)),
    source: {},
  };
  before.source = await noticeSourceHashes();
  await assertLocalApiBuild({ dist, manifest: bundle, api });
  if (env.NOTICES_BINARY) {
    assert.ok(env.NOTICES_SOURCE_PROOF, "A fixed binary needs its checked build source proof.");
    const built = JSON.parse(await readFile(env.NOTICES_SOURCE_PROOF, "utf8"));
    assert.equal(built.schema, 1);
    assert.equal(sha(await readFile(binary)), built.binary);
    assert.deepEqual(
      before.source,
      built.source,
      "The fixed binary must match the held build inputs.",
    );
  } else
    await runNoticeBuild({
      file: "cargo",
      args: [
        ...(env.COGORE_TEST_TOOLCHAIN ? [`+${env.COGORE_TEST_TOOLCHAIN}`] : []),
        "build",
        "--locked",
        ...packBuildFlags,
        "-p",
        "cogore-api",
        "--features",
        "integration-tests",
        "--example",
        "notice_e2e",
      ],
      env: { ...env, CARGO_BUILD_JOBS: "4" },
      log: path.join(directory, "build.log"),
    });
  assert.ok((await stat(binary)).isFile());
  before.binary = sha(await readFile(binary));
  assert.deepEqual(
    await noticeSourceHashes(),
    before.source,
    "Source inputs changed during the native host build.",
  );
  await writeFile(
    path.join(directory, "compiled-source.json"),
    `${JSON.stringify({ schema: 1, binary: before.binary, source: before.source }, null, 2)}\n`,
  );
  const controller = new AbortController();
  const abort = () => controller.abort(Error("The notice browser run was interrupted."));
  process.once("SIGINT", abort);
  process.once("SIGTERM", abort);
  const report = {
    scope:
      "Real local API/native/source/current/seal/idle browser proof, with daily and weekly SMTP.",
    expected: profiles.length * groups.length,
    layoutLocales,
    serviceWorkerCases:
      groups.filter(
        (group) =>
          !["consent", "owner-list", "owner-read", "weekly-smtp", "localized-layouts"].includes(
            group,
          ),
      ).length * profiles.length,
    noServiceWorkerCases:
      groups.filter((group) =>
        ["consent", "owner-list", "owner-read", "weekly-smtp", "localized-layouts"].includes(group),
      ).length * profiles.length,
    results: [],
    cleanup: [],
    lifecycle: [],
    before,
    failures: [],
  };
  let front;
  const hostOptions = (log) => ({
    binary,
    log,
    signal: controller.signal,
    env: { ...env, TEST_API_URL: api, TEST_SITE_URL: front.url, TEST_CONTENT_MANIFEST: manifest },
  });
  try {
    front = await startNoticeOrigin(dist, directory, origins);
    assert.equal(
      sha(Buffer.from(await (await fetch(`${front.url}/packs/manifest.json`)).arrayBuffer())),
      before.manifest,
      "Web and native manifests must match.",
    );
    // These use the real host, including migrations and private cleanup.
    for (const mode of ["eof", "signal"]) {
      const host = await startNoticeHost(
        hostOptions(path.join(directory, `lifecycle-${mode}.log`)),
      );
      try {
        if (mode === "eof")
          await assert.rejects(
            startNoticeHost(hostOptions(path.join(directory, "lifecycle-occupied.log"))),
            /closed/u,
          );
      } finally {
        report.lifecycle.push({ mode, ...(await host.close(mode)) });
      }
    }
    for (const [profile, kind, options] of profiles) {
      for (const group of groups) {
        controller.signal.throwIfAborted();
        const folder = path.join(directory, `${profile}-${group}`);
        await mkdir(folder);
        let host, browser;
        const contexts = [],
          remote = [],
          browserErrors = [],
          evidence = {
            profile,
            group,
            serviceWorkerMode: [
              "consent",
              "owner-list",
              "owner-read",
              "weekly-smtp",
              "localized-layouts",
            ].includes(group)
              ? "block"
              : "allow",
          };
        const started = Date.now();
        try {
          assert.equal(sha(await readFile(binary)), before.binary);
          assert.equal(sha(await readFile(manifest)), before.manifest);
          host = await startNoticeHost(hostOptions(path.join(folder, "host.log")));
          browser = await kind.launch();
          const h = {
            host,
            site: front.url,
            directory: folder,
            evidence,
            layoutLocales,
            async anonymousPage() {
              return this.ownedPage();
            },
            async retainedPage(source, owner) {
              assert.equal((await send(source.context(), front.url, "GET", "/v1/me")).id, owner);
              const page = await this.ownedPage(await source.context().storageState());
              await page.context().addInitScript(() => {
                Reflect.deleteProperty(Object.getPrototypeOf(navigator), "serviceWorker");
              });
              return page;
            },
            async ownedPage(storageState) {
              const context = await browser.newContext({
                ...options,
                ...(storageState ? { storageState } : {}),
                serviceWorkers: "block",
              });
              contexts.push(context);
              context.on("page", (page) =>
                page.on("pageerror", (error) => browserErrors.push(error.message)),
              );
              context.on("request", (request) => {
                if (!["localhost", "127.0.0.1", "[::1]"].includes(new URL(request.url()).hostname))
                  remote.push(request.url());
              });
              await context.route(
                (url) => !["localhost", "127.0.0.1", "[::1]"].includes(url.hostname),
                (route) => route.abort("blockedbyclient"),
              );
              await context.tracing.start({ screenshots: true, snapshots: true });
              return context.newPage();
            },
            async account(suffix) {
              const viewport = profile.startsWith("mobile")
                ? { width: 390, height: 844 }
                : { width: 1440, height: 900 };
              const context = await browser.newContext({
                ...options,
                viewport,
                serviceWorkers: evidence.serviceWorkerMode,
              });
              contexts.push(context);
              if (evidence.serviceWorkerMode === "block") {
                await context.addInitScript(() => {
                  Reflect.deleteProperty(Object.getPrototypeOf(navigator), "serviceWorker");
                });
              }
              context.on("page", (page) =>
                page.on("pageerror", (error) => browserErrors.push(error.message)),
              );
              context.on("request", (request) => {
                if (!["localhost", "127.0.0.1", "[::1]"].includes(new URL(request.url()).hostname))
                  remote.push(request.url());
              });
              await context.route(
                (url) => !["localhost", "127.0.0.1", "[::1]"].includes(url.hostname),
                (route) => route.abort("blockedbyclient"),
              );
              await context.tracing.start({ screenshots: true, snapshots: true });
              let page = await context.newPage();
              // LAND-08: a guest with no signed-in marker sends no GET /v1/me.
              const guestMe = [];
              context.on("request", (request) => {
                if (request.url() === `${api}/v1/me` && request.method() === "GET")
                  guestMe.push(request.url());
              });
              await page.goto(`${front.url}/settings`);
              await page.waitForLoadState("networkidle");
              if (evidence.serviceWorkerMode === "allow") {
                await expect
                  .poll(
                    () =>
                      page.evaluate(
                        async () => (await navigator.serviceWorker.getRegistrations()).length,
                      ),
                    { timeout: 15_000 },
                  )
                  .toBeGreaterThan(0);
                // Firefox can cancel a reload of the tab that installed the worker.
                // A new tab must start under the same worker without another install.
                await page.waitForFunction(async () => {
                  const worker = (await navigator.serviceWorker.getRegistration())?.active;
                  return (
                    worker?.state === "activated" && worker === navigator.serviceWorker.controller
                  );
                });
                const installer = page;
                page = await context.newPage();
                await page.goto(`${front.url}/settings`);
                await page.waitForLoadState("networkidle");
                expect(
                  await page.evaluate(() => navigator.serviceWorker.controller?.scriptURL),
                ).toBe(`${front.url}/sw.js`);
                await installer.close();
                evidence.serviceWorkerControlled = true;
              }
              await expect(
                page.getByRole("region", { name: "Your notices", exact: true }),
              ).toHaveCount(0);
              assert.deepEqual(guestMe, []);
              return { page, user: await signin(page, host, front.url, suffix) };
            },
          };
          await runGroup(group, h);
          assert.deepEqual(remote, []);
          assert.deepEqual(browserErrors, []);
          for (const context of contexts)
            for (const page of context.pages())
              await expect(page.locator("[data-service-notice]")).toBeHidden();
          evidence.pass = true;
          evidence.seconds = (Date.now() - started) / 1000;
          report.results.push(evidence);
        } catch (error) {
          evidence.pass = false;
          evidence.error = errorText(error);
          report.results.push(evidence);
          throw error;
        } finally {
          await cleanupAll([
            [
              "evidence",
              () =>
                writeFile(
                  path.join(folder, "evidence.json"),
                  `${JSON.stringify(evidence, null, 2)}\n`,
                ),
            ],
            ...contexts.map((context, index) => [
              `trace${index}`,
              () => context.tracing.stop({ path: path.join(folder, `trace-${index}.zip`) }),
            ]),
            [
              "browser",
              async () => {
                await browser?.close();
              },
            ],
            [
              "host",
              async () => {
                if (host) report.cleanup.push({ profile, group, ...(await host.close()) });
              },
            ],
          ]);
        }
        console.log(`${profile}: ${group}: real notice API, native runs and workers pass.`);
      }
    }
    assert.equal(report.results.length, report.expected);
    assert.ok(report.results.every((value) => value.pass));
  } catch (error) {
    report.failures.push(errorText(error));
  } finally {
    try {
      await front?.close();
      report.frontdoorClosed = true;
    } catch (error) {
      report.failures.push(errorText(error));
    }
    process.removeListener("SIGINT", abort);
    process.removeListener("SIGTERM", abort);
    try {
      assert.deepEqual(await hashes(dist), before.assets);
      assert.deepEqual(await hashes(path.dirname(manifest)), before.packFiles);
      assert.equal(sha(await readFile(binary)), before.binary);
      assert.equal(sha(await readFile(manifest)), before.manifest);
      assert.deepEqual(
        await noticeSourceHashes(),
        before.source,
        "Source inputs changed during the browser proof.",
      );
      report.bytesUnchanged = true;
    } catch (error) {
      report.failures.push(errorText(error));
    }
    await writeFile(path.join(directory, "proof.json"), `${JSON.stringify(report, null, 2)}\n`);
  }
  console.log(
    JSON.stringify({
      directory,
      expected: report.expected,
      passed: report.results.filter((value) => value.pass).length,
      failures: report.failures,
    }),
  );
  if (report.failures.length) throw Error("The real Notice Settings browser proof failed.");
  return report;
}
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href)
  runNotices().catch((error) => {
    console.error(errorText(error));
    process.exitCode = 1;
  });
