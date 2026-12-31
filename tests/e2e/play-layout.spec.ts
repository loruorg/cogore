import { expect, type Page, test } from "@playwright/test";
import { closeOpenReport, playAction, playIdle, scoredRun } from "./support/c-board";
import { FIRST_LEVEL, openFirstLevel, solveFirstLevel } from "./support/first-level";

/** One level of each type: build, fix, tune, survive, estimate, order, choose, path tune. */
const levelsByType = [
  "signal-01",
  "signal-12",
  "signal-10",
  "signal-20",
  "signal-05",
  "signal-03",
  "signal-08",
  "light-07",
];
/** Raw ids, camelCase and dotted keys (UX-05), and machine part names (EXP-08). */
const rawToken = /\b[a-z]+[A-Z]\w*\b|\b[a-z]+\.[a-z]+(\.[a-z]+)?\b|\bHTTP2\b|\bDb Kv\b/g;
/** Real product words that look like camelCase. */
const allowedTokens = new Set(["vCPU"]);

async function openLevel(page: Page, id: string) {
  await page.goto(`/play/${id}`);
  const play = page.getByRole("region", { name: "Play level", exact: true });
  await expect(play).toBeVisible({ timeout: 30_000 });
  await playIdle(page);
  return play;
}

/** Layout facts of the play screen, measured in the page. */
function measure(page: Page) {
  return page.evaluate(() => {
    const shown = (element: Element) => {
      const box = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      if (box.width === 0 || box.height === 0 || style.visibility === "hidden") return false;
      return box.bottom > 0 && box.top < innerHeight && box.right > 0 && box.left < innerWidth;
    };
    const controls = [
      ...document.querySelectorAll<HTMLElement>(".game button, .game a[href], .game select"),
    ].filter(shown);
    const board = document.querySelector(".board-surface")?.getBoundingClientRect();
    const stage = document.querySelector(".game-stage");
    const covered = (side: string) =>
      stage
        ? Number.parseFloat(getComputedStyle(stage).getPropertyValue(`--board-occluded-${side}`)) ||
          0
        : 0;
    const bar = document.querySelector(".play-dock");
    return {
      sideways: document.documentElement.scrollWidth > innerWidth,
      // The part of the screen height where the board shows with no panel over it.
      boardShare: board ? (board.height - covered("top") - covered("bottom")) / innerHeight : 0,
      barControls: bar ? [...bar.querySelectorAll("button")].filter(shown).length : 0,
      filled: controls.filter((element) =>
        element.matches(
          ".btn-primary:not(:disabled), .game[data-guided=place] .tray-part:not(:disabled)",
        ),
      ).length,
      statuses: document.querySelectorAll('[role="status"]').length,
      small: controls
        .filter((element) => {
          const box = element.getBoundingClientRect();
          return box.width < 43.5 || box.height < 43.5;
        })
        .map((element) => element.getAttribute("aria-label") || element.textContent?.trim()),
      nearEdge: controls
        .filter((element) => element.closest(".play-dock, .game-top"))
        .filter((element) => {
          const box = element.getBoundingClientRect();
          return box.left < 15.5 || innerWidth - box.right < 15.5;
        })
        .map((element) => element.getAttribute("aria-label") || element.textContent?.trim()),
    };
  });
}

test("a guest's first visit to the home page and the first level sends no API request (LAND-08)", async ({
  page,
}) => {
  const api: string[] = [];
  page.context().on("request", (request) => {
    if (new URL(request.url()).pathname.startsWith("/v1/")) api.push(request.url());
  });
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  await openFirstLevel(page);
  await page.waitForLoadState("networkidle");
  await page.waitForTimeout(1_500);
  expect(api).toEqual([]);
});

test("phones keep the board in front with one dock in every state (UX-03b, EXP-07)", async ({
  page,
  isMobile,
}) => {
  test.skip(!isMobile, "The phone layout budget.");
  await page.setViewportSize({ width: 390, height: 844 });
  await openFirstLevel(page);
  // The guide of the first level shows once; Skip puts it away for good.
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  await expect(page.locator(".coach-card")).toHaveCount(0);
  await playIdle(page);
  const idle = await measure(page);
  expect(idle.sideways).toBe(false);
  expect(idle.boardShare).toBeGreaterThanOrEqual(0.6);
  expect(idle.barControls).toBeLessThanOrEqual(6);
  expect(idle.filled).toBeLessThanOrEqual(1);
  expect(idle.statuses).toBe(1);
  expect(idle.small).toEqual([]);
  expect(idle.nearEdge).toEqual([]);
  // A visual run in progress keeps the same budget.
  await playAction(page, "Watch run");
  await expect(page.getByRole("button", { name: "Pause", exact: true })).toBeVisible();
  const running = await measure(page);
  expect(running.filled).toBeLessThanOrEqual(1);
  expect(running.statuses).toBe(1);
  expect(running.sideways).toBe(false);
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await playIdle(page);
  // A failed report is a half-height sheet with its main action in view.
  const failed = await scoredRun(page, false);
  const sheet = await failed.boundingBox();
  expect(sheet?.height ?? 900).toBeLessThanOrEqual(844 * 0.62);
  await expect(failed.getByRole("button", { name: "Fix it", exact: true })).toBeInViewport({
    ratio: 1,
  });
  const report = await measure(page);
  expect(report.filled).toBe(1);
  expect(report.small).toEqual([]);
  expect(report.sideways).toBe(false);
  await closeOpenReport(page);
  // A passed report shows Next level with no scroll.
  const passed = await solveFirstLevel(page);
  await expect(passed.getByRole("link", { name: "Next level", exact: true })).toBeInViewport({
    ratio: 1,
  });
  expect((await measure(page)).filled).toBe(1);
});

test("desktop keeps the zoom controls in a corner clear of the dock and one filled button (EXP-07)", async ({
  page,
  isMobile,
}) => {
  test.skip(isMobile, "The desktop layout.");
  await openFirstLevel(page);
  const zoom = await page.locator(".play-zoom").boundingBox();
  const dock = await page.locator(".play-dock").boundingBox();
  const board = await page.locator(".board-surface").boundingBox();
  expect(zoom && dock && board).toBeTruthy();
  if (zoom && dock && board) {
    expect(zoom.x).toBeGreaterThan(dock.x + dock.width);
    expect(zoom.y + zoom.height).toBeGreaterThan(board.y + board.height - 120);
  }
  const idle = await measure(page);
  expect(idle.filled).toBe(1);
  expect(idle.barControls).toBeLessThanOrEqual(6);
  expect(idle.statuses).toBe(1);
  const report = await solveFirstLevel(page);
  const panel = await report.boundingBox();
  // The report is a right panel, and the board refits beside it.
  expect(panel && board && panel.x > board.x + board.width / 2).toBe(true);
  expect((await measure(page)).filled).toBe(1);
});

test.describe("with JavaScript off", () => {
  test.use({ javaScriptEnabled: false });
  test("a play page shows the board picture, the title, the brief and the limits (EXP-16)", async ({
    page,
  }) => {
    await page.goto(FIRST_LEVEL);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Overloaded database");
    await expect(page.locator(".play-static-board svg:visible").first()).toBeVisible();
    await expect(page.getByText("Users send 2,000 requests/s.", { exact: false })).toBeVisible();
    await expect(page.getByText(/Parts you can add: .*Redis cache/)).toBeVisible();
    await expect(page.getByText("Budget: 20 USD/mo.", { exact: false })).toBeVisible();
    await expect(page.locator(".mission-noscript")).toHaveText(
      "Turn on JavaScript to play this level.",
    );
    await expect(page.locator("body")).not.toContainText(/Opening the (board|level)/);
  });
});

test("play pages show no raw ids, camelCase or dotted tokens (UX-05, EXP-08)", async ({ page }) => {
  test.setTimeout(120_000);
  for (const id of levelsByType) {
    const play = await openLevel(page, id);
    // Every text node, one by one: visible text, board labels and the structure list.
    const text = await play.evaluate((element) => {
      const nodes: string[] = [];
      const walk = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
      while (walk.nextNode())
        if (!walk.currentNode.parentElement?.closest("style, script"))
          nodes.push(walk.currentNode.textContent ?? "");
      return nodes.join("\n");
    });
    const found = (text.match(rawToken) ?? []).filter((token) => !allowedTokens.has(token));
    expect(found, id).toEqual([]);
  }
  // The failed report of the first level, in its own words.
  await openLevel(page, "signal-01");
  const report = await scoredRun(page, false);
  const found = ((await report.innerText()).match(rawToken) ?? []).filter(
    (token) => !allowedTokens.has(token),
  );
  expect(found).toEqual([]);
});

test("the report takes focus, says the result once and Esc returns to Run (A11Y-05, UX-04)", async ({
  page,
}) => {
  await openFirstLevel(page);
  await page.getByRole("button", { name: "Run", exact: true }).click();
  const report = page.locator(".play-report");
  await expect(report.locator(".report-verdict")).toHaveText("Failed", { timeout: 30_000 });
  await expect(page.locator("#play-report-title")).toBeFocused();
  await expect(report.locator(".report-time")).toHaveText(/^ ?at \d+:\d{2}$/);
  await expect(page.locator('[aria-live="assertive"]')).toHaveText(
    /^Failed at \d+:\d{2}\. p99 latency [\d.]+ (ms|s)\. Target under 200 ms\.$/,
  );
  await expect(page.locator('[role="status"]')).toHaveCount(1);
  // Post-mortem rows: part names from the catalog, a unit after numbers, time order.
  const causes = report.locator(".report-causes li");
  await expect(causes.first()).toBeVisible();
  const rows = await causes.allInnerTexts();
  expect(rows.join("\n")).toContain("Postgres");
  const times = rows.map((row) => {
    const [minutes = 0, seconds = 0] = (row.match(/^(\d+):(\d{2})/)?.slice(1) ?? []).map(Number);
    return minutes * 60 + seconds;
  });
  expect(times).toEqual([...times].sort((a, b) => a - b));
  for (const value of await report.locator(".report-target-value").allInnerTexts())
    expect(value).toMatch(/^[\d.,]+ ?(ms|s|%|USD\/mo)$/);
  await page.keyboard.press("Escape");
  await expect(report).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Run", exact: true })).toBeFocused();
});

test("a better passing run shows the personal-best line (RET-10b)", async ({ page }) => {
  await solveFirstLevel(page);
  await closeOpenReport(page);
  // An older best on this device that cost more.
  await page.evaluate(
    () =>
      new Promise<void>((resolve, reject) => {
        const open = indexedDB.open("cogore-local");
        open.onerror = () => reject(open.error);
        open.onsuccess = () => {
          const db = open.result;
          const tx = db.transaction("progress", "readwrite");
          const store = tx.objectStore("progress");
          const read = store.get("signal-01");
          read.onsuccess = () => store.put({ ...read.result, bestCost: 55 });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => reject(tx.error);
        };
      }),
  );
  const report = await scoredRun(page, true);
  await expect(report.locator(".report-best")).toHaveText(
    "New best: cost 16 USD/mo, was 55 USD/mo.",
  );
});

// Firefox and WebKit cannot route the requests of a page that the service worker controls,
// and the worker can take control during the test. The routes must see every request.
test.describe("report histograms", () => {
  test.use({ serviceWorkers: "block" });

  test("the report shows three histograms with the player's bin, and hides them on an API error (RET-10b)", async ({
    page,
  }) => {
    await page.goto("/");
    test.skip(
      await page.getByText("Your progress stays on this device.").isVisible(),
      "Histograms need the accounts switch.",
    );
    const bins = (edges: number[], counts: number[]) =>
      counts.map((count, index) => ({ lower: edges[index], upper: edges[index + 1], count }));
    let fail = false;
    await page.context().route("**/v1/levels/signal-01/histograms", async (route) => {
      const origin = new URL(page.url()).origin;
      const headers = {
        "access-control-allow-origin": origin,
        "access-control-allow-credentials": "true",
        "access-control-allow-headers": "content-type,x-cogore-csrf",
      };
      if (route.request().method() === "OPTIONS") return route.fulfill({ status: 204, headers });
      if (fail) return route.fulfill({ status: 503, headers, json: { detail: "Down." } });
      return route.fulfill({
        headers,
        json: {
          levelRef: "signal-01",
          updatedAt: "2026-10-11T00:00:00Z",
          cost: bins([0, 10, 20, 30, 40], [5, 8, 12, 3]),
          p99: bins([0, 50, 100, 150, 200], [4, 10, 9, 5]),
          parts: bins([0, 2, 4, 6, 8], [1, 6, 14, 7]),
        },
      });
    });
    const report = await solveFirstLevel(page);
    const charts = report.locator(".report-histogram");
    await expect(charts).toHaveCount(3);
    for (const chart of await charts.all()) {
      await expect(chart.locator("rect[data-you]")).toHaveCount(1);
      await expect(chart.locator(".report-histogram-you")).toHaveText("You");
    }
    await expect(
      report.getByRole("img", { name: /^Monthly cost: you 16 USD\/mo\./ }),
    ).toBeVisible();
    // An API error hides the section; the rest of the report stays.
    await closeOpenReport(page);
    fail = true;
    await page.evaluate(
      () =>
        new Promise<void>((resolve) => {
          const open = indexedDB.open("cogore-local");
          open.onsuccess = () => {
            const tx = open.result.transaction("histograms", "readwrite");
            tx.objectStore("histograms").clear();
            tx.oncomplete = () => {
              open.result.close();
              resolve();
            };
          };
        }),
    );
    const again = await scoredRun(page, true);
    await expect(again.locator(".report-histograms")).toHaveCount(0);
    await expect(again.getByRole("link", { name: "Next level", exact: true })).toBeVisible();
  });
});
