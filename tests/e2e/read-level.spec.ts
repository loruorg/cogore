import { expect, test } from "@playwright/test";

// Level pages (/l/{id}): the indexed read page of each level. They are complete with
// JavaScript off and link to the play screen, which is noindex.

test("level pages are complete with JavaScript off and link to Play", async ({
  browser,
  baseURL,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    // A Build level: brief, board picture, spec plate, related levels.
    const response = await page.goto("/l/signal-01");
    expect(response?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveText("Overloaded database");
    await expect(page.locator(".level-meta")).toContainText("Build");
    await expect(page.locator(".level-brief")).toContainText("2,000 requests/s");
    const play = page.getByRole("link", { name: "Play level" });
    await expect(play).toBeVisible();
    await expect(play).toHaveAttribute("href", "/play/signal-01");
    await expect(page.locator(".level-board svg:visible")).toBeVisible();
    const plate = page.locator(".level-plate");
    await expect(plate.getByRole("heading", { name: "Goals and limits" })).toBeVisible();
    await expect(plate.locator("dt", { hasText: "p99 latency" })).toBeVisible();
    await expect(plate.locator("dd", { hasText: "under 200 ms" })).toBeVisible();
    await expect(plate.locator("dd", { hasText: "under 20 USD/mo" })).toBeVisible();
    // No raw ids or camelCase words in the visible text.
    const text = (await page.locator("main").innerText()).replaceAll("\n", " ");
    expect(text).not.toMatch(/\b(?:cache\.redis|db\.postgres|errorRate|budgetUsdPerMonth)\b/);
    // Related levels are level pages that exist.
    const related = page.locator(".level-related li a");
    expect(await related.count()).toBeGreaterThanOrEqual(3);
    for (const link of (await related.all()).slice(0, 3)) {
      const href = (await link.getAttribute("href")) ?? "";
      expect(href).toMatch(/^\/l\/[a-z0-9-]+$/);
      expect((await page.request.get(href, { maxRedirects: 0 })).status()).toBe(200);
    }
    await expect(
      page.locator(".level-related").getByRole("link", { name: "All levels" }),
    ).toHaveAttribute("href", "/map");

    // A Choose level shows its options in place of a board.
    await page.goto("/l/cache-05");
    await expect(page.locator(".level-meta")).toContainText("Choose");
    await expect(page.locator(".level-question h2")).toHaveText("Options");
    // cache-05 has three options: write-back, write-around and write-through.
    await expect(page.locator(".level-question li")).toHaveCount(3);
    await expect(page.locator(".level-plate dt", { hasText: "Parts you can add" })).toHaveCount(0);

    // A path lab level keeps its board and shows its span.
    await page.goto("/l/light-07");
    await expect(page.locator(".level-meta")).toContainText("Planet");
    await expect(page.locator(".level-board svg:visible")).toBeVisible();
    await expect(page.getByRole("link", { name: "Play level" })).toHaveAttribute(
      "href",
      "/play/light-07",
    );

    // A core boss has no level page. When it is the next step, its link opens Play.
    await page.goto("/l/signal-15");
    for (const link of await page.locator(".level-related li a").all()) {
      const href = (await link.getAttribute("href")) ?? "";
      expect(href).toMatch(/^\/(?:l\/[a-z0-9-]+|play\/boss-[a-z0-9-]+|map)$/);
      expect((await page.request.get(href, { maxRedirects: 0 })).status()).toBe(200);
    }
  } finally {
    await context.close();
  }
});

test("the play screen is noindex with its own canonical, and the level page is indexed", async ({
  page,
}) => {
  await page.goto("/play/signal-01");
  await expect(page.locator('head meta[name="robots"]')).toHaveAttribute(
    "content",
    "noindex, follow",
  );
  await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute(
    "href",
    "https://cogore.com/play/signal-01",
  );
  await expect(page.locator('head script[type="application/ld+json"]')).toHaveCount(0);
  await page.goto("/l/signal-01");
  await expect(page.locator('head meta[name="robots"]')).toHaveAttribute(
    "content",
    "index, follow",
  );
  await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute(
    "href",
    "https://cogore.com/l/signal-01",
  );
  await expect(page).toHaveTitle("Overloaded database: system design level | Cogore");
});

test.describe("player results", () => {
  // The mock must handle the cross-origin request before a service worker can answer it.
  test.use({ serviceWorkers: "block" });
  test("results load only near the screen and draw three histograms", async ({ page }) => {
    let requests = 0;
    await page.context().route("**/v1/levels/signal-01/histograms", async (route) => {
      const headers = {
        "access-control-allow-origin": new URL(page.url()).origin,
        "access-control-allow-credentials": "true",
        "access-control-allow-headers": "content-type,x-cogore-csrf",
      };
      if (route.request().method() === "OPTIONS") return route.fulfill({ status: 204, headers });
      requests++;
      await route.fulfill({
        headers,
        json: {
          levelRef: "signal-01",
          updatedAt: "2026-10-12T00:00:00Z",
          cost: [
            { lower: 8, upper: 16, count: 3 },
            { lower: 16, upper: 32, count: 9 },
          ],
          p99: [
            { lower: 64, upper: 128, count: 7 },
            { lower: 128, upper: 256, count: 5 },
          ],
          parts: [
            { lower: 4, upper: 5, count: 10 },
            { lower: 5, upper: 6, count: 2 },
          ],
        },
      });
    });
    await page.goto("/l/signal-01");
    const section = page.locator("[data-level-stats]");
    test.skip((await section.count()) === 0, "Player results need the accounts build.");
    const below = await section.evaluate(
      (element) => element.getBoundingClientRect().top > innerHeight + 200,
    );
    if (below) {
      await page.waitForTimeout(300);
      expect(requests).toBe(0);
    }
    await section.scrollIntoViewIfNeeded();
    await expect(section.locator("figure.level-stat")).toHaveCount(3);
    expect(requests).toBe(1);
    await expect(section.locator("figure.level-stat").first()).toContainText("Monthly cost");
    await expect(section.locator('figure[data-metric="p99"] svg')).toHaveAttribute(
      "aria-label",
      "p99 latency: most runs from 64 ms to 128 ms.",
    );
    await expect(section.locator("[data-stats-note]")).toBeHidden();
  });
});
