import { createHash } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import {
  closeReport,
  closeSettings,
  expectReportStars,
  scoredRun,
  selectOnBoard,
  setSetting,
} from "./support/c-board";
import { fillNumber } from "./support/fields";
import { cacheTile } from "./support/first-level";
import { offlineOrigin, waitForControl, waitForSavedPage } from "./support/offline-origin";
import { localAttempts } from "./support/progress";

async function openLevel(page: Page, id: string) {
  await page.goto(`/play/${id}`);
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible({
    timeout: 30_000,
  });
}
/** A scored run: "Check answer" or "Run" when the level has it, else Control+Enter. */
const submit = scoredRun;
const estimate = (page: Page) =>
  page.getByRole("spinbutton", { name: "Your estimate (hosts)", exact: true });

test("Estimate grades the answer, shows the calculation, and saves the result on reload", async ({
  page,
}) => {
  await openLevel(page, "signal-05");
  await fillNumber(estimate(page), "1");
  await submit(page, false);
  await closeReport(page);
  await fillNumber(estimate(page), "3");
  const report = await submit(page, true);
  await expectReportStars(report, 3);
  await report.getByText("Why it works", { exact: true }).click();
  // The worked terms are chips, so the text has no spaces between them.
  await expect(report.getByText(/^7,200\s*×\s*0\.5\s*=\s*3,600\s*ms\/s$/)).toBeVisible();
  expect(await localAttempts(page, "signal-05")).toBe(2);
  await page.reload();
  await expect(estimate(page)).toHaveValue("3");
  await submit(page, true);
  expect(await localAttempts(page, "signal-05")).toBe(2);
  await closeReport(page);
  await page.getByRole("link", { name: "Back to levels", exact: true }).click();
  await expect(page).toHaveURL(/\/map#signal-05$/);
  await expect(
    page.locator('[data-level="signal-05"]').getByRole("img", { name: "3 of 3 stars" }),
  ).toBeVisible();
});

test("A full database still lets the player read the scored report", async ({ page }) => {
  await openLevel(page, "signal-05");
  await fillNumber(estimate(page), "3");
  const blocked = await page.evaluateHandle(() => {
    const writes: string[] = [];
    const transaction = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...args) {
      const [names, mode] = args;
      const board = this.name.startsWith("cogore:board:level:signal-05");
      const progress =
        this.name === "cogore-local" && Array.isArray(names) && names.includes("progress");
      const target = board ? "board" : progress ? "progress" : null;
      if (mode === "readwrite" && target && !writes.includes(target)) {
        writes.push(target);
        throw new DOMException("Device storage full", "QuotaExceededError");
      }
      return transaction.apply(this, args);
    };
    return writes;
  });
  const report = await submit(page, true);
  await expectReportStars(report, 3);
  expect(await blocked.jsonValue()).toEqual(expect.arrayContaining(["board", "progress"]));
  await closeReport(page);
  await expect(page.locator(".play-status[data-error=true]")).toHaveText(
    "The run could not be queued. Run the test again to sync it.",
  );
});

test("Order supports a keyboard swap and step moves and applies the hint cost", async ({
  page,
}) => {
  await openLevel(page, "signal-03");
  await submit(page, false);
  await closeReport(page);
  const hintButton = page.locator(".game").getByRole("button", { name: "Hint", exact: true });
  const hint = page.getByRole("complementary", { name: "Hint", exact: true });
  await hintButton.click();
  await expect(hint).toContainText("Hint 1 of 3.");
  await hintButton.click();
  await hintButton.click();
  await expect(hint).toContainText("Hint 3 of 3.");
  await page.getByRole("button", { name: "Close hint" }).click();
  await expect(hint).toBeHidden();
  const order = page.getByRole("region", { name: "Order answer" });
  // The rows name each step without its time, so the answer stays hidden.
  const desired = [
    "CPU cache read",
    "RAM read",
    "NVMe read",
    "Redis read in one zone",
    "Indexed database read",
    "CDN hit",
    "Mobile round trip",
    "Cross-ocean round trip",
  ];
  await order.getByRole("button", { name: desired[0] ?? "", exact: true }).press("Enter");
  await order.getByRole("button", { name: desired[6] ?? "", exact: true }).press("Enter");
  for (let index = 1; index < desired.length; index++) {
    let position = (await order.locator(".order-label").allTextContents()).indexOf(
      desired[index] ?? "",
    );
    while (position > index) {
      await order.getByRole("button", { name: `Move ${desired[index]} up`, exact: true }).click();
      position--;
    }
  }
  await expect(order.locator(".order-label")).toHaveText(desired);
  const report = await submit(page, true);
  await expectReportStars(report, 2);
  await page.reload();
  await expect(
    page.getByRole("region", { name: "Order answer" }).locator(".order-label"),
  ).toHaveText(desired);
});

test("Choose runs each design and keeps the selected option", async ({ page }) => {
  await openLevel(page, "signal-08");
  await expect(page.getByRole("button", { name: "Check answer", exact: true })).toBeDisabled();
  await page.getByRole("radio", { name: "One large server", exact: true }).check();
  await submit(page, false);
  await closeReport(page);
  await page.getByRole("radio", { name: "Three small servers", exact: true }).check();
  await submit(page, true);
  await page.reload();
  await expect(page.getByRole("radio", { name: "Three small servers", exact: true })).toBeChecked();
  await submit(page, true);
});

test("Tune changes a worker pool while the topology stays fixed", async ({ page }) => {
  await openLevel(page, "signal-10");
  // A tune level offers no parts to add and no part to remove.
  await expect(page.locator(".tray-part")).toHaveCount(0);
  await submit(page, false);
  await closeReport(page);
  const inspector = await selectOnBoard(page, { part: "api" });
  await setSetting(page, "workerPool", 12);
  await expect(inspector.getByRole("button", { name: "Remove part" })).toHaveCount(0);
  await closeSettings(page);
  await submit(page, true);
  await closeReport(page);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await submit(page, false);
});

test("Fix changes a trace protocol", async ({ page }) => {
  await openLevel(page, "wire-04");
  await submit(page, false);
  await closeReport(page);
  const trace = await selectOnBoard(page, { trace: "users-assets" });
  await trace.getByRole("combobox", { name: "Protocol", exact: true }).selectOption("http2");
  await closeSettings(page);
  await submit(page, true);
});

test("Tune changes the connection pool and compression level", async ({ page }) => {
  await openLevel(page, "wire-12");
  await submit(page, false);
  await closeReport(page);
  const trace = await selectOnBoard(page, { trace: "users-api" });
  await expect(trace.getByRole("spinbutton", { name: "Bandwidth", exact: true })).toBeDisabled();
  await expect(
    trace.getByRole("checkbox", { name: "Automatic bandwidth", exact: true }),
  ).toBeDisabled();
  await setSetting(page, "maxConnections", 6);
  await setSetting(page, "idleTimeoutMs", 60000);
  await closeSettings(page);
  await selectOnBoard(page, { part: "api" });
  await setSetting(page, "compressionLevel", 4);
  await closeSettings(page);
  await submit(page, true);
});

test("Build inserts a cache into a trace and saves the solved board", async ({ page }) => {
  await openLevel(page, "signal-01");
  await submit(page, false);
  await closeReport(page);
  // On phones the settings of the selected part take the place of the parts tray.
  await closeSettings(page);
  // One tap adds the cache on the trace that needs it most: API server to Postgres.
  await cacheTile(page).click();
  const tree = page.getByRole("tree", { name: "Board structure" });
  await expect(tree).toHaveAttribute("data-parts", "4");
  await expect(tree).toHaveAttribute("data-connections", "3");
  await expect(page.getByRole("treeitem", { name: /^Redis cache, .*2 connections/ })).toHaveCount(
    1,
  );
  // The live preview turns the goals green; Run grades the board and opens the report.
  await expect(page.locator(".play-run")).toHaveAttribute("data-ready", "true", {
    timeout: 30_000,
  });
  const report = await submit(page, true);
  await expect(report).toContainText("16 USD/mo");
  const target = report.locator(".report-targets li").filter({ hasText: "p99 latency" });
  const value = await target.locator(".report-target-value").innerText();
  expect(value).toMatch(/^[\d.]+ ms$/);
  const p99 = Number(value.replace(" ms", ""));
  expect(p99).toBeGreaterThan(0);
  expect(p99).toBeLessThanOrEqual(200);
  await page.reload();
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
  await expect(tree).toHaveAttribute("data-parts", "4");
  await submit(page, true);
});

test("Survive saves wave changes and verifies the whole run", async ({ page }) => {
  test.setTimeout(90_000);
  await openLevel(page, "signal-20");
  await submit(page, false);
  await closeReport(page);
  const waves = page.getByRole("region", { name: "Waves", exact: true });
  // Phones keep the waves in a sheet that the Waves button in the dock opens.
  if (!(await waves.isVisible())) await page.locator(".play-settings").click();
  for (const [wave, cpu] of [
    [1, "0.75"],
    [2, "1"],
    [3, "1.5"],
  ] as const) {
    await waves.getByRole("combobox").selectOption(String(wave));
    await selectOnBoard(page, { part: "api" });
    await setSetting(page, "vcpu", cpu);
    if (wave === 3) await setSetting(page, "workerPool", 32);
    await closeSettings(page);
    await waves.getByRole("button", { name: `Save wave ${wave + 1}`, exact: true }).click();
  }
  await submit(page, true);
  await page.reload();
  await expect(page.locator(".play-run")).toBeEnabled({ timeout: 30_000 });
  if (!(await waves.isVisible())) await page.locator(".play-settings").click();
  await expect(waves.getByRole("combobox")).toHaveValue("3");
  await submit(page, true);
});

test("Estimate applies each tolerance band and rejects a missing number", async ({ page }) => {
  await openLevel(page, "signal-05");
  await estimate(page).fill("");
  await expect(page.getByRole("button", { name: "Check answer", exact: true })).toBeDisabled();
  // signal-05: the answer is 3 hosts; relative error bands 0.1, 0.25 and 0.5.
  for (const [value, stars] of [
    ["1.4", 0],
    ["2", 1],
    ["2.4", 2],
    ["2.85", 3],
  ] as const) {
    await fillNumber(estimate(page), value);
    const report = await submit(page, stars > 0);
    // The verdict text can match the previous answer first (WebKit); wait for the new stars.
    await expectReportStars(report, stars);
    await closeReport(page);
  }
});

test("A failure cause closes the report and selects its part", async ({ page }) => {
  await openLevel(page, "signal-10");
  // The tune part opens selected. Clear it, so the cause has to select it.
  await closeSettings(page);
  await expect(page.getByRole("treeitem", { name: /^API server,/ })).toHaveAttribute(
    "aria-selected",
    "false",
  );
  const report = await submit(page, false);
  const cause = report
    .locator(".report-causes button")
    .filter({ hasText: /API server/ })
    .first();
  await expect(cause).toBeVisible();
  await cause.click();
  await expect(report).toBeHidden();
  await expect(page.getByRole("treeitem", { name: /^API server,/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(
    page.getByRole("region", { name: "API server settings", exact: true }),
  ).toBeVisible();
});

test("The map finds levels by concept and opens a selected level", async ({ page }) => {
  await page.goto("/map");
  // Core levels open one by one. The player can open them all.
  await page.getByRole("button", { name: "Open all levels", exact: true }).click();
  await page.getByRole("searchbox", { name: "Find a level" }).fill("One big or three small");
  const results = page.locator(".map-results .map-row");
  await expect(results).toHaveCount(1);
  await expect(results).toContainText("One big or three small");
  await expect(results).toContainText("Choose");
  await results.getByRole("link").click();
  await expect(page).toHaveURL(/\/play\/signal-08\/?$/);
  await expect(page.getByRole("radio", { name: "Three small servers", exact: true })).toBeVisible();
});

test("An opened level and the map work offline and an unsaved level explains how to connect", {
  tag: "@fixed-origin",
}, async ({ page, context, browserName }) => {
  const origin = await offlineOrigin();
  try {
    await page.goto(origin.url);
    const manifestReply = await page.request.get(`${origin.url}/packs/manifest.json`);
    expect(manifestReply.ok()).toBe(true);
    const manifest = await manifestReply.json();
    const coreReply = await page.request.get(`${origin.url}/packs/${manifest.core.path}`);
    expect(coreReply.ok()).toBe(true);
    const coreBytes = await coreReply.body();
    expect(createHash("sha256").update(coreBytes).digest("hex")).toBe(manifest.core.sha256);
    const core = JSON.parse(coreBytes.toString());
    // The map lists the core levels and the three core bosses (/play/boss-...).
    const levels = [...Object.keys(core.levels), ...Object.keys(core.bosses ?? {})];
    // Path packs also carry challenge stages and burn-ins (trading-link-s1, ...-burn-in):
    // they belong to /c/ pages, not to the level map.
    const challengeIds = Object.keys(core.challenges ?? {});
    const isStage = (id: string) =>
      challengeIds.some((challenge) => id.startsWith(`${challenge}-`));
    const pathIndexReply = await page.request.get(`${origin.url}/packs/path-builds.json`);
    expect(pathIndexReply.ok()).toBe(true);
    const pathIndex = await pathIndexReply.json();
    expect(pathIndex.schema).toBe(1);
    for (const pin of pathIndex.packs) {
      const manifestUrl = new URL(pin.path, `${origin.url}/packs/`);
      const childReply = await page.request.get(manifestUrl.href);
      expect(childReply.ok()).toBe(true);
      const childBytes = await childReply.body();
      expect(childBytes.byteLength).toBe(pin.bytes);
      expect(createHash("sha256").update(childBytes).digest("hex")).toBe(pin.sha256);
      const child = JSON.parse(childBytes.toString());
      const childCoreReply = await page.request.get(new URL(child.core.path, manifestUrl).href);
      expect(childCoreReply.ok()).toBe(true);
      const childCore = await childCoreReply.body();
      expect(childCore.byteLength).toBe(child.core.bytes);
      expect(createHash("sha256").update(childCore).digest("hex")).toBe(child.core.sha256);
      levels.push(
        ...Object.keys(JSON.parse(childCore.toString()).levels).filter((id) => !isStage(id)),
      );
    }
    expect(new Set(levels).size).toBe(levels.length);
    const expectedRoutes = levels.map((id) => `/play/${id}`).sort();
    expect(expectedRoutes).toContain("/play/signal-05");
    await waitForControl(page);
    await page.goto(`${origin.url}/map`);
    await waitForSavedPage(page);
    await page.goto(`${origin.url}/play/signal-05`);
    await expect(estimate(page)).toBeVisible();
    await waitForSavedPage(page);
    await origin.stop();
    await expect(fetch(origin.url)).rejects.toThrow();
    if (browserName !== "webkit") await context.setOffline(true);
    const missing = await page.goto(`${origin.url}/play/light-07`);
    expect(missing?.fromServiceWorker()).toBe(true);
    await expect(page.getByRole("heading", { name: "Connect to continue." })).toBeVisible();
    const response = await page.goto(`${origin.url}/play/signal-05`);
    expect(response?.fromServiceWorker()).toBe(true);
    await fillNumber(estimate(page), "3");
    await submit(page, true);
    await closeReport(page);
    await page.getByRole("link", { name: "Back to levels", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Levels", exact: true })).toBeVisible();
    // Each level has one anchored row. With all levels open, every row is a link.
    await expect(page.locator("astro-island:not([ssr]) .map")).toBeVisible();
    await expect(page.locator(".map-row[data-level]")).toHaveCount(expectedRoutes.length);
    // The static rows appear before the map reads the player's progress and binds controls.
    await expect(
      page.locator('[data-level="signal-05"]').getByRole("img", { name: "3 of 3 stars" }),
    ).toBeVisible();
    // The hash link scrolls to the saved row. Keyboard activation follows focus
    // while the button moves. The map tests also open all levels by pointer.
    const openAll = page.getByRole("button", { name: "Open all levels", exact: true });
    await openAll.focus();
    await expect(openAll).toBeFocused();
    await openAll.press("Enter");
    await expect(page.locator(".map-open-all")).toHaveAttribute("aria-pressed", "true");
    const rows = page.locator("a.map-row-body");
    await expect(rows).toHaveCount(expectedRoutes.length);
    const hrefs = await rows.evaluateAll((links) =>
      links.map((link) => link.getAttribute("href") ?? ""),
    );
    expect([...new Set(hrefs)].sort()).toEqual(expectedRoutes);
  } finally {
    await origin.stop();
  }
});

test("The map and play controls fit both themes and pass the accessibility check", async ({
  page,
}, info) => {
  // Two themes, two pages and an accessibility scan each: give a busy machine room.
  test.setTimeout(60_000);
  for (const theme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    for (const route of ["/map", "/play/signal-05"]) {
      await page.goto(route);
      if (route.includes("play"))
        await expect(page.getByRole("spinbutton", { name: "Your estimate (hosts)" })).toBeVisible();
      // The large footer wordmark is decoration (aria-hidden), exempt from text contrast.
      const report = await new AxeBuilder({ page }).exclude(".site-footer-mark").analyze();
      expect(
        report.violations.filter(
          (issue) => issue.impact === "critical" || issue.impact === "serious",
        ),
      ).toEqual([]);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      );
      await page.screenshot({
        path: info.outputPath(`${route.includes("play") ? "play" : "map"}-${theme}.png`),
      });
    }
  }
});
