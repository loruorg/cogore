import { expect, type Page, test } from "@playwright/test";
import { offlineOrigin, waitForSavedPage } from "./support/offline-origin";
import {
  checkPathResult,
  openPathCore,
  pathCoreFixture,
  pathWrongEstimate,
  setPathEstimate,
  setPathOrder,
  setPathTune,
} from "./support/path-core";
import { pathPackOrigin } from "./support/path-pack-origin";

type GradeWindow = Window & { pathGradeReplies?: string[] };
const PATH_IDS = ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] as const;
async function waitForControl(page: Page) {
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready;
    if (!navigator.serviceWorker.controller)
      await new Promise<void>((resolve) =>
        navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
          once: true,
        }),
      );
  });
}
for (const id of PATH_IDS) {
  test(`${id} keeps the exact worker grade after the fixed origin stops`, async ({
    page,
    context,
    baseURL,
    browserName,
  }) => {
    test.setTimeout(60_000);
    if (!baseURL) throw new Error("The Path offline gate needs its fixed site origin.");
    const origin = await offlineOrigin(new URL(baseURL).origin);
    let packs: Awaited<ReturnType<typeof pathPackOrigin>> | undefined;
    try {
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      const state = await context.storageState();
      expect(state.cookies).toEqual([]);
      expect(state.origins).toEqual([]);
      await page.addInitScript(() => {
        const target = window as GradeWindow;
        target.pathGradeReplies = [];
        const NativeWorker = window.Worker;
        window.Worker = class extends NativeWorker {
          constructor(url: string | URL, options?: WorkerOptions) {
            super(url, options);
            this.addEventListener("message", (event) => {
              const value: unknown = event.data?.value;
              if (!value || typeof value !== "object") return;
              const grade = value as Record<string, unknown>;
              if (grade.report && Array.isArray(grade.hash) && grade.finalFrame === null)
                target.pathGradeReplies?.push(JSON.stringify(grade));
            });
          }
        };
      });
      if (process.env.TEST_PATH_PACK_ORIGIN) {
        packs = await pathPackOrigin(process.env.TEST_PATH_PACK_ORIGIN, origin.url);
        expect(packs.url).not.toBe(origin.url);
        const asset = await page.request.get(`${packs.url}/packs/path-builds.json`, {
          headers: { Origin: origin.url },
        });
        expect(asset.status()).toBe(200);
        expect(asset.headers()["access-control-allow-origin"]).toBe(origin.url);
      }
      await openPathCore(page, id);
      const level = pathCoreFixture(id);
      if (id === "metal-01" || id === "light-01")
        await setPathEstimate(page, id, level.estimate.answer);
      else if (id === "fabric-03")
        await page
          .getByRole("radio", { name: pathCoreFixture(id, true).options.tensor, exact: true })
          .check();
      else if (id === "light-02") await setPathOrder(page, level.orderPuzzle.solution);
      else await setPathTune(page, 1500, 1.35);
      await checkPathResult(page, true, 3);
      const live = await page.evaluate(() => (window as GradeWindow).pathGradeReplies?.at(-1));
      expect(live).toBeTruthy();
      if (!live) throw new Error("The live worker grade is missing.");
      const expected = JSON.parse(live);
      expect(expected.hash).toHaveLength(32);
      expect(expected.report.pass).toBe(true);
      expect(expected.report.stars).toBe(3);
      await waitForControl(page);
      // The worker saves the page that installed it.
      await waitForSavedPage(page);
      await origin.stop();
      await packs?.stop();
      await expect(fetch(origin.url)).rejects.toThrow();
      if (packs) await expect(fetch(packs.url)).rejects.toThrow();
      if (browserName !== "webkit") await context.setOffline(true);
      const response = await page.reload();
      expect(response?.fromServiceWorker()).toBe(true);
      await checkPathResult(page, true, 3);
      const offline = await page.evaluate(() => (window as GradeWindow).pathGradeReplies?.at(-1));
      expect(offline).toBe(live);
      if (!offline) throw new Error("The offline worker grade is missing.");
      expect(errors).toEqual([]);
      await test.info().attach(`${id}-exact-offline-grade`, {
        contentType: "application/json",
        body: Buffer.from(
          JSON.stringify({
            origin: origin.url,
            packs: packs?.url,
            live: expected,
            offline: JSON.parse(offline),
          }),
        ),
      });
    } finally {
      await context.setOffline(false);
      await page.close();
      await origin.stop();
      await packs?.stop();
    }
  });
}

/** Answer wrong, then right, and check both grades. */
async function playWrongThenRight(page: Page, id: (typeof PATH_IDS)[number]) {
  const level = pathCoreFixture(id);
  if (id === "metal-01" || id === "light-01") {
    await setPathEstimate(page, id, pathWrongEstimate[id]);
    await checkPathResult(page, false);
    await setPathEstimate(page, id, level.estimate.answer);
  } else if (id === "fabric-03") {
    const words = pathCoreFixture(id, true);
    await page.getByRole("radio", { name: words.options.offload, exact: true }).check();
    await checkPathResult(page, false);
    await page.getByRole("radio", { name: words.options.tensor, exact: true }).check();
  } else if (id === "light-02") {
    expect(level.orderPuzzle.steps).not.toEqual(level.orderPuzzle.solution);
    await setPathOrder(page, level.orderPuzzle.steps);
    await checkPathResult(page, false);
    await setPathOrder(page, level.orderPuzzle.solution);
  } else {
    await setPathTune(page, 1000, 1);
    await checkPathResult(page, false);
    await setPathTune(page, 1500, 1.35);
  }
  await checkPathResult(page, true, 3);
}

test("the first install saves the shell only", async ({ page, baseURL }) => {
  test.setTimeout(60_000);
  if (!baseURL) throw new Error("The Path offline gate needs its fixed site origin.");
  const origin = await offlineOrigin(new URL(baseURL).origin);
  try {
    await page.goto("/");
    await waitForControl(page);
    const paths = await page.evaluate(async () => {
      const names = await caches.keys();
      const keys = await Promise.all(
        names.map(async (name) => (await (await caches.open(name)).keys()).map((r) => r.url)),
      );
      return keys.flat().map((url) => new URL(url).pathname);
    });
    expect(paths).toContain("/");
    expect(paths.length).toBeLessThan(150);
    expect(paths.filter((path) => path.startsWith("/packs/path"))).toEqual([]);
    expect(paths.filter((path) => path.startsWith("/play/"))).toEqual([]);
    expect(paths.filter((path) => path.endsWith(".wasm"))).toEqual([]);
  } finally {
    await page.close();
    await origin.stop();
  }
});

for (const id of PATH_IDS) {
  test(`${id}: a Path level played once online plays offline after the page and pack origins stop`, async ({
    page,
    context,
    baseURL,
    browserName,
  }) => {
    test.setTimeout(90_000);
    if (!baseURL) throw new Error("The Path offline gate needs its fixed site origin.");
    const origin = await offlineOrigin(new URL(baseURL).origin);
    let packs: Awaited<ReturnType<typeof pathPackOrigin>> | undefined;
    try {
      const state = await context.storageState();
      expect(state.cookies).toEqual([]);
      expect(state.origins).toEqual([]);
      if (process.env.TEST_PATH_PACK_ORIGIN)
        packs = await pathPackOrigin(process.env.TEST_PATH_PACK_ORIGIN, origin.url);
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      // Path packs load on first use: the first visit installs the worker, then the level
      // is played once online.
      const start = await context.newPage();
      await start.goto("/");
      await waitForControl(start);
      await start.close();
      await openPathCore(page, id);
      await playWrongThenRight(page, id);
      await waitForSavedPage(page);
      await origin.stop();
      await packs?.stop();
      await expect(fetch(origin.url)).rejects.toThrow();
      if (packs) await expect(fetch(packs.url)).rejects.toThrow();
      if (browserName !== "webkit") await context.setOffline(true);
      const home = await page.goto("/");
      expect(home?.fromServiceWorker()).toBe(true);
      const response = await page.goto(`/play/${id}`);
      expect(response?.fromServiceWorker()).toBe(true);
      await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible();
      await playWrongThenRight(page, id);
      expect(errors).toEqual([]);
    } finally {
      await context.setOffline(false);
      await page.close();
      await origin.stop();
      await packs?.stop();
    }
  });
}
