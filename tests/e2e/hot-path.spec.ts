import { expect, type Page, test } from "@playwright/test";
import { addBoardPart, boardFileAction, boardParts } from "./support/boards";
import { playAction } from "./support/c-board";
import { cacheTile, FIRST_LEVEL, openFirstLevel, solveFirstLevel } from "./support/first-level";
import { offlineOrigin, waitForSavedPage } from "./support/offline-origin";
import { localAttempts } from "./support/progress";

const goal = (page: Page, name: string) => page.locator(".goals li", { hasText: name });
const goalValue = (page: Page, name: string) => goal(page, name).locator(".goal-value");

test("the real WASM test changes from failure to pass after a cache is added", async ({ page }) => {
  const assets: string[] = [];
  page.on("request", (request) => assets.push(request.url()));
  await openFirstLevel(page);
  await expect(goal(page, "p99 latency")).toHaveAttribute("data-state", "fail", {
    timeout: 30_000,
  });
  const report = await solveFirstLevel(page);
  await expect(report.getByRole("heading", { level: 2 })).toContainText("Passed");
  await expect(goalValue(page, "Monthly cost")).toHaveText("16 USD/mo");
  await expect(goal(page, "p99 latency")).toHaveAttribute("data-state", "pass");
  // Goal values count to the new number; data-final holds the end value.
  await expect(goalValue(page, "p99 latency")).toHaveAttribute("data-final", /^[\d.]+ ms$/);
  const p99 = Number(
    (await goalValue(page, "p99 latency").getAttribute("data-final"))?.match(/^([\d.]+) ms$/)?.[1],
  );
  expect(p99).toBeGreaterThan(0);
  expect(p99).toBeLessThan(200);
  expect(assets.some((url) => url.includes(".wasm"))).toBe(true);
  await page.getByRole("button", { name: "Close report" }).click();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(goal(page, "p99 latency")).toHaveAttribute("data-state", "fail", {
    timeout: 30_000,
  });
});

test("a player can win with the keyboard and keep the solved board after reload", async ({
  page,
  browserName,
}) => {
  await openFirstLevel(page);
  const add = cacheTile(page);
  for (
    let i = 0;
    i < 40 && !(await add.evaluate((element) => element === document.activeElement));
    i++
  )
    await page.keyboard.press(browserName === "webkit" ? "Alt+Tab" : "Tab");
  await expect(add).toBeFocused();
  await page.keyboard.press("Enter");
  // The live preview meets every goal. Control+Enter runs the graded test.
  await expect(page.locator(".play-run")).toHaveAttribute("data-ready", "true", {
    timeout: 15_000,
  });
  await page.keyboard.press("Control+Enter");
  await expect(page.locator(".play-report")).toContainText("Passed", { timeout: 15_000 });
  await expect.poll(() => localAttempts(page)).toBe(1);
  const cost = await goalValue(page, "Monthly cost").innerText();
  await page.reload();
  await expect(goal(page, "p99 latency")).toHaveAttribute("data-state", "pass", {
    timeout: 30_000,
  });
  await expect(goalValue(page, "Monthly cost")).toHaveText(cost, { useInnerText: true });
  await expect.poll(() => localAttempts(page)).toBe(1);
  await playAction(page, "Start over");
  await expect(goal(page, "p99 latency")).toHaveAttribute("data-state", "fail", {
    timeout: 30_000,
  });
  await expect(add).toBeEnabled();
});

test("Canvas fallback can play the same level when WebGL is unavailable", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(HTMLCanvasElement.prototype, "transferControlToOffscreen", {
      value: undefined,
    });
    const original = HTMLCanvasElement.prototype.getContext;
    const get = original as (
      this: HTMLCanvasElement,
      kind: string,
      options?: unknown,
    ) => RenderingContext | null;
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      kind: string,
      options?: unknown,
    ) {
      if (kind === "webgl" || kind === "webgl2" || kind === "experimental-webgl") return null;
      return get.call(this, kind, options);
    } as typeof original;
  });
  await solveFirstLevel(page);
  const board = page.getByRole("application", { name: "System board" });
  await expect(board).toHaveAttribute("data-renderer", "canvas");
  const canvas = board.locator("canvas");
  expect(
    await canvas.evaluate((canvas: HTMLCanvasElement) => canvas.width > 0 && canvas.height > 0),
  ).toBe(true);
});

test("opened levels and saved boards work with the network off", {
  tag: "@fixed-origin",
}, async ({ page, context, browserName }) => {
  const origin = await offlineOrigin();
  const level = new URL(FIRST_LEVEL, origin.url).href;
  try {
    await page.goto(origin.url);
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller)
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
    });
    await page.goto(new URL("/sandbox", origin.url).href);
    await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
    await waitForSavedPage(page);
    await openFirstLevel(page, level);
    await waitForSavedPage(page);
    await origin.stop();
    await expect(fetch(origin.url)).rejects.toThrow();
    // Playwright #42775: WebKit offline emulation blocks service worker responses.
    // The stopped origin tests the real cache path on every browser.
    if (browserName !== "webkit") await context.setOffline(true);
    const response = await page.reload();
    expect(response?.fromServiceWorker()).toBe(true);
    await expect(cacheTile(page)).toBeEnabled({ timeout: 30_000 });
    // The cached renderer worker draws with WebGL on Chromium. The other projects draw with
    // the cached Canvas fallback, or with WebGL where the host has a GPU (support/webgl.ts).
    const drawn = (board: ReturnType<Page["getByRole"]>) =>
      browserName === "chromium"
        ? expect(board).toHaveAttribute("data-renderer-worker", "true")
        : expect(board).toHaveAttribute("data-renderer", /^(canvas|webgl)$/);
    await drawn(page.getByRole("application", { name: "System board" }));
    await solveFirstLevel(page);
    await page.goto(new URL("/sandbox", origin.url).href);
    const board = page.getByRole("application", { name: "System board", exact: true });
    await expect(board).toBeVisible();
    await drawn(board);
    await addBoardPart(page, "API server");
    await boardFileAction(page, "Save");
    await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
    await page.reload();
    await boardParts(page, 1, 0);
  } finally {
    await origin.stop();
  }
});
