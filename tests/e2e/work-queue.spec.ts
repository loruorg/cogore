import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import type { BoardSnapshot } from "../../packages/schema/src/index";
import { houseThemes } from "../../packages/ui/src/themes";
import {
  activate,
  changeQueue,
  corruptDraftHint,
  expectQueueProps,
  exportQueueBoard,
  inspectQueue,
  nextQueueStage,
  openQueue,
  passQueueStages,
  progressRows,
  queueChallenge,
  queueFirstHint,
  queueHint,
  queueMessages,
  queueNaive,
  queueOfflineOrigin,
  queueProps,
  queueReference,
  queueStage,
  queueUrl,
  queueWords,
  replaceProgress,
  startQueue,
  testQueue,
} from "./support/work-queue";

const words = queueWords(),
  messages = queueMessages();
const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];

test("Work queue runs six failing and repaired designs, carries each pass, and keeps one final result", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [],
    accountRuns: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("request", (request) => {
    if (/\/v1\/runs(?:\?|$)/.test(request.url())) accountRuns.push(request.url());
  });
  await page.goto(queueUrl("/challenges"));
  const card = page.locator('[data-challenge="work-queue"]');
  await expect(card.getByRole("link", { name: words.title, exact: true })).toBeVisible();
  await page.locator(".challenge-filters select").nth(0).selectOption("queue");
  await page.locator(".challenge-filters select").nth(1).selectOption(words.focus);
  await page
    .locator(".challenge-filters select")
    .nth(2)
    .selectOption(
      String(Math.max(...queueChallenge.stages.map((stage) => stage.level.difficulty))),
    );
  await card.getByRole("link", { name: words.title, exact: true }).click();
  await expect(page.locator(".challenge-overview > button")).toHaveText(
    messages["challenge.tryAnyway"],
  );
  await expect(page.locator(".challenge-overview > button")).toBeEnabled();
  await startQueue(page);
  for (let stage = 1; stage <= 6; stage++) {
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(words, `s${stage}`).title,
    );
    if (stage > 1) await expectQueueProps(page, queueProps(queueReference));
    await changeQueue(page, queueProps(queueNaive(stage)));
    await testQueue(page, false);
    await expect(
      page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
    ).toHaveCount(0);
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(stage - 1);
    await changeQueue(page, queueProps(queueReference));
    await testQueue(page, true);
    if (stage === 2) {
      await changeQueue(page, { capacityJobs: 12 });
      await page.getByRole("button", { name: "Reset", exact: true }).click();
      await expectQueueProps(page, queueProps(queueReference));
      await testQueue(page, true);
    }
    await nextQueueStage(page);
    await expect.poll(async () => (await progressRows(page))[0]?.value.stages.length).toBe(stage);
    const saved = (await progressRows(page))[0]?.value;
    expect(saved?.stages[stage - 1]?.stageId).toBe(`s${stage}`);
    expect(saved?.stages[stage - 1]?.report.pass).toBe(true);
    expect(saved?.stages[stage - 1]?.inputHash).toMatch(/^[0-9a-f]{64}$/);
  }
  await expect(page.locator(".challenge-stage h2")).toHaveText(messages["challenge.burnIn"]);
  const finalPanel = await inspectQueue(page);
  for (const field of await finalPanel.locator("input, select").all())
    await expect(field).toBeDisabled();
  await finalPanel.getByRole("button", { name: "Close panel", exact: true }).click();
  await testQueue(page, true, "en", "pointer", true);
  await expect(page.getByText(messages["challenge.finalSaved"], { exact: false })).toBeVisible();
  const final = (await progressRows(page))[0];
  expect(final?.value.revision).toBe(8);
  expect(final?.value.burnIn?.result?.report.pass).toBe(true);
  expect(final?.value.burnIn?.board).toEqual(final?.value.stages[5]?.board);
  await page.getByRole("button", { name: messages["challenge.replay"], exact: true }).click();
  await expect(
    page.getByRole("button", { name: messages["challenge.replay"], exact: true }),
  ).toBeEnabled();
  expect((await progressRows(page))[0]).toEqual(final);
  await page.reload();
  await expect(page.locator(".challenge-overview > button")).toHaveText(
    messages["challenge.continue"],
  );
  await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
  await startQueue(page);
  await expect(page.getByText(messages["challenge.complete"], { exact: false })).toBeVisible();
  await page.getByRole("button", { name: messages["challenge.replay"], exact: true }).click();
  await expect(
    page.getByRole("button", { name: messages["challenge.replay"], exact: true }),
  ).toBeEnabled();
  expect((await progressRows(page))[0]).toEqual(final);
  await page.goto(queueUrl("/challenges"));
  await expect(page.locator('[data-challenge-progress="work-queue"]')).toContainText("6 / 6", {
    timeout: 30_000,
  });
  await expect(page.locator('[data-challenge="work-queue"]')).toContainText(
    messages["challenge.complete"],
  );
  expect(accountRuns).toEqual([]);
  expect(errors).toEqual([]);
});

test("A hint clears an earlier queue pass before the next stage can save it", async ({ page }) => {
  await openQueue(page);
  await startQueue(page);
  await changeQueue(page, queueProps(queueReference));
  await testQueue(page, true);
  await expect(
    page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
  ).toBeEnabled();
  await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
  await expect(
    page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
  ).toHaveCount(0);
  expect((await progressRows(page))[0]?.value.stages).toEqual([]);
  await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
  await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
  await expect(page.locator(".challenge-brief")).toContainText(queueHint(words, "s1", 3));
  await page.reload();
  await expect(page.locator(".challenge-overview > button")).toBeEnabled();
  await startQueue(page);
  await expect(page.locator(".challenge-brief")).toContainText(queueHint(words, "s1", 3));
  await testQueue(page, true);
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(page.locator(".challenge-brief")).toContainText(queueHint(words, "s1", 3));
  await changeQueue(page, queueProps(queueReference));
  await testQueue(page, true);
  await nextQueueStage(page);
  const saved = (await progressRows(page))[0]?.value.stages[0];
  expect(saved?.hintTier).toBe(3);
  expect(saved?.report.stars).toBeLessThan(3);
});

test("Work queue steps, scrubs without moving the live cursor, and shows lease expiry before a late callback", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await openQueue(page);
  await startQueue(page);
  await changeQueue(page, queueProps(queueReference));
  const step = page.getByRole("button", { name: messages["challenge.step"], exact: true });
  await step.click();
  await expect(step).toBeEnabled();
  const cursor = page.getByRole("slider", { name: messages["challenge.replay"], exact: true });
  await expect(cursor).toHaveValue("1");
  await step.click();
  await expect(cursor).toHaveValue("2");
  await cursor.focus();
  await cursor.press("Home");
  await expect(cursor).toHaveValue("0");
  await expect(
    page.getByRole("table", { name: messages["challenge.jobs"], exact: true }),
  ).toContainText(messages["challenge.queue.notSubmitted"]);
  await step.click();
  await expect(cursor).toHaveValue("3");
  await page.getByRole("button", { name: messages["challenge.finish"], exact: true }).click();
  await expect(
    page.getByRole("table", { name: messages["challenge.jobs"], exact: true }),
  ).toContainText(messages["challenge.queue.completed"]);
  await testQueue(page, true);
  await nextQueueStage(page);
  for (let stage = 2; stage <= 3; stage++) {
    await testQueue(page, true);
    await nextQueueStage(page);
  }
  await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s4").title);
  await page.getByRole("button", { name: messages["challenge.finish"], exact: true }).click();
  const trace = page.locator(".challenge-state details");
  await trace.locator("summary").click();
  await expect(
    trace.getByRole("button").filter({ hasText: messages["challenge.queue.workerPaused"] }).first(),
  ).toBeVisible();
  const atDeadline = trace.getByRole("button").filter({ hasText: /^261 ms/ });
  await expect(atDeadline).toHaveCount(2);
  await expect(atDeadline.nth(0)).toContainText(messages["challenge.queue.leaseExpired"]);
  await expect(atDeadline.nth(1)).toContainText(messages["challenge.queue.invalidReceipt"]);
  await atDeadline.nth(0).click();
  await expect(
    page.getByRole("table", { name: messages["challenge.jobs"], exact: true }),
  ).toContainText(messages["challenge.queue.waitingRetry"]);
  const liveEnd = await cursor.getAttribute("max");
  await step.click();
  await expect(cursor).toHaveValue(liveEnd ?? "");
  await expect(
    page.getByRole("table", { name: messages["challenge.jobs"], exact: true }),
  ).not.toContainText(messages["challenge.queue.waitingRetry"]);
});

test("A visited queue challenge restores and carries real progress while its origin is stopped", async ({
  page,
  context,
  browserName,
}, info) => {
  test.setTimeout(120_000);
  const origin = await queueOfflineOrigin();
  const requests: string[] = [];
  const record = (request: { url(): string }) => {
    const url = new URL(request.url());
    if (["http:", "https:"].includes(url.protocol)) requests.push(url.origin + url.pathname);
  };
  try {
    await openQueue(page, `${origin.url}/c/work-queue`);
    await startQueue(page);
    await passQueueStages(page, 1);
    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const registration = await navigator.serviceWorker.getRegistration();
            return Boolean(registration?.active && navigator.serviceWorker.controller);
          }),
        { timeout: 30_000, message: "The visited challenge must have an active service worker." },
      )
      .toBe(true);
    await origin.stop();
    await expect(fetch(`${origin.url}/c/work-queue`)).rejects.toThrow();
    context.on("request", record);
    // WebKit offline emulation also blocks service-worker replies. The stopped
    // origin proves the same unavailable network without that emulation defect.
    if (browserName !== "webkit") await context.setOffline(true);
    const response = await page.reload();
    expect(response?.fromServiceWorker()).toBe(true);
    await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s2").title);
    await expectQueueProps(page, queueProps(queueReference));
    await testQueue(page, true);
    await nextQueueStage(page);
    await expect.poll(async () => (await progressRows(page))[0]?.value.stages.length).toBe(2);
    const packsOrigin = process.env.COGORE_WORK_QUEUE_PACKS_ORIGIN;
    if (packsOrigin) {
      expect(new URL(packsOrigin).origin).not.toBe(origin.url);
      expect(
        requests.filter((url) => new URL(url).origin === new URL(packsOrigin).origin),
        "Queue reload and execution must not use the live Path pack origin.",
      ).toEqual([]);
    }
    const modules = requests.filter((url) => /\.(?:m?js|wasm)$/u.test(new URL(url).pathname));
    expect(modules.length).toBeGreaterThan(0);
    expect(modules.every((url) => new URL(url).origin === origin.url)).toBe(true);
    await info.attach("queue-offline-request-origins", {
      body: JSON.stringify({ queueOrigin: origin.url, packsOrigin: packsOrigin ?? null, requests }),
      contentType: "application/json",
    });
  } finally {
    context.off("request", record);
    await context.setOffline(false);
    await origin.stop();
  }
});

for (const corruption of ["board", "hash", "stars"] as const) {
  test(`Corrupt saved queue ${corruption} cannot grant stars or Continue`, async ({ page }) => {
    test.setTimeout(90_000);
    await openQueue(page);
    await startQueue(page);
    await passQueueStages(page, 1);
    const saved = (await progressRows(page))[0];
    if (!saved) throw new Error("The earned stage was not saved.");
    const bad = structuredClone(saved),
      stage = bad.value.stages[0];
    if (!stage) throw new Error("The earned stage is missing.");
    if (corruption === "board") stage.board = {} as BoardSnapshot;
    if (corruption === "hash") stage.inputHash = "f".repeat(64);
    if (corruption === "stars") stage.report.stars = stage.report.stars === 3 ? 2 : 3;
    await replaceProgress(page, saved.key, bad);
    await page.reload();
    await expect(page.locator(".challenge-app").getByRole("alert")).toHaveText(
      messages["challenge.invalidProgress"],
      {
        timeout: 30_000,
      },
    );
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
    await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s1").title);
    await testQueue(page, false);
    const rows = await progressRows(page);
    expect(rows.find((row) => row.key === saved.key)?.value.attemptId).not.toBe(
      saved.value.attemptId,
    );
    expect(rows.find((row) => row.key.includes(":archive:"))?.value).toEqual(bad.value);
  });
}

test("Falsy saved queue records require an explicit restart and stay in the archive", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openQueue(page);
  await startQueue(page);
  for (const invalid of [false, 0, "", null]) {
    await passQueueStages(page, 1);
    const saved = (await progressRows(page)).find((row) => !row.key.includes(":archive:"));
    if (!saved) throw new Error("The real queue pass is missing.");
    await replaceProgress(page, saved.key, { key: saved.key, value: invalid });
    await page.reload();
    await expect(page.locator(".challenge-app").getByRole("alert")).toHaveText(
      messages["challenge.invalidProgress"],
    );
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    expect((await progressRows(page)).find((row) => row.key === saved.key)?.value).toEqual(invalid);
    await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
    await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s1").title);
    const rows = await progressRows(page);
    expect(rows.find((row) => row.key === saved.key)?.value.attemptId).not.toBe(
      saved.value.attemptId,
    );
    expect(
      rows.filter((row) => row.key.includes(":archive:")).map((row) => row.value),
    ).toContainEqual(invalid);
  }
});

test("A corrupt saved draft hint has an explicit New attempt recovery", async ({ page }) => {
  await openQueue(page);
  await startQueue(page);
  const saved = (await progressRows(page))[0];
  if (!saved) throw new Error("The real queue attempt is missing.");
  await openQueue(page);
  await corruptDraftHint(page, saved.value);
  await page.locator(".challenge-overview > button").click();
  await expect(page.locator(".challenge-app").getByRole("alert")).toHaveText(
    messages["challenge.invalidProgress"],
  );
  expect((await progressRows(page))[0]).toEqual(saved);
  await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
  await expect(page.getByRole("application", { name: "System board", exact: true })).toBeVisible();
  await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s1").title);
  await testQueue(page, false);
  const rows = await progressRows(page);
  expect(rows.find((row) => row.key === saved.key)?.value.attemptId).not.toBe(
    saved.value.attemptId,
  );
  expect(rows.find((row) => row.key.includes(":archive:"))?.value).toEqual(saved.value);
});

test("A changed content version keeps old queue progress without granting current stars", async ({
  page,
}) => {
  test.setTimeout(90_000);
  await openQueue(page);
  await startQueue(page);
  await passQueueStages(page, 1);
  const saved = (await progressRows(page))[0];
  if (!saved) throw new Error("The earned stage was not saved.");
  const old = structuredClone(saved);
  old.value.contentVersion = `old-proof-${saved.value.contentVersion}`;
  old.key = JSON.stringify([old.value.challengeId, old.value.contentVersion, old.value.simVersion]);
  await replaceProgress(page, saved.key, old);
  await page.reload();
  await expect(page.getByText(messages["challenge.newVersion"], { exact: true })).toBeVisible();
  await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
  await expect(page.locator(".challenge-overview > button")).toBeEnabled();
  await startQueue(page);
  await testQueue(page, false);
  const rows = await progressRows(page);
  expect(rows.find((row) => row.key === old.key)).toEqual(old);
  expect(rows.find((row) => row.key === saved.key)?.value.stages).toEqual([]);
});

test("A stale tab cannot replace an accepted queue stage", async ({ page, context }) => {
  test.setTimeout(120_000);
  await openQueue(page);
  await startQueue(page);
  await changeQueue(page, queueProps(queueReference));
  await testQueue(page, true);
  const stale = await context.newPage();
  try {
    await openQueue(stale);
    await startQueue(stale);
    await testQueue(stale, true);
    await nextQueueStage(page);
    const saved = (await progressRows(page))[0];
    expect(saved?.value.stages.length).toBe(1);
    await stale.getByRole("button", { name: messages["challenge.nextStage"], exact: true }).click();
    await expect(stale.locator(".challenge-app").getByRole("alert")).toHaveText(
      messages["challenge.changed"],
    );
    expect((await progressRows(stale))[0]).toEqual(saved);
    await stale.reload();
    await expect(stale.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
    await startQueue(stale);
    await expect(stale.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s2").title);
  } finally {
    await stale.close();
  }
});

test.describe("Queue lazy module recovery", () => {
  test.use({ serviceWorkers: "block" });
  test("A failed lazy WASM load can retry without replacing real saved progress", async ({
    page,
    context,
  }) => {
    test.setTimeout(120_000);
    await openQueue(page);
    await startQueue(page);
    await passQueueStages(page, 1);
    const saved = (await progressRows(page))[0];
    let blocked = true,
      rejected = 0;
    await context.route(/cogore_sim_labs_wasm_bg[^/]*\.wasm(?:\?.*)?$/, (route) => {
      if (blocked) {
        rejected++;
        return route.abort("failed");
      }
      return route.continue();
    });
    // The worker keeps the lazy WASM in its runtime cache (packages/sim/src/wasm-cache.ts).
    // Remove it, so the reload must fetch the module again.
    await page.evaluate(async () => {
      const cache = await caches.open("cogore-assets");
      for (const request of await cache.keys())
        if (request.url.includes("cogore_sim_labs_wasm_bg")) await cache.delete(request);
    });
    await page.reload();
    await expect(page.locator(".challenge-app").getByRole("alert")).toHaveText(
      messages["challenge.unavailable"],
      {
        timeout: 30_000,
      },
    );
    expect(rejected).toBeGreaterThan(0);
    expect((await progressRows(page))[0]).toEqual(saved);
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    blocked = false;
    await page.getByRole("button", { name: messages["common.retry"], exact: true }).click();
    await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s2").title);
    await testQueue(page, true);
    expect((await progressRows(page))[0]).toEqual(saved);
  });
});

test("All eleven locales show their actual challenge text and run the real first stage", async ({
  page,
}) => {
  test.setTimeout(180_000);
  for (const locale of locales) {
    const local = queueWords(locale),
      labels = queueMessages(locale);
    await openQueue(page, locale === "en" ? "/c/work-queue" : `/${locale}/c/work-queue`, locale);
    await expect(page.locator(".challenge-overview")).toContainText(local.brief);
    await expect(page.locator(".challenge-overview")).toContainText(local.burnIn);
    for (const stage of queueChallenge.stages)
      await expect(page.locator(".challenge-stages")).toContainText(
        queueStage(local, stage.id).title,
      );
    await startQueue(page, "pointer", locale);
    await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(local, "s1").title);
    const beforeNameBlur = await exportQueueBoard(page);
    const inspector = await inspectQueue(page);
    const name = inspector.getByRole("textbox", { name: labels["board.partName"], exact: true });
    await expect(name).toHaveValue(labels["challenge.workQueue.queue"]);
    await name.focus();
    await name.press("Tab");
    for (const key of Object.keys(queueProps(queueReference)))
      await expect(
        inspector.getByLabel(labels[`challenge.workQueue.${key}` as keyof typeof labels], {
          exact: true,
        }),
      ).toBeVisible();
    await inspector.getByRole("button", { name: labels["board.closePanel"], exact: true }).click();
    expect(await exportQueueBoard(page)).toEqual(beforeNameBlur);
    if (locale === "en")
      await page.getByRole("button", { name: labels["play.hint"], exact: true }).click();
    await expect(page.locator(".challenge-brief")).toContainText(queueFirstHint(local, "s1"));
    await testQueue(page, false, locale);
    await expect(page.locator(".challenge-explanation")).toHaveText(
      queueStage(local, "s1").explanation,
    );
    await expect(page.locator(".challenge-footer")).toContainText(local.attribution);
  }
});

test("Challenge text stays visible without JavaScript in all eleven locales", async ({
  browser,
  baseURL,
}, info) => {
  test.setTimeout(90_000);
  const first = queueChallenge.stages[0];
  if (!first) throw new Error("The challenge needs a given board.");
  const context = await browser.newContext({
    javaScriptEnabled: false,
    ...(info.project.use.viewport === undefined ? {} : { viewport: info.project.use.viewport }),
    baseURL: process.env.COGORE_WORK_QUEUE_URL ?? baseURL ?? "http://localhost:4342",
  });
  const page = await context.newPage();
  try {
    for (const theme of houseThemes) {
      await page.emulateMedia({ colorScheme: theme.appearance, reducedMotion: "reduce" });
      for (const locale of locales) {
        const local = queueWords(locale);
        const labels = queueMessages(locale);
        await page.goto(locale === "en" ? "/c/work-queue" : `/${locale}/c/work-queue`);
        await expect(page.getByRole("heading", { name: local.title, exact: true })).toBeVisible();
        await expect(page.locator(".challenge-overview")).toContainText(local.brief);
        const preview = page.locator(".challenge-preview");
        await expect(
          preview.getByRole("img", { name: labels["daily.preview"], exact: true }),
        ).toBeVisible();
        await expect(preview.locator("[data-node]")).toHaveCount(first.level.given.parts.length);
        for (const key of ["producer", "queue", "worker"] as const)
          await expect(preview.locator("figcaption")).toContainText(
            labels[`challenge.workQueue.${key}`],
          );
        await expect(page.locator(".challenge-stages > li")).toHaveCount(7);
        await expect(page.locator(".challenge-footer")).toContainText(local.attribution);
        expect(
          await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
        ).toBe(true);
      }
    }
  } finally {
    await context.close();
  }
});

test("Queue controls support keyboard or touch and pass Axe in both house themes", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  const method = info.project.use.hasTouch ? "touch" : "keyboard";
  for (const theme of houseThemes) {
    await page.emulateMedia({ colorScheme: theme.appearance, reducedMotion: "reduce" });
    await openQueue(page);
    await expect(page.locator(".challenge-preview")).toBeVisible();
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    await startQueue(page, method);
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    await activate(page.getByRole("button", { name: "Reset", exact: true }), method);
    await changeQueue(page, queueProps(queueReference), method);
    await testQueue(page, true, "en", method);
    const cursor = page.getByRole("slider", { name: messages["challenge.replay"], exact: true });
    await cursor.focus();
    await cursor.press("Home");
    await expect(cursor).toHaveValue("0");
    await expect(
      page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
    ).toBeEnabled();
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1)).toBe(
      true,
    );
    await page.screenshot({ path: info.outputPath(`work-queue-${theme.id}.png`), fullPage: true });
  }
});
