// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Standalone local service proof.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { createInterface } from "node:readline";
import AxeBuilder from "@axe-core/playwright";
import { chromium, devices, expect, firefox, webkit } from "@playwright/test";
import { answerAge } from "./support/age.mjs";
import { assertLocalApiBuild } from "./support/local-api-build.mjs";
import { decodeTextParts } from "./support/mime.mjs";
import { motionDone } from "./support/motion-done.mjs";
import { fixedServiceHost, localServiceSite } from "./support/service-inputs.mjs";

const root = path.resolve(".");
const output = path.resolve(process.env.REMINDER_OUTPUT ?? ".local/reminder-browser");
const site = localServiceSite(process.env.TEST_SITE_URL);
const api = "http://localhost:8081";
const noticeMessages = Object.fromEntries(
  await Promise.all(
    ["en", "fr"].map(async (locale) => [
      locale,
      JSON.parse(await readFile(`packages/i18n/messages/${locale}.json`, "utf8")),
    ]),
  ),
);
const manifest = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? ".local/api-test-pack/manifest.json",
);
await readFile(manifest);
await readFile("apps/web/dist/settings.html");
await mkdir(output, { recursive: true });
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
].filter(([name]) => !process.env.REMINDER_PROFILE || name === process.env.REMINDER_PROFILE);
assert.ok(profiles.length, "Select a known browser profile.");
async function command(file, args, env = process.env) {
  const child = spawn(file, args, { cwd: root, env, stdio: "inherit" });
  const code = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", resolve);
  });
  assert.equal(code, 0, `${file} must pass`);
}
async function axeViolations(page, selector) {
  await motionDone(page);
  let timer;
  const builder = new AxeBuilder({ page });
  if (selector) builder.include(selector);
  try {
    const result = await Promise.race([
      builder.analyze(),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error("Axe did not finish within 15 seconds.")), 15_000);
      }),
    ]);
    return result.violations;
  } finally {
    clearTimeout(timer);
  }
}
// A held route must finish before it is removed or its page closes.
async function holdRequest(page, url, method) {
  let release, failure, finished;
  let calls = 0;
  const active = new Set();
  const wait = new Promise((resolve) => {
    release = resolve;
  });
  const handler = async (route) => {
    if (route.request().method() !== method) return route.fallback();
    calls++;
    const task = (async () => {
      await wait;
      await route.continue();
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
    entered: () => calls > 0,
    calls: () => calls,
    release() {
      if (!finished)
        finished = (async () => {
          release();
          await Promise.allSettled([...active]);
          await page.unroute(url, handler);
          if (failure) throw failure;
        })();
      return finished;
    },
  };
}
const fixedBinary = await fixedServiceHost(process.env, "REMINDER");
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
      "reminder_e2e",
    ],
    { ...process.env, CARGO_BUILD_JOBS: "4" },
  );
const binary =
  fixedBinary ??
  path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "debug/examples/reminder_e2e");
async function startHost(fault) {
  const child = spawn(binary, [], {
    cwd: root,
    env: {
      ...process.env,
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
      pending?.reject(Error(`Reminder host exited (${code}).`));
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
      next?.reject(Error("The reminder host returned invalid JSON."));
    }
  });
  function next() {
    if (queue.length) return Promise.resolve(queue.shift());
    if (ended) return Promise.reject(Error("The reminder host stopped."));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => {
          pending = undefined;
          reject(Error("The reminder host timed out."));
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
    assert.match(ready.database, /^cogore_reminder_e2e_[0-9a-f]{32}$/);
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
const profileCleanup = [];
const startupCleanup = { timeout: false, invalidJson: false };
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
  console.log("Readiness timeout and invalid JSON: child, database and namespace cleanup pass.");
  for (const [name, kind, options] of profiles) {
    const host = await startHost();
    let browser, context, page;
    try {
      browser = await kind.launch();
      // Error injection must reach the page request in every engine. PWA behavior has its own suite.
      const viewport = name.startsWith("mobile")
        ? { width: 390, height: 844 }
        : { width: 1440, height: 900 };
      context = await browser.newContext({ ...options, viewport, serviceWorkers: "block" });
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (!["localhost", "127.0.0.1", "[::1]"].includes(url.hostname))
          return route.abort("blockedbyclient");
        return route.continue();
      });
      await context.tracing.start({ screenshots: true, snapshots: true });
      page = await context.newPage();
      const remote = [];
      page.on("request", (request) => {
        if (!["localhost", "127.0.0.1"].includes(new URL(request.url()).hostname))
          remote.push(request.url());
      });
      await page.goto(`${site}/settings`);
      await expect(page.getByRole("heading", { name: "Notifications", exact: true })).toHaveCount(
        0,
      );
      const email = `reminder-${randomUUID()}@example.test`;
      await page.getByRole("button", { name: "Sign in", exact: true }).click();
      const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
      await sheet.getByRole("textbox", { name: "Email", exact: true }).fill(email);
      await sheet.getByRole("button", { name: "Send code", exact: true }).click();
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
      await sheet.getByRole("textbox", { name: "Six-digit code" }).fill(code);
      await answerAge(page);
      await expect(sheet).not.toBeVisible();
      const section = page.locator("#notifications");
      const settingsStatus = section.locator(":scope > [role='status']");
      await expect(
        section.getByRole("heading", { name: "Notifications", exact: true }),
      ).toBeVisible();
      const checkbox = section.locator('input[name="dailyReminder"]');
      const timezoneControl = section.locator('select[name="reminderTimezone"]');
      const languageControl = section.locator('select[name="reminderLanguage"]');
      async function currentNoticeWords() {
        const locale = await languageControl.inputValue();
        assert.ok(noticeMessages[locale], "The notice test must use a checked language.");
        await expect(section).toHaveAttribute("lang", locale);
        return noticeMessages[locale];
      }
      async function checkNoticeLabels() {
        const words = await currentNoticeWords();
        await expect(checkbox).toHaveAccessibleName(words["settings.notifications.daily"]);
        await expect(timezoneControl).toHaveAccessibleName(
          words["settings.notifications.timezone"],
        );
        await expect(languageControl).toHaveAccessibleName(
          words["settings.notifications.language"],
        );
        return words;
      }
      await checkNoticeLabels();
      await expect(checkbox).not.toBeChecked();
      await expect(section.getByText(email, { exact: true })).toBeVisible();
      let state = await host.send({ type: "inspect" });
      assert.equal(state.users.length, 1);
      assert.equal(state.users[0].verified, true);
      assert.equal(state.users[0].email, email);
      async function save(action, enable = false) {
        const [response] = await Promise.all([
          page.waitForResponse(
            (response) =>
              response.url() ===
                (enable ? `${api}/v1/me/notices/dailyReminder/enable` : `${api}/v1/me`) &&
              response.request().method() === (enable ? "POST" : "PATCH"),
          ),
          action(),
        ]);
        assert.equal(response.status(), 200);
        await expect(settingsStatus).toHaveText(
          (await checkNoticeLabels())["settings.notifications.saved"],
        );
      }
      await save(() => timezoneControl.selectOption("UTC"));
      await save(() => languageControl.selectOption("fr"));
      const patchFailure = async (route) => {
        if (route.request().method() !== "PATCH") return route.fallback();
        return route.fulfill({
          status: 503,
          contentType: "application/problem+json",
          headers: {
            "Access-Control-Allow-Origin": site,
            "Access-Control-Allow-Credentials": "true",
          },
          body: JSON.stringify({ detail: "The test preference save failed. Try again." }),
        });
      };
      await page.route(`${api}/v1/me`, patchFailure);
      await timezoneControl.selectOption("Europe/Paris");
      await expect(section.getByRole("alert")).toHaveText(
        "The test preference save failed. Try again.",
      );
      await expect(timezoneControl).toHaveValue("UTC");
      await expect(checkbox).toBeEnabled();
      assert.equal((await host.send({ type: "inspect" })).users[0].prefs.timezone, "UTC");
      await page.unroute(`${api}/v1/me`, patchFailure);
      await save(() => timezoneControl.selectOption("Europe/Paris"));
      await save(() => timezoneControl.selectOption("UTC"));
      // A failed save must restore the prior value and leave the real account unchanged.
      const prefsBeforeFailedEnable = (await host.send({ type: "inspect" })).users[0].prefs;
      const failedSave = async (route) => {
        if (route.request().method() !== "POST") return route.fallback();
        await route.fulfill({
          status: 503,
          contentType: "application/problem+json",
          headers: {
            "Access-Control-Allow-Origin": site,
            "Access-Control-Allow-Credentials": "true",
          },
          body: JSON.stringify({ detail: "The test service is unavailable. Try again." }),
        });
      };
      await page.route(`${api}/v1/me/notices/dailyReminder/enable`, failedSave);
      await checkbox.click();
      await expect(section.getByRole("alert")).toHaveText(
        "The test service is unavailable. Try again.",
      );
      await expect(checkbox).not.toBeChecked();
      await expect(checkbox).toBeEnabled();
      assert.deepEqual(
        (await host.send({ type: "inspect" })).users[0].prefs,
        prefsBeforeFailedEnable,
      );
      await page.unroute(`${api}/v1/me/notices/dailyReminder/enable`, failedSave);
      // Keep the actual retry in flight. The new value must stay visible until its response.
      const delayedSave = await holdRequest(
        page,
        `${api}/v1/me/notices/dailyReminder/enable`,
        "POST",
      );
      try {
        await save(async () => {
          await checkbox.check();
          await expect.poll(delayedSave.entered).toBe(true);
          await expect(checkbox).toBeChecked();
          await expect(checkbox).toBeDisabled();
          await expect(timezoneControl).toBeDisabled();
          await expect(languageControl).toBeDisabled();
          await expect(settingsStatus).toHaveText(
            (await currentNoticeWords())["settings.notifications.saving"],
          );
          assert.deepEqual(
            (await host.send({ type: "inspect" })).users[0].prefs,
            prefsBeforeFailedEnable,
          );
          await delayedSave.release();
        }, true);
      } finally {
        await delayedSave.release();
      }
      await page.reload();
      await expect(checkbox).toBeChecked();
      await expect(timezoneControl).toHaveValue("UTC");
      await expect(languageControl).toHaveValue("fr");
      state = await host.send({ type: "inspect" });
      assert.equal(state.users[0].prefs.dailyReminder, true);
      assert.equal(state.users[0].prefs.timezone, "UTC");
      assert.equal(state.users[0].locale, "fr");
      const touchTargets = [];
      for (const theme of ["Night", "Day"]) {
        await page.getByRole("button", { name: theme, exact: true }).click();
        await expect(page.getByRole("status", { name: "Settings status" })).toHaveText(
          "Settings saved and synced.",
        );
        await section.scrollIntoViewIfNeeded();
        for (const target of [
          timezoneControl,
          languageControl,
          ...(await section.locator("label.check-row").all()),
        ]) {
          const box = await target.boundingBox();
          assert.ok(box);
          touchTargets.push({ theme, height: box.height, width: box.width });
          // Firefox can report 43.999969 for an exact 44px box after scrolling.
          assert.ok(
            Math.round(box.height * 1000) / 1000 >= 44,
            `Settings control height is ${box.height}; need 44 CSS px.`,
          );
          assert.ok(
            Math.round(box.width * 1000) / 1000 >= 44,
            `Settings control width is ${box.width}; need 44 CSS px.`,
          );
        }
        assert.equal(
          await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
          true,
          "Notification settings must fit the viewport.",
        );
        const violations = await axeViolations(page, "#notifications");
        assert.deepEqual(violations, [], "There must be zero Axe violations of any impact.");
        await section.screenshot({
          path: path.join(output, `${name}-${theme.replaceAll(" ", "-")}.png`),
        });
      }
      await host.send({ type: "advance", seconds: 60 });
      await host.send({ type: "schedule" });
      assert.equal((await host.send({ type: "tick" })).worked, true);
      assert.equal(
        (await host.send({ type: "inspect" })).jobs.filter((job) => job.payload.type === "send")
          .length,
        1,
      );
      assert.equal((await host.send({ type: "tick" })).worked, true);
      state = await host.send({ type: "inspect" });
      const reminders = () => state.letters.filter((letter) => letter.includes("/daily/"));
      assert.equal(reminders().length, 1);
      const letter = reminders()[0];
      assert.ok(letter.includes(email));
      const decodedParts = decodeTextParts(letter);
      const fr = JSON.parse(await readFile("packages/i18n/messages/fr.json", "utf8"));
      const subject = letter
        .replace(/\r?\n[\t ]+/g, " ")
        .match(/^Subject: (.+)$/m)?.[1]
        ?.replace(/\?=\s+(?==\?)/g, "?=")
        ?.replace(/=\?utf-8\?([bq])\?(.*?)\?=/gi, (_, encoding, text) =>
          encoding.toLowerCase() === "b"
            ? Buffer.from(text, "base64").toString("utf8")
            : Buffer.from(
                text
                  .replaceAll("_", " ")
                  .replace(/=([0-9A-F]{2})/gi, (_, hex) =>
                    String.fromCharCode(Number.parseInt(hex, 16)),
                  ),
                "latin1",
              ).toString("utf8"),
        );
      assert.equal(subject?.trim(), fr["email.daily.subject"]);
      for (const part of decodedParts) {
        assert.ok(part.text.includes(fr["email.daily.play"]));
        assert.ok(part.text.includes(fr["email.daily.settings"]));
        assert.ok(part.text.includes(`${site}/fr/daily/1`));
        assert.ok(part.text.includes(`${site}/fr/settings`));
      }
      assert.equal(
        state.jobs.find((job) => job.payload.type === "send").payload.deliveryStatus,
        "complete",
      );
      await host.send({ type: "schedule" });
      assert.equal((await host.send({ type: "tick" })).worked, false);
      assert.equal((await host.send({ type: "tick" })).worked, false);
      function unsubscribeUrl(value) {
        const unfolded = value.replace(/\r?\n[\t ]+/g, "");
        const url = unfolded.match(/^List-Unsubscribe: <([^>]+)>$/m)?.[1];
        assert.ok(url?.startsWith(`${api}/v1/unsubscribe/v1.`));
        assert.match(unfolded, /^List-Unsubscribe-Post: List-Unsubscribe=One-Click$/m);
        return url;
      }
      const firstLink = unsubscribeUrl(letter);
      for (const part of decodedParts)
        assert.ok(part.text.includes(fr["email.dailyReminder.unsubscribe"]));
      for (let day = 2; day <= 3; day++) {
        await host.send({ type: "advance", seconds: 86400 });
        await host.send({ type: "schedule" });
        assert.equal((await host.send({ type: "tick" })).worked, true);
        assert.equal((await host.send({ type: "tick" })).worked, true);
        state = await host.send({ type: "inspect" });
        assert.equal(reminders().length, day);
        unsubscribeUrl(reminders()[day - 1]);
      }
      // Keep a second normal Settings page at the earlier checked value.
      const staleTab = await context.newPage();
      await staleTab.goto(`${site}/settings`);
      const staleCheckbox = staleTab
        .locator("#notifications")
        .locator('input[name="dailyReminder"]');
      await expect(staleCheckbox).toBeChecked();
      await expect(staleCheckbox).toBeEnabled();
      const anonymous = await browser.newContext({
        ...options,
        viewport,
        javaScriptEnabled: false,
        serviceWorkers: "block",
      });
      await anonymous.route("**/*", (route) => {
        const url = new URL(route.request().url());
        return ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)
          ? route.continue()
          : route.abort("blockedbyclient");
      });
      const confirmation = await anonymous.newPage();
      const confirmationLocales = [];
      for (const locale of ["en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko"]) {
        const texts = JSON.parse(await readFile(`packages/i18n/messages/${locale}.json`, "utf8"));
        const tag = locale === "zh" ? "zh-Hans" : locale === "pt" ? "pt-BR" : locale;
        await anonymous.setExtraHTTPHeaders({ "Accept-Language": locale });
        const response = await confirmation.goto(firstLink);
        assert.equal(response.status(), 200);
        assert.equal(response.headers()["content-language"], tag);
        await expect(confirmation.locator("html")).toHaveAttribute("lang", tag);
        await expect(confirmation).toHaveTitle(
          `${texts["email.dailyReminder.unsubscribe"]} | Cogore`,
        );
        await expect(
          confirmation.getByRole("heading", {
            name: texts["email.dailyReminder.unsubscribe"],
            exact: true,
          }),
        ).toBeVisible();
        await expect(confirmation.locator("main > p")).toHaveText(
          texts["email.unsubscribe.confirm"],
        );
        await expect(
          confirmation.getByRole("button", {
            name: texts["email.dailyReminder.unsubscribe"],
            exact: true,
          }),
        ).toBeVisible();
        await expect(confirmation.locator("script")).toHaveCount(0);
        confirmationLocales.push({ locale, tag, pass: true, javaScriptEnabled: false });
      }
      const confirmationLayouts = [];
      // Axe needs its own JavaScript. The server document still has no script;
      // all 11 real content checks and the submitted form use the disabled context.
      const layoutContext = await browser.newContext({
        ...options,
        viewport: { width: 390, height: 844 },
        javaScriptEnabled: true,
        serviceWorkers: "block",
      });
      await layoutContext.route("**/*", (route) => {
        const url = new URL(route.request().url());
        return ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)
          ? route.continue()
          : route.abort("blockedbyclient");
      });
      const layout = await layoutContext.newPage();
      try {
        for (const locale of ["de", "ru", "en-XA"]) {
          await layoutContext.setExtraHTTPHeaders({
            "Accept-Language": locale === "en-XA" ? "en" : locale,
          });
          // This is a test-only text expansion. No route publishes en-XA.
          const pseudo = async (route) => {
            const response = await route.fetch();
            const html = (await response.text())
              .replaceAll("Stop reminders", "[Šţöþ ŕéḿîñðéŕš ··········]")
              .replaceAll(
                "Use the button to stop these email messages.",
                "[Ûšé ţĥé ƀûţţöñ ţö šţöþ ţĥéšé éḿåîļ ḿéššåĝéš ·················]",
              )
              .replace('<html lang="en">', '<html lang="en-XA">');
            await route.fulfill({ response, body: html });
          };
          if (locale === "en-XA") await layout.route(firstLink, pseudo);
          try {
            await layout.setViewportSize({ width: 390, height: 844 });
            await layout.goto(firstLink);
            await expect(layout.locator("script")).toHaveCount(0);
            for (const colorScheme of ["dark", "light"]) {
              await layout.emulateMedia({ colorScheme });
              const button = layout.getByRole("button");
              const box = await button.boundingBox();
              assert.ok(box && box.height >= 44 && box.width >= 44);
              assert.equal(
                await layout.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
                true,
              );
              const violations = await axeViolations(layout);
              assert.deepEqual(violations, [], "All confirmation Axe checks must pass.");
              await layout.screenshot({
                path: path.join(output, `${name}-unsubscribe-${locale}-${colorScheme}.png`),
                fullPage: true,
              });
              confirmationLayouts.push({
                locale,
                colorScheme,
                viewport: { width: 390, height: 844 },
                violations: 0,
                button: { width: box.width, height: box.height },
              });
            }
          } finally {
            if (locale === "en-XA") await layout.unroute(firstLink, pseudo);
          }
        }
      } finally {
        await layoutContext.close();
      }
      await anonymous.setExtraHTTPHeaders({ "Accept-Language": "en" });
      await confirmation.setViewportSize(viewport);
      await confirmation.goto(firstLink);
      assert.deepEqual(await anonymous.cookies(), []);
      assert.equal((await anonymous.request.head(firstLink)).status(), 200);
      assert.equal((await host.send({ type: "inspect" })).users[0].prefs.dailyReminder, true);
      const heldPatch = await holdRequest(page, `${api}/v1/me`, "PATCH");
      try {
        const savedPatch = page.waitForResponse(
          (response) =>
            response.url() === `${api}/v1/me` && response.request().method() === "PATCH",
        );
        await languageControl.selectOption("en");
        await expect.poll(heldPatch.entered).toBe(true);
        const [stopped] = await Promise.all([
          confirmation.waitForResponse(
            (response) => response.url() === firstLink && response.request().method() === "POST",
          ),
          // The form POST answers 204: the page stays, so no navigation finishes.
          confirmation
            .getByRole("button", { name: "Stop reminders", exact: true })
            .click({ noWaitAfter: true }),
        ]);
        assert.equal(stopped.status(), 204);
        assert.equal(stopped.request().headers().cookie, undefined);
        assert.equal(stopped.request().headers()["x-cogore-csrf"], undefined);
        assert.equal((await host.send({ type: "inspect" })).users[0].prefs.dailyReminder, false);
        await heldPatch.release();
        assert.equal((await savedPatch).status(), 200);
        await expect(checkbox).not.toBeChecked();
        await expect(checkbox).toBeEnabled();
      } finally {
        await heldPatch.release();
      }
      // A later explicit disable in the other page makes the pending enable stale.
      const enableUrl = `${api}/v1/me/notices/dailyReminder/enable`;
      const heldEnable = await holdRequest(page, enableUrl, "POST");
      try {
        const pendingEnable = page.waitForResponse(
          (response) => response.url() === enableUrl && response.request().method() === "POST",
        );
        await checkbox.check();
        await expect.poll(heldEnable.entered).toBe(true);
        const [disabled] = await Promise.all([
          staleTab.waitForResponse(
            (response) =>
              response.url() === `${api}/v1/me` && response.request().method() === "PATCH",
          ),
          staleCheckbox.uncheck(),
        ]);
        assert.equal(disabled.status(), 200);
        await heldEnable.release();
        assert.equal((await pendingEnable).status(), 409);
        await expect(section.getByRole("alert")).toHaveText(
          "The notice setting changed. Load it and try again.",
        );
        await expect(checkbox).not.toBeChecked();
        await expect(checkbox).toBeEnabled();
        assert.equal(heldEnable.calls(), 1);
        assert.equal((await host.send({ type: "inspect" })).users[0].prefs.dailyReminder, false);
      } finally {
        await heldEnable.release();
      }
      await save(() => checkbox.check(), true);
      for (const link of [firstLink, unsubscribeUrl(reminders()[1])]) {
        assert.equal(
          (await anonymous.request.post(link, { data: "List-Unsubscribe=One-Click" })).status(),
          204,
        );
      }
      assert.equal((await host.send({ type: "inspect" })).users[0].prefs.dailyReminder, true);
      await anonymous.close();
      await staleTab.close();
      await page.reload();
      await expect(checkbox).toBeChecked();
      // A real queued send must recheck the opt-out written through Settings.
      await host.send({ type: "advance", seconds: 86400 });
      await host.send({ type: "schedule" });
      assert.equal((await host.send({ type: "tick" })).worked, true);
      await save(() => checkbox.uncheck());
      await page.reload();
      await expect(checkbox).not.toBeChecked();
      assert.equal((await host.send({ type: "tick" })).worked, true);
      state = await host.send({ type: "inspect" });
      assert.equal(state.users[0].prefs.dailyReminder, false);
      assert.equal(state.jobs.filter((job) => job.payload.deliveryStatus === "skipped").length, 1);
      assert.equal(reminders().length, 3);
      await host.send({ type: "schedule" });
      assert.equal((await host.send({ type: "tick" })).worked, false);
      // A changed verification state is a private fixture input, not an API bypass.
      await save(() => checkbox.check(), true);
      await host.send({ type: "unverify", email });
      await page.reload();
      await expect(checkbox).toBeChecked();
      await expect(
        section.getByText((await currentNoticeWords())["settings.notifications.unverified"]),
      ).toBeVisible();
      await host.send({ type: "advance", seconds: 86400 });
      await host.send({ type: "schedule" });
      assert.equal((await host.send({ type: "tick" })).worked, true);
      assert.equal((await host.send({ type: "tick" })).worked, false);
      state = await host.send({ type: "inspect" });
      assert.equal(reminders().length, 3);
      assert.equal(state.jobs.filter((job) => job.payload.type === "send").length, 4);
      await save(() => checkbox.uncheck());
      await expect(checkbox).toBeDisabled();
      assert.deepEqual(remote, []);
      results.push({
        profile: name,
        pass: true,
        delivered: 3,
        firstOfThreeLinks: true,
        sessionlessGetHeadPost: true,
        staleSettingsSave: true,
        staleExplicitEnable: true,
        noEnableRetry: true,
        suppressedQueued: 1,
        unverifiedSuppressed: true,
        duplicateSends: 0,
        locale: "fr",
        failedSaveRollback: true,
        failedPartialPrefsRollback: true,
        noScriptConfirmation: true,
        confirmationLocales,
        confirmationLayouts,
        viewport,
        delayedSave: true,
        touchTargets,
      });
      console.log(`${name}: Settings, API, worker and local SMTP pass.`);
    } catch (error) {
      await page?.screenshot({ path: path.join(output, `${name}-failure.png`), fullPage: true });
      throw error;
    } finally {
      try {
        await context?.tracing.stop({ path: path.join(output, `${name}-trace.zip`) });
      } finally {
        try {
          await browser?.close();
        } finally {
          await host.stop();
          profileCleanup.push({ profile: name, databaseRemoved: true, namespaceRemoved: true });
        }
      }
      const result = results.find((result) => result.profile === name);
      if (result) result.cleanup = true;
    }
  }
} finally {
  front.kill("SIGTERM");
  await frontExited;
  await writeFile(
    path.join(output, "result.json"),
    JSON.stringify({ apiBuild, startupCleanup, profileCleanup, results }, null, 2),
  );
}
assert.equal(results.length, profiles.length);
