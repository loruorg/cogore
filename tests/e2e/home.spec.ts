import { expect, type Page, test } from "@playwright/test";

// Home: the start of the pretraining path, the board game section with its live
// board, and "Continue" for a returning player (HOME-01). The study parts are in study.spec.ts. Progress lives in IndexedDB, so the tests seed it there.

interface CoreLevel {
  id: string;
  title: string;
  concepts: string[];
}

async function coreLevels(page: Page): Promise<CoreLevel[]> {
  return JSON.parse((await page.locator("#home-core").textContent()) ?? "[]") as CoreLevel[];
}

/** Writes passed levels into the local progress store, as the play screen does. */
async function seedPasses(page: Page, passes: { levelRef: string; daysAgo: number }[]) {
  await page.evaluate(async (rows) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const open = indexedDB.open("cogore-local", 4);
      open.onupgradeneeded = () => {
        const d = open.result;
        for (const name of ["guest", "settings", "localAttempts", "uploadReceipts", "boardState"])
          if (!d.objectStoreNames.contains(name)) d.createObjectStore(name);
        if (!d.objectStoreNames.contains("progress"))
          d.createObjectStore("progress", { keyPath: "levelRef" });
        if (!d.objectStoreNames.contains("outbox"))
          d.createObjectStore("outbox", { keyPath: "id" });
        if (!d.objectStoreNames.contains("histograms"))
          d.createObjectStore("histograms", { keyPath: "levelRef" });
        if (!d.objectStoreNames.contains("boards"))
          d.createObjectStore("boards", { keyPath: "id" });
      };
      open.onsuccess = () => resolve(open.result);
      open.onerror = () => reject(open.error);
    });
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction("progress", "readwrite");
      for (const row of rows) {
        const at = new Date(Date.now() - row.daysAgo * 86_400_000).toISOString();
        const report = { pass: true, stars: 3, costUsdMonth: 16, p99Ms: 68, parts: 3 };
        tx.objectStore("progress").put({
          levelRef: row.levelRef,
          bestReport: report,
          stars: 3,
          attempts: 1,
          bestCost: 16,
          bestP99: 68,
          bestParts: 3,
          firstPassAt: at,
          updatedAt: at,
        });
      }
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
    db.close();
  }, passes);
}

async function visibleProblems(page: Page) {
  return page.evaluate(() => {
    const coarse = matchMedia("(pointer: coarse)").matches;
    const shown = (element: Element) => {
      const box = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return box.width > 0 && box.height > 0 && style.visibility !== "hidden";
    };
    const controls = [
      ...document.querySelectorAll(".site-header a, .landing a[href], .landing button"),
    ]
      .filter(shown)
      // The parts on a board repeat the list of the path for a pointer.
      .filter((element) => !element.closest("svg"));
    return {
      sideways: document.documentElement.scrollWidth > innerWidth,
      small: coarse
        ? controls
            .filter((element) => {
              const box = element.getBoundingClientRect();
              return box.height < 44 || box.width < 44;
            })
            .map((element) => element.textContent?.trim())
        : [],
      filled: [...document.querySelectorAll(".btn-primary")].filter((element) => {
        const box = element.getBoundingClientRect();
        return shown(element) && box.top < innerHeight && box.bottom > 0;
      }).length,
    };
  });
}

test("home uses the shared site header: the wordmark and the nav strip", async ({ page }) => {
  await page.goto("/");
  const stars = await page.request.get("/stars.json");
  expect(stars.status()).toBe(200);
  const { stars: count } = await stars.json();
  expect(count === null || (Number.isSafeInteger(count) && count >= 0)).toBe(true);
  const header = page.locator(".site-header");
  await expect(header.getByRole("link", { name: "Cogore home" })).toBeVisible();
  const strip = header.locator(".site-strip");
  await expect(strip).toHaveCount(1);
  const play = strip.getByRole("link", { name: "Play", exact: true });
  if (await play.isVisible()) await expect(play).toHaveAttribute("href", "/map");
  else await expect(page.getByRole("button", { name: "Menu", exact: true })).toBeVisible();
});

test("a first visit keeps the landing and its one action, with no API request (HOME-01, LAND-08)", async ({
  page,
}) => {
  const api: string[] = [];
  page.context().on("request", (request) => {
    if (new URL(request.url()).pathname.startsWith("/v1/")) api.push(request.url());
  });
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  const start = page.locator(".landing-hero .btn-primary");
  await expect(start).toHaveAttribute("href", /^\/(?:paths|lessons)/);
  const play = page.locator(".landing-game").getByRole("link", { name: "Play level 1" });
  await expect(play).toHaveAttribute("href", "/play/signal-01");
  await expect(page.locator("[data-home-where]")).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("cogore:study-home"))).toBeNull();
  expect(api).toEqual([]);
});

test("a returning player gets Continue to the next core level and one review line (HOME-01)", async ({
  page,
}) => {
  await page.goto("/");
  const core = await coreLevels(page);
  expect(core.length).toBeGreaterThan(2);
  const [first, second] = core;
  if (!first || !second) throw new Error("The core path needs two levels.");
  await seedPasses(page, [{ levelRef: first.id, daysAgo: 40 }]);
  await page.reload();
  const hero = page.locator(".landing-game");
  const go = hero.getByRole("link", { name: `Continue: ${second.title}`, exact: true });
  await expect(go).toHaveAttribute("href", `/play/${second.id}`);
  await expect(hero.locator("[data-home-where]")).toHaveText(`Level 2 of ${core.length}`);
  // The concept of the first level faded after 40 days, unless the next level teaches it.
  const faded = first.concepts.filter((concept) => !second.concepts.includes(concept));
  if (faded.length) {
    const review = hero.locator("[data-home-line]").getByRole("link", { name: /^Review: / });
    await expect(review).toHaveAttribute("href", `/play/${first.id}`);
  }
  expect((await visibleProblems(page)).filled).toBe(1);
});

test("a player who finished the core path gets the map as the next step", async ({ page }) => {
  await page.goto("/");
  const core = await coreLevels(page);
  await seedPasses(
    page,
    core.map((level) => ({ levelRef: level.id, daysAgo: 1 })),
  );
  await page.reload();
  const hero = page.locator(".landing-game");
  await expect(hero.getByRole("link", { name: "Open the map", exact: true })).toHaveAttribute(
    "href",
    "/map",
  );
  await expect(hero.locator("[data-home-where]")).toHaveText("You finished the core path.");
});

test("the live board replaces the poster in the same box, and stops off screen", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "The live board needs WebGL in the page.");
  await page.goto("/");
  const stage = page.locator("[data-hero-stage]");
  await stage.scrollIntoViewIfNeeded();
  const before = await stage.boundingBox();
  await expect(stage).toHaveClass(/is-live/, { timeout: 30_000 });
  await expect(stage.locator("canvas")).toHaveCount(1);
  const after = await stage.boundingBox();
  expect(Math.abs((after?.height ?? 0) - (before?.height ?? 0))).toBeLessThan(1);
  // The goal chip follows the story: it goes hot while the cache is off the board.
  await expect(page.locator("[data-hero-goal]")).toHaveAttribute("data-state", "hot", {
    timeout: 12_000,
  });
});

test("reduced motion keeps the static poster and loads no 3D code", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const scripts: string[] = [];
  page.on("request", (request) => {
    if (request.resourceType() === "script") scripts.push(request.url());
  });
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  await page.locator("[data-hero-stage]").scrollIntoViewIfNeeded();
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        if ("requestIdleCallback" in window) requestIdleCallback(() => resolve());
        else setTimeout(resolve, 350);
      }),
  );
  await expect(page.locator(".h3-poster")).toBeVisible();
  await expect(page.locator("[data-hero-stage] canvas")).toHaveCount(0);
  expect(scripts.filter((url) => /three|scene-live/.test(url))).toEqual([]);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });

  test("the header and the landing are complete and fit the screen", async ({ page }) => {
    await page.goto("/");
    await expect(
      page.locator(".site-header").getByRole("link", { name: "Cogore home" }),
    ).toBeVisible();
    await expect(page.locator(".landing-hero .btn-primary")).toBeVisible();
    await expect(
      page.locator(".landing-game").getByRole("link", { name: "Play level 1" }),
    ).toBeVisible();
    await expect(page.getByRole("img", { name: /^A circuit board in 3D\./ })).toBeVisible();
    const stages = page.locator(".stage-topics");
    await expect(stages).toHaveCount(8);
    for (const stage of await stages.all())
      await expect(stage.locator('a[href^="/lessons"]:visible').first()).toBeVisible();
    expect((await visibleProblems(page)).sideways).toBe(false);
  });
});

// One test for each width: a trace for each closed context can take 30 s on a busy host.
for (const width of [320, 390, 768, 1024, 1440]) {
  test(`home fits ${width} px with 44 px targets on touch, first visit and returning`, async ({
    browser,
    baseURL,
  }, info) => {
    test.setTimeout(120_000);
    if (!baseURL) throw new Error("A local test base URL is required.");
    const touch = width < 1024;
    const context = await browser.newContext({
      baseURL,
      viewport: { width, height: 900 },
      hasTouch: touch,
      isMobile: touch && browser.browserType().name() !== "firefox",
    });
    const page = await context.newPage();
    await page.goto("/");
    const first = await visibleProblems(page);
    expect(first.sideways, `first visit at ${width}`).toBe(false);
    expect(first.small, `first visit at ${width}`).toEqual([]);
    expect(first.filled, `first visit at ${width}`).toBe(1);
    const core = await coreLevels(page);
    await seedPasses(page, [
      { levelRef: core[0]?.id ?? "signal-01", daysAgo: 40 },
      { levelRef: core[1]?.id ?? "signal-03", daysAgo: 39 },
    ]);
    await page.reload();
    await expect(page.locator("[data-home-where]")).toBeVisible();
    const back = await visibleProblems(page);
    expect(back.sideways, `returning at ${width}`).toBe(false);
    expect(back.small, `returning at ${width}`).toEqual([]);
    expect(back.filled, `returning at ${width}`).toBe(1);
    if (info.project.name === "desktop-chromium" && (width === 390 || width === 1440)) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      for (const colorScheme of ["dark", "light"] as const) {
        await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
        await expect(page.locator("html")).toHaveAttribute(
          "data-theme",
          colorScheme === "dark" ? "oxblood" : "white-mask",
        );
        for (const selector of [".stage", ".landing-game"]) {
          await page
            .locator(selector)
            .first()
            .evaluate((section) => section.scrollIntoView({ block: "center" }));
          await page.screenshot({
            path: info.outputPath(`home-${width}-${colorScheme}-${selector.slice(1)}.png`),
          });
        }
      }
    }
    await context.close();
  });
}
