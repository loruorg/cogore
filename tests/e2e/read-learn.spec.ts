import { expect, test } from "@playwright/test";

// Concept pages (/learn and /learn/{id}): indexed read pages built from the content pack.
// They are complete with JavaScript off: the definition, the two measured boards behind a
// radio switch, the key numbers, and links to levels, comparisons and Play.

test("concept pages are complete with JavaScript off and link to levels and Play", async ({
  browser,
  baseURL,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    const response = await page.goto("/learn/caching");
    expect(response?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveText("Caching");
    await expect(page).toHaveTitle("Caching: what it is and how it works | Cogore");
    await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute(
      "href",
      "https://cogore.com/learn/caching",
    );
    await expect(page.locator('head meta[name="robots"]')).toHaveAttribute(
      "content",
      "index, follow",
    );
    const description = (await page
      .locator('head meta[name="description"]')
      .getAttribute("content")) as string;
    expect([...description].length).toBeGreaterThanOrEqual(120);
    expect([...description].length).toBeLessThanOrEqual(155);
    await expect(page.locator(".learn-definition")).toContainText("0.1 ms");

    // The switch shows one board at a time. Both states and their results need no script.
    const board = page.locator(".learn-board");
    await expect(board.locator(".learn-state:visible")).toHaveCount(1);
    await expect(board.locator('.learn-state[data-state="a"] svg:visible')).toBeVisible();
    await board.locator(".learn-switch").getByText("Cache in front of the database").click();
    await expect(board.locator('.learn-state[data-state="b"] svg:visible')).toBeVisible();
    await expect(board.locator('.learn-state[data-state="a"]')).toBeHidden();
    const results = board.locator(".learn-results");
    await expect(results.locator("th", { hasText: "p99 latency" })).toBeVisible();
    await expect(results.locator('td[data-pass="false"]').first()).toBeVisible();
    await expect(results.locator('td[data-pass="true"]').first()).toBeVisible();

    // Key numbers come from the catalog, with units.
    await expect(page.locator(".learn-numbers td", { hasText: "0.1 ms" })).toBeVisible();
    await expect(page.locator(".learn-numbers td", { hasText: "4 USD/mo" })).toBeVisible();

    // Levels that teach it are level pages that exist; Play opens a level.
    const levels = page.locator(".level-related li a");
    expect(await levels.count()).toBeGreaterThanOrEqual(3);
    for (const link of (await levels.all()).slice(0, 3)) {
      const href = (await link.getAttribute("href")) ?? "";
      expect(href).toMatch(/^\/l\/[a-z0-9-]+$/);
      expect((await page.request.get(href, { maxRedirects: 0 })).status()).toBe(200);
    }
    await expect(page.getByRole("link", { name: "Play a level" })).toHaveAttribute(
      "href",
      /^\/play\/[a-z0-9-]+$/,
    );
    const comparison = page.locator(".learn-links a[href^='/vs/']").first();
    await expect(comparison).toBeVisible();
    expect((await page.request.get((await comparison.getAttribute("href")) ?? "")).status()).toBe(
      200,
    );

    // No raw ids or camelCase words in the visible text.
    const text = (await page.locator("main").innerText()).replaceAll("\n", " ");
    expect(text).not.toMatch(/\b(?:cache\.redis|db\.postgres|errorRate|cacheRead|hitRatio)\b/);
    expect(text).not.toContain(String.fromCodePoint(0x2014));

    // The index lists every core concept and the comparisons.
    expect((await page.goto("/learn"))?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveText("Concepts");
    expect(await page.locator(".learn-index-list a[href^='/learn/']").count()).toBe(40);
    expect(await page.locator(".learn-index-list a[href^='/vs/']").count()).toBeGreaterThanOrEqual(
      10,
    );
  } finally {
    await context.close();
  }
});

test("a level page links its concepts to their concept pages", async ({ page }) => {
  await page.goto("/l/signal-01");
  const link = page.locator(".level-concepts a", { hasText: "Caching" });
  await expect(link).toHaveAttribute("href", "/learn/caching");
});

test("concept pages are in the sitemap", async ({ request }) => {
  const index = await (await request.get("/sitemap.xml")).text();
  expect(index).toContain("https://cogore.com/sitemap-en-concept.xml");
  const concepts = await (await request.get("/sitemap-en-concept.xml")).text();
  expect(concepts).toContain("<loc>https://cogore.com/learn/caching</loc>");
  expect(concepts).toContain("<loc>https://cogore.com/learn</loc>");
});
