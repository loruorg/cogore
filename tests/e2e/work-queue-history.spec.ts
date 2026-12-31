import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { houseThemes } from "../../packages/ui/src/themes";
import { enterCode, startEmail } from "./support/auth";
import {
  activate,
  armFinal,
  armHistory,
  control,
  corruptCache,
  earnV1,
  type Fixture,
  historyFixture,
  installHistory,
  installProbe,
  openHistory,
  persistentBrowser,
  probeSnapshot,
  recordMutations,
  releaseReplies,
  replaceWorker,
  replay,
  type Stores,
  savedProgress,
  signIn,
  signOut,
  startCurrentGuestAttempt,
  stores,
  waitSynced,
} from "./support/work-queue-history";

// A runner must supply real V1/V2 shells, their private APIs and one owned origin.
// The isolated history component harness is not a substitute for this target.
// Selection of this target without its metadata is a setup failure, not a skip.
test.describe.configure({ mode: "serial" });
// Each test resets or switches the API through the controller, and each switch restarts it.
test.setTimeout(600_000);

test.beforeEach(async ({ context, page }, info) => {
  expect(info.config.workers, "The mode controller has one owner.").toBe(1);
  const f = historyFixture();
  await page.setViewportSize(
    info.project.name.startsWith("mobile")
      ? { width: 390, height: 844 }
      : { width: 1440, height: 900 },
  );
  await control(f, "reset-v1");
  await installProbe(context);
});
test.afterEach(async () => {
  if (process.env.WORK_QUEUE_HISTORY_METADATA) await control(historyFixture(), "origin-connect");
});

async function expectEmptyHistory(page: Page, f: Fixture) {
  // An empty list before the owner check finishes says nothing about the saved rows.
  const details = page.locator(".challenge-history");
  await expect(details.locator(".history-actions > button").first()).toBeEnabled();
  await details.locator("summary").click();
  await expect(details.getByText(f.words()("history.empty"), { exact: true })).toBeVisible();
  await expect(details.locator(".history-attempts > li")).toHaveCount(0);
}

async function toV2(page: Page, f: Fixture) {
  await replaceWorker(page, f, "switch-v2");
  // Wait for the account check on the new build before taking the replay baseline.
  const history = page.locator(".challenge-history");
  await expect(history).toBeVisible();
  await expect(history.locator(".history-actions > button").first()).toBeEnabled({
    timeout: 30_000,
  });
}

test("V1 guest history replays six earned stages and its final without current progress writes", async ({
  page,
  context,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 6, true);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  expect(original.stages).toHaveLength(6);
  if (!original.burnIn?.result) throw new Error("The earned final result is absent.");
  await toV2(page, f);
  await startCurrentGuestAttempt(page, f);
  const before = await stores(page),
    writes = recordMutations(context);
  const history = await openHistory(page, f, info);
  await expect(history.locator(".history-stages > li")).toHaveCount(6);
  await installHistory(page, f);
  const identities = [];
  for (let ordinal = 1; ordinal <= 7; ordinal++) {
    const hash =
      ordinal === 7 ? original.burnIn.result.inputHash : original.stages[ordinal - 1]?.inputHash;
    if (!hash) throw new Error("A saved input hash is absent.");
    identities.push(await replay(page, f, info, hash, ordinal));
    await activate(
      history.getByRole("button", { name: f.words()("history.next"), exact: true }),
      info,
    );
    await expect(history.locator('.history-replay input[type="range"]')).toHaveValue("1");
    await history.locator('.history-replay input[type="range"]').focus();
    await history.locator('.history-replay input[type="range"]').press("Home");
    await expect(history.locator('.history-replay input[type="range"]')).toHaveValue("0");
    await activate(
      history.getByRole("button", { name: f.words()("history.close"), exact: true }),
      info,
    );
  }
  for (const theme of houseThemes) {
    await page.emulateMedia({ colorScheme: theme.appearance, reducedMotion: "reduce" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    await history
      .locator(".history-record")
      .evaluate((element) => element.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: info.outputPath(`v1-history-${theme.id}.png`) });
  }
  expect(await stores(page)).toEqual(before);
  expect(savedProgress(await stores(page), null, f.archive.identity)).toEqual(original);
  expect(writes.requests).toEqual([]);
  writes.stop();
  await info.attach("real-history-identities", {
    body: JSON.stringify(identities),
    contentType: "application/json",
  });
});

test("V1 pending final stays pending after V2 history opens and never enters the old worker", async ({
  page,
  context,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 6);
  await armFinal(page, f.finalSeed);
  await page.getByRole("button", { name: f.oldWords("challenge.burnIn"), exact: true }).click();
  await expect.poll(async () => (await probeSnapshot(page)).held).toBeGreaterThan(0);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  expect(original.burnIn).not.toBeNull();
  expect(original.burnIn?.result).toBeNull();
  await toV2(page, f);
  const before = await stores(page),
    writes = recordMutations(context);
  const history = await openHistory(page, f, info);
  await installHistory(page, f);
  await expect(history.locator(".history-final")).toContainText(f.words()("history.pending"));
  await expect(history.locator(".history-final button")).toHaveCount(0);
  const first = original.stages[0];
  if (!first) throw new Error("The first earned stage is absent.");
  await replay(page, f, info, first.inputHash);
  expect((await probeSnapshot(page)).calls.filter((call) => call.type === "open")).toHaveLength(1);
  expect((await probeSnapshot(page)).seeds).not.toContain(f.finalSeed);
  expect(await stores(page)).toEqual(before);
  expect(writes.requests).toEqual([]);
  writes.stop();
});

test("V1 account history keeps its owner and server evidence after V2 replay and logout", async ({
  page,
  context,
}, info) => {
  const f = historyFixture(),
    owner = await signIn(page, f);
  await earnV1(page, f, 6, true);
  await waitSynced(page, owner, 7);
  const earned = await stores(page),
    original = savedProgress(earned, owner, f.archive.identity);
  const response = await context.request.get(
    new URL(`/v1/me/challenges/work-queue?attemptId=${original.attemptId}`, f.meta.api).href,
  );
  expect(response.status()).toBe(200);
  const serverBefore = await response.json();
  await toV2(page, f);
  const before = await stores(page),
    writes = recordMutations(context);
  await openHistory(page, f, info);
  await installHistory(page, f);
  if (!original.burnIn?.result) throw new Error("The saved account final is absent.");
  await replay(page, f, info, original.burnIn.result.inputHash, 7);
  expect(await stores(page)).toEqual(before);
  expect(writes.requests).toEqual([]);
  writes.stop();
  const afterResponse = await context.request.get(
    new URL(`/v1/me/challenges/work-queue?attemptId=${original.attemptId}`, f.meta.api).href,
  );
  expect(afterResponse.status()).toBe(200);
  const serverAfter = await afterResponse.json();
  // Source-version classification may change; the old immutable result and run IDs may not.
  expect({ ...serverAfter, current: undefined }).toEqual({ ...serverBefore, current: undefined });
  expect(serverAfter.current).toBe(false);
  await signOut(page, f);
  await page.goto(f.url());
  await expectEmptyHistory(page, f);
  const other = await signIn(page, f);
  expect(other).not.toBe(owner);
  await page.goto(f.url());
  await expectEmptyHistory(page, f);
  expect(savedProgress(await stores(page), owner, f.archive.identity)).toEqual(original);
});

test("V1 history drops a real delayed reply when another tab changes the account", async ({
  page,
  context,
}, info) => {
  const f = historyFixture(),
    owner = await signIn(page, f);
  await earnV1(page, f, 1);
  await waitSynced(page, owner, 1);
  const original = savedProgress(await stores(page), owner, f.archive.identity);
  await toV2(page, f);
  await openHistory(page, f, info);
  await installHistory(page, f);
  await armHistory(page);
  await page
    .locator(".history-stages > li")
    .first()
    .getByRole("button", { name: f.words()("history.replay"), exact: true })
    .click();
  await expect.poll(async () => (await probeSnapshot(page)).held).toBeGreaterThan(0);
  const peer = await context.newPage();
  try {
    await signOut(peer, f);
    const other = await signIn(peer, f);
    expect(other).not.toBe(owner);
    await page.bringToFront();
    await releaseReplies(page);
    await expect(page.locator(".history-replay")).toHaveCount(0);
    await expect(page.locator(".history-record")).toHaveCount(0);
    await peer.bringToFront();
    expect(savedProgress(await stores(peer), owner, f.archive.identity)).toEqual(original);
    await page.bringToFront();
    await page.reload();
    await expectEmptyHistory(page, f);
  } finally {
    await peer.close();
  }
});

test("V1 history rejects partial and poisoned caches and keeps the earned result readable", async ({
  page,
  context,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 1);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  await toV2(page, f);
  await openHistory(page, f, info);
  await installHistory(page, f);
  const before = await stores(page),
    writes = recordMutations(context);
  for (const kind of ["partial", "poisoned"] as const) {
    await corruptCache(page, f.entry, kind);
    await page.reload();
    await openHistory(page, f, info);
    await expect(page.locator(".history-record")).toContainText(f.words()("history.unavailable"));
    await expect(page.locator(".history-stages button")).toHaveCount(0);
    await expect(page.locator(".history-stages > li")).toHaveCount(1);
    expect((await probeSnapshot(page)).calls).toEqual([]);
    expect(await stores(page)).toEqual(before);
    if (kind === "partial") {
      await control(f, "origin-disconnect");
      const save = page
        .locator(".history-record")
        .getByRole("button", { name: f.words()("history.saveOffline"), exact: true });
      await save.click();
      await expect(save).toBeEnabled({ timeout: 45_000 });
      await expect(page.locator(".history-stages button")).toHaveCount(0);
      expect((await probeSnapshot(page)).calls).toEqual([]);
      expect(await stores(page)).toEqual(before);
      await control(f, "origin-connect");
    }
    await installHistory(page, f);
  }
  const first = original.stages[0];
  if (!first) throw new Error("The earned stage is absent.");
  await replay(page, f, info, first.inputHash);
  expect(await stores(page)).toEqual(before);
  expect(writes.requests).toEqual([]);
  writes.stop();
});

test("V1 history without a registered archive shows saved evidence and has no replay action", async ({
  page,
  context,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 1);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  // This shell has an empty compiled registry.
  await replaceWorker(page, f, "switch-v2-without-history");
  const before = await stores(page),
    writes = recordMutations(context);
  const history = await openHistory(page, f, info);
  await expect(history.locator(".history-stages > li")).toHaveCount(1);
  await expect(history.locator(".history-record")).toContainText(f.words()("history.unavailable"));
  await expect(history.locator(".history-record button")).toHaveCount(0);
  expect((await probeSnapshot(page)).calls).toEqual([]);
  expect(savedProgress(await stores(page), null, f.archive.identity)).toEqual(original);
  expect(await stores(page)).toEqual(before);
  expect(writes.requests).toEqual([]);
  writes.stop();
});

test("V1 history uses all eleven locale labels and its real saved result stays unchanged", async ({
  page,
  context,
  browser,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 1);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  await toV2(page, f);
  const writes = recordMutations(context),
    before = await stores(page);
  for (const locale of ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"]) {
    // Keep one live tab per origin. WebKit can suspend an inactive tab that holds
    // the owner lock, and a second navigation can cancel a worker load in Firefox.
    const tab = locale === "en" ? page : await context.newPage();
    if (locale !== "en") await tab.goto(f.url(`/${locale}/c/work-queue`));
    const w = f.words(locale),
      history = await openHistory(tab, f, info, locale);
    await expect(history.locator("summary").first()).toHaveText(w("history.title"));
    await installHistory(tab, f, locale);
    const first = original.stages[0];
    if (!first) throw new Error("The earned stage is absent.");
    await replay(tab, f, info, first.inputHash, 1, locale);
    await expect(
      history.getByRole("button", { name: w("history.next"), exact: true }),
    ).toBeVisible();
    await expect(
      history.getByRole("button", { name: w("history.close"), exact: true }),
    ).toBeVisible();
    expect(await stores(tab)).toEqual(before);
    const url = tab.url();
    await tab.close();
    const noScript = await browser.newContext({
      javaScriptEnabled: false,
      viewport: info.project.name.startsWith("mobile")
        ? { width: 390, height: 844 }
        : { width: 1440, height: 900 },
    });
    try {
      const staticPage = await noScript.newPage();
      await staticPage.goto(url);
      await staticPage.locator(".challenge-history > summary").click();
      await expect(staticPage.locator(".challenge-history")).toContainText(w("history.readOnly"));
      const unavailable = staticPage.locator(".challenge-history noscript p");
      await expect(unavailable).toHaveText(w("history.unavailable"));
      await expect(unavailable).toBeVisible();
    } finally {
      await noScript.close();
    }
  }
  expect(writes.requests).toEqual([]);
  writes.stop();
});

test("V1 guest history stops while real sign-in consent is held", async ({
  page,
  context,
}, info) => {
  const f = historyFixture();
  await earnV1(page, f, 1);
  const original = savedProgress(await stores(page), null, f.archive.identity);
  await toV2(page, f);
  await startCurrentGuestAttempt(page, f);
  // WebKit can suspend the replay worker if a new tab opens while its reply is held.
  // Request the code first. Only verification starts the durable consent hold.
  const peer = await context.newPage();
  await peer.goto(f.url("/settings"));
  const { code } = await startEmail(peer, `history-held-${randomUUID()}@example.test`);
  await page.bringToFront();
  await openHistory(page, f, info);
  await installHistory(page, f);
  await armHistory(page);
  await page
    .locator(".history-stages > li")
    .first()
    .getByRole("button", { name: f.words()("history.replay"), exact: true })
    .click();
  await expect.poll(async () => (await probeSnapshot(page)).held).toBeGreaterThan(0);
  const consentKey = (rows: Stores) =>
    rows["cogore-local/boardState"]?.find((row) => row.key === "signin-completion")?.value;
  expect(consentKey(await stores(page))).toBeUndefined();
  await enterCode(peer, code);
  const choice = peer.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(choice).toBeVisible();
  const held = consentKey(await stores(peer));
  expect(held).toBeTruthy();
  await releaseReplies(page);
  await expect(page.locator(".history-replay")).toHaveCount(0);
  await expect(page.locator(".history-record")).toHaveCount(0);
  await expect(page.locator(".challenge-history")).toContainText(f.words()("history.loading"));
  await expect(choice).toBeVisible();
  // Closing the sign-in tab must leave the same choice pending on this device.
  await peer.close();
  const pending = await stores(page);
  expect(consentKey(pending)).toEqual(held);
  expect(savedProgress(pending, null, f.archive.identity)).toEqual(original);

  await page.goto(f.url("/settings"));
  await page.getByRole("button", { name: "Finish sign-in", exact: true }).click();
  const resumed = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(resumed).toBeVisible();
  await resumed.getByRole("button", { name: "Keep this device only", exact: true }).click();
  await expect(resumed).not.toBeVisible();
  await page.waitForURL(f.url("/settings"));
  const after = await stores(page);
  expect(consentKey(after)).toBeUndefined();
  expect(savedProgress(after, null, f.archive.identity)).toEqual(original);
  expect(after["cogore-challenges/accountAttempts"] ?? []).toEqual([]);
  expect(after["cogore-challenges/envelopes"] ?? []).toEqual([]);
});

async function coldHistory(info: TestInfo, account: boolean) {
  const f = historyFixture(),
    owned = await persistentBrowser(info);
  try {
    let context = await owned.open(),
      page = await context.newPage();
    const owner = account ? await signIn(page, f) : null;
    await earnV1(page, f, 6, true);
    if (owner) await waitSynced(page, owner, 7);
    const original = savedProgress(await stores(page), owner, f.archive.identity);
    if (!original.burnIn?.result) throw new Error("The earned final is absent.");
    await toV2(page, f);
    await openHistory(page, f, info);
    await installHistory(page, f);
    const warm = await replay(page, f, info, original.burnIn.result.inputHash, 7);
    await replaceWorker(page, f, "bump-v2-sw");
    await openHistory(page, f, info);
    await installHistory(page, f);
    const afterUpdate = await replay(page, f, info, original.burnIn.result.inputHash, 7);
    expect(afterUpdate.view.inputHash).toBe(warm.view.inputHash);
    expect(afterUpdate.reportHash).toEqual(warm.reportHash);
    const protectedBefore = await stores(page);
    await owned.close();
    await control(f, "origin-disconnect");
    context = await owned.open();
    page = await context.newPage();
    const originResponses: Array<{ url: string; status: number; fromServiceWorker: boolean }> = [];
    context.on("response", (response) => {
      if (new URL(response.url()).origin === new URL(f.meta.site).origin)
        originResponses.push({
          url: response.url(),
          status: response.status(),
          fromServiceWorker: response.fromServiceWorker(),
        });
    });
    const writes = recordMutations(context);
    const navigation = await page.goto(f.url());
    expect(navigation?.fromServiceWorker(), "Cold navigation must use the checked SW shell.").toBe(
      true,
    );
    await expect.poll(() => page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true);
    await openHistory(page, f, info);
    const cold = await replay(page, f, info, original.burnIn.result.inputHash, 7);
    expect(cold.reportHash).toEqual(warm.reportHash);
    expect(cold.view.inputHash).toBe(warm.view.inputHash);
    expect(await stores(page)).toEqual(protectedBefore);
    expect(writes.requests).toEqual([]);
    writes.stop();
    expect(originResponses.length).toBeGreaterThan(0);
    expect(
      originResponses.filter((response) => !response.fromServiceWorker && response.status < 400),
    ).toEqual([]);
    const imported = new Set(
      originResponses
        .filter((response) => response.fromServiceWorker && response.status === 200)
        .map((response) => new URL(response.url).pathname),
    );
    const requiredImports = Object.keys(f.entry.resources).filter(
      (file) => /\.(?:m?js|wasm)$/.test(file) || file === f.entry.core,
    );
    expect(requiredImports).toContain(f.entry.worker);
    expect(requiredImports).toContain(f.entry.core);
    for (const file of requiredImports)
      expect(imported.has(f.entry.prefix + file), `Cold checked SW import: ${file}`).toBe(true);
    await info.attach("cold-origin-unavailable-proof", {
      body: JSON.stringify({
        scope: "Origin unavailable after browser close/reopen. This is not device-offline mode.",
        account,
        archive: f.archive.bundleId,
        runtime: f.entry.runtimeId,
        warm,
        afterUpdate,
        cold,
        originResponses,
        requiredImports,
      }),
      contentType: "application/json",
    });
  } finally {
    await control(f, "origin-connect");
    await owned.dispose();
  }
}
test("V1 guest history survives a new service worker and cold browser restart with the origin unavailable", async ({
  page,
}, info) => {
  await page.close();
  await coldHistory(info, false);
});
test("V1 account history survives a new service worker and cold browser restart with the origin unavailable", async ({
  page,
}, info) => {
  await page.close();
  await coldHistory(info, true);
});
