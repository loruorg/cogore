import { expect, test } from "@playwright/test";

// Comparison pages (/vs/{a}-vs-{b}): one aligned table per case with the simulator
// results of both choices, the two boards, and links to Play and the concepts.

test("comparison pages are complete with JavaScript off", async ({ browser, baseURL }) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    const response = await page.goto("/vs/round-robin-vs-least-connections");
    expect(response?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveText("Round robin vs least connections");
    await expect(page.locator('head link[rel="canonical"]')).toHaveAttribute(
      "href",
      "https://cogore.com/vs/round-robin-vs-least-connections",
    );
    await expect(page.getByRole("link", { name: "Play the level" })).toHaveAttribute(
      "href",
      "/play/scale-02",
    );

    // Case 1: round robin misses the goal, least connections meets it.
    const first = page.locator(".vs-case").first();
    await expect(first.getByRole("heading", { name: "Case 1" })).toBeVisible();
    const head = first.locator("thead th");
    await expect(head.nth(2)).toHaveText("Round robin");
    await expect(head.nth(3)).toHaveText("Least connections");
    const p99 = first.locator("tbody tr", { hasText: "p99 latency" });
    await expect(p99.locator("td").nth(1)).toHaveAttribute("data-pass", "false");
    await expect(p99.locator("td").nth(2)).toHaveAttribute("data-pass", "true");
    await expect(first.locator(".vs-boards svg:visible")).toHaveCount(2);

    // Case 2: at light load both choices meet the goal.
    const second = page.locator(".vs-case").nth(1);
    await expect(second.locator('td[data-pass="false"]')).toHaveCount(0);

    const concept = page.locator(".learn-links a[href='/learn/load-balancing']");
    await expect(concept).toBeVisible();
    const text = (await page.locator("main").innerText()).replaceAll("\n", " ");
    expect(text).not.toMatch(/\b(?:errorRate|net\.lb\.l7|svc\.api)\b/);
  } finally {
    await context.close();
  }
});

test("phones see no sideways scroll on concept and comparison pages", async ({
  browser,
  baseURL,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({
    baseURL,
    viewport: { width: 320, height: 720 },
    hasTouch: true,
    isMobile: true,
  });
  const page = await context.newPage();
  try {
    for (const path of ["/learn/caching", "/vs/sync-replication-vs-async-replication", "/learn"]) {
      await page.goto(path);
      const wide = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      );
      expect(wide, path).toBeLessThanOrEqual(0);
    }
  } finally {
    await context.close();
  }
});
