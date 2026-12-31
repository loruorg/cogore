// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Standalone local service proof.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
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
const output = path.resolve(process.env.REPORT_OUTPUT ?? ".local/report-browser");
const site = localServiceSite(process.env.TEST_SITE_URL);
const api = "http://localhost:8081";
const manifest = path.resolve(
  process.env.TEST_CONTENT_MANIFEST ?? ".local/api-test-pack/manifest.json",
);
await readFile(manifest);
await readFile("apps/web/dist/s.html");
await mkdir(output, { recursive: true });
const profiles = [
  ["desktop-chromium", chromium, devices["Desktop Chrome"]],
  ["mobile-chromium", chromium, devices["Pixel 7"]],
  ["mobile-webkit", webkit, devices["iPhone 15"]],
  ["desktop-firefox", firefox, devices["Desktop Firefox"]],
].filter(([name]) => !process.env.REPORT_PROFILE || name === process.env.REPORT_PROFILE);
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
        return (await fetch(`${site}/settings/`)).status;
      } catch {
        return 0;
      }
    })
    .toBe(200);
  await assert.rejects(startHost("timeout"), /timed out/);
  await assert.rejects(startHost("invalid-json"), /invalid JSON/);
  console.log("Report readiness failure cleanup passes.");
  for (const [name, kind, options] of profiles) {
    const host = await startHost();
    let browser, context, a, b;
    try {
      a = await owner(host, "a");
      b = await owner(host, "b");
      browser = await kind.launch();
      context = await browser.newContext({ ...options, serviceWorkers: "block" });
      await context.tracing.start({ screenshots: true, snapshots: true });
      const page = await context.newPage();
      const remote = [],
        posts = [];
      context.on("request", (value) => {
        if (!["localhost", "127.0.0.1"].includes(new URL(value.url()).hostname))
          remote.push(value.url());
        if (value.url() === `${api}/v1/reports` && value.method() === "POST")
          posts.push(value.postDataJSON());
      });
      await page.goto(a.url);
      await expect(page.getByRole("button", { name: "Report profile", exact: true })).toBeVisible();
      assert.equal(posts.length, 0);
      const sharePath = `${api}/v1/shares/${a.share.id}`;
      const refresh = await holdRequest(page, sharePath);
      const report = await emailFromReport(
        page,
        host,
        `report-reader-${randomUUID()}@example.test`,
      );
      await expect.poll(refresh.entered).toBe(true);
      await expect(report.getByRole("status")).toHaveText("Checking access…");
      const reason = report.getByRole("textbox", { name: "What is wrong?", exact: true });
      const send = report.getByRole("button", { name: "Send report", exact: true });
      await reason.fill("A private reason with <tag> text.");
      await expect(send).toBeDisabled();
      assert.equal(posts.length, 0);
      await refresh.release();
      await expect(send).toBeEnabled();
      await report.getByRole("button", { name: "Cancel", exact: true }).click();
      for (const theme of ["oxblood", "white-mask"]) {
        await openSignedInSettings(page, `${site}/settings`);
        const saved = page.waitForResponse(
          (response) =>
            response.url() === `${api}/v1/me` && response.request().method() === "PATCH",
        );
        const themeButton = page.getByRole("button", {
          name: theme === "oxblood" ? "Night" : "Day",
          exact: true,
        });
        await themeButton.click();
        assert.equal((await saved).status(), 200);
        await expect(themeButton).toHaveAttribute("aria-pressed", "true");
        await page.goto(a.url);
        await expect(page.locator('.share-page a[href="/settings"]')).toBeVisible();
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        await page.getByRole("button", { name: "Report profile", exact: true }).click();
        await reason.fill("A private reason with <tag> text.");
        await motionDone(page);
        const violations = (
          await new AxeBuilder({ page })
            .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
            .analyze()
        ).violations;
        assert.deepEqual(violations, []);
        const boxes = await report.locator("button, textarea").evaluateAll((nodes) =>
          nodes.map((node) => ({
            width: node.getBoundingClientRect().width,
            height: node.getBoundingClientRect().height,
          })),
        );
        assert.ok(boxes.every((box) => box.height >= 44 && box.width >= 44));
        await page.screenshot({ path: path.join(output, `${name}-${theme}.png`), fullPage: true });
        if (theme === "oxblood")
          await report.getByRole("button", { name: "Cancel", exact: true }).click();
      }
      await reason.fill("x".repeat(1001));
      await send.click();
      await expect(report.getByRole("alert")).toHaveText(
        "Enter a reason with 1 to 1,000 characters.",
      );
      assert.equal(posts.length, 0);
      const privateReason = "This profile repeats an unwanted message. Keep this reason private.";
      await reason.fill(privateReason);
      const fail = async (route) =>
        route.fulfill({
          status: 503,
          contentType: "application/problem+json",
          headers: {
            "Access-Control-Allow-Origin": site,
            "Access-Control-Allow-Credentials": "true",
          },
          body: JSON.stringify({ detail: "Local failure fixture" }),
        });
      await page.route(`${api}/v1/reports`, fail);
      await send.click();
      await expect(report.getByRole("alert")).toHaveText(
        "The report could not be sent. Your reason is still here. Try again.",
      );
      await expect(reason).toHaveValue(privateReason);
      assert.equal((await host.send({ type: "inspect" })).reports.length, 0);
      await page.unroute(`${api}/v1/reports`, fail);
      await context.setOffline(true);
      await page.evaluate(() => window.dispatchEvent(new Event("offline")));
      await expect(send).toBeDisabled();
      await expect(reason).toHaveValue(privateReason);
      await context.setOffline(false);
      await page.evaluate(() => window.dispatchEvent(new Event("online")));
      await expect(send).toBeEnabled();
      const delayed = await holdRequest(page, `${api}/v1/reports`);
      await send.click();
      await expect.poll(delayed.entered).toBe(true);
      await expect(report.getByRole("button", { name: "Sending…", exact: true })).toBeDisabled();
      await expect(reason).toBeDisabled();
      await report.locator("form").evaluate((form) => {
        form.requestSubmit();
        form.requestSubmit();
      });
      assert.equal(posts.length, 2, "Only the failed request and one pending request exist.");
      await delayed.release();
      const received = page.getByRole("dialog", { name: "Report received", exact: true });
      await expect(received).toBeVisible();
      const close = received.getByRole("button", { name: "Close", exact: true });
      await expect(close).toBeFocused();
      let state = await host.send({ type: "inspect" });
      assert.equal(state.reports.length, 1);
      assert.equal(state.reports[0].subjectId, a.user.id);
      assert.equal(state.reports[0].reason, privateReason);
      const reportId = state.reports[0].id;
      for (let tick = 0; tick < 20; tick++) {
        const reply = await host.send({ type: "tick" });
        if (!reply.worked) break;
      }
      state = await host.send({ type: "inspect" });
      assert.equal(state.reports[0].details.triage.reason, "private_identity");
      assert.equal(state.reports[0].details.triage.action, "review");
      assert.equal(state.reports[0].details.triage.target.id, a.user.id);
      assert.equal(state.providerCalls, 0);
      assert.equal(
        state.jobs.filter((job) => job.payload.reportId === reportId && job.status === "done")
          .length,
        1,
      );
      const firstRecord = JSON.stringify(state.reports[0]);
      await host.send({ type: "tick" });
      assert.equal(JSON.stringify((await host.send({ type: "inspect" })).reports[0]), firstRecord);
      for (const url of [sharePath, `${api}/v1/profiles/${a.user.handle}`, a.url]) {
        const response = await context.request.get(url);
        assert.equal(response.status(), 200);
        assert.ok(!(await response.text()).includes(privateReason));
      }
      assert.equal((await context.request.get(`${api}/v1/admin/moderation`)).status(), 403);
      await close.click();
      await expect(page.getByRole("button", { name: "Report profile", exact: true })).toBeFocused();
      await page.getByRole("button", { name: "Report profile", exact: true }).click();
      await expect(reason).toHaveValue("");
      await reason.fill("An old account draft must not cross sign-out.");
      const settings = await context.newPage();
      await settings.goto(`${site}/settings`);
      await settings
        .locator("#account")
        .getByRole("button", { name: "Sign out", exact: true })
        .click();
      await expect(report.getByRole("alert")).toHaveText(
        "The account changed. Open the report again.",
      );
      await expect(reason).toHaveValue("");
      await expect(send).toBeDisabled();
      await settings.close();
      await report.getByRole("button", { name: "Cancel", exact: true }).click();
      // A genuine second checked profile response cannot retarget the first draft.
      const swapped = await holdRequest(page, sharePath, `${api}/v1/shares/${b.share.id}`);
      await emailFromReport(page, host, `report-retarget-${randomUUID()}@example.test`);
      await expect.poll(swapped.entered).toBe(true);
      await reason.fill("This reason belongs to the original profile only.");
      await swapped.release();
      await expect(report.getByRole("alert")).toHaveText("This content is no longer available.");
      await expect(send).toBeDisabled();
      await report.locator("form").evaluate((form) => form.requestSubmit());
      assert.equal(posts.length, 2);
      await report.getByRole("button", { name: "Cancel", exact: true }).click();
      await page.goto(a.url);
      await page.getByRole("button", { name: "Report profile", exact: true }).click();
      await reason.fill("Access must be checked again by the service.");
      assert.equal(
        (await a.client.patch("/v1/me", { data: { publicProfile: false } })).status(),
        200,
      );
      await send.click();
      await expect(report.getByRole("alert")).toHaveText("This content is no longer available.");
      assert.equal((await host.send({ type: "inspect" })).reports.length, 1);
      assert.equal((await context.request.get(a.url)).status(), 404);
      assert.equal((await context.request.get(`${site}/embed/${a.share.id}`)).status(), 404);
      assert.equal(
        (await a.client.patch("/v1/me", { data: { publicProfile: true } })).status(),
        200,
      );
      await page.goto(`${site}/embed/${a.share.id}`);
      await expect(page.getByRole("button", { name: "Report profile", exact: true })).toHaveCount(
        0,
      );
      let recovery = "explicitly CDP-only";
      if (kind === chromium) {
        const fresh = await browser.newContext({ ...options, serviceWorkers: "block" });
        await fresh.tracing.start({ screenshots: true, snapshots: true });
        let passkeyPage;
        try {
          passkeyPage = await fresh.newPage();
          const cdp = await fresh.newCDPSession(passkeyPage);
          await cdp.send("WebAuthn.enable");
          await cdp.send("WebAuthn.addVirtualAuthenticator", {
            options: {
              protocol: "ctap2",
              ctap2Version: "ctap2_1",
              transport: "internal",
              hasResidentKey: true,
              hasUserVerification: true,
              isUserVerified: true,
              automaticPresenceSimulation: true,
            },
          });
          await passkeyPage.goto(a.url);
          await expect(
            passkeyPage.getByRole("button", { name: "Report profile", exact: true }),
          ).toBeVisible();
          const pending = await holdRequest(passkeyPage, sharePath);
          await passkeyPage.getByRole("button", { name: "Report profile", exact: true }).click();
          await passkeyPage.getByRole("button", { name: "Sign in to report", exact: true }).click();
          await passkeyPage.getByRole("button", { name: "Use a passkey", exact: true }).click();
          await passkeyPage.getByRole("button", { name: "Create passkey", exact: true }).click();
          // A new account answers the age question before the passkey is made.
          await passkeyPage
            .getByRole("checkbox", { name: "I am 16 or older.", exact: true })
            .check();
          await passkeyPage
            .getByRole("button", { name: "Create on this device", exact: true })
            .click();
          const codes = passkeyPage.getByRole("dialog", {
            name: "Save recovery codes",
            exact: true,
          });
          await expect(codes.locator("li")).toHaveCount(10, { timeout: 15_000 });
          await expect.poll(pending.entered).toBe(true);
          await expect(codes).toBeVisible();
          await codes.getByRole("button", { name: "I saved the codes", exact: true }).click();
          const resumed = passkeyPage.getByRole("dialog", { name: "Report content", exact: true });
          await expect(resumed.getByRole("status")).toHaveText("Checking access…");
          await expect(
            resumed.getByRole("button", { name: "Send report", exact: true }),
          ).toBeDisabled();
          await pending.release();
          await expect(
            resumed.getByRole("button", { name: "Send report", exact: true }),
          ).toBeEnabled();
          await resumed.getByRole("button", { name: "Cancel", exact: true }).click();
          assert.equal((await host.send({ type: "inspect" })).reports.length, 1);
          recovery = "ten first-factor codes remain visible during the checked-target refresh";
          await fresh.tracing.stop({ path: path.join(output, `${name}-passkey-trace.zip`) });
        } catch (error) {
          await Promise.allSettled([...heldRoutes].map((release) => release()));
          await fresh.tracing
            .stop({ path: path.join(output, `${name}-passkey-failed-trace.zip`) })
            .catch(() => {});
          await passkeyPage
            ?.screenshot({ path: path.join(output, `${name}-passkey-failed.png`), fullPage: true })
            .catch(() => {});
          throw error;
        } finally {
          await fresh.close();
        }
      }
      assert.deepEqual(remote, []);
      await context.tracing.stop({ path: path.join(output, `${name}-trace.zip`) });
      results.push({
        profile: name,
        pass: true,
        reportCount: 1,
        providerCalls: 0,
        recovery,
        themes: ["oxblood", "white-mask"],
        touchTargets: "44px minimum",
        privacy: "reason stays private; profile access checked on submit",
        retry: "failed, offline and delayed requests",
        retarget: "old draft cannot change subject",
        cleanup: true,
      });
      console.log(
        `${name}: real profile report, private worker record, retry, target/account binding and modal checks pass.`,
      );
    } catch (error) {
      await Promise.allSettled([...heldRoutes].map((release) => release()));
      if (context) {
        await context.tracing
          .stop({ path: path.join(output, `${name}-failed-trace.zip`) })
          .catch(() => {});
        await context
          .pages()[0]
          ?.screenshot({ path: path.join(output, `${name}-failed.png`), fullPage: true })
          .catch(() => {});
      }
      throw error;
    } finally {
      await context?.close();
      await browser?.close();
      await a?.client.dispose();
      await b?.client.dispose();
      await host.stop();
    }
  }
  await writeFile(
    path.join(output, "result.json"),
    `${JSON.stringify({ pass: true, profiles: results }, null, 2)}\n`,
  );
} finally {
  front.stdin.end();
  assert.equal(await frontExited, 0);
}
