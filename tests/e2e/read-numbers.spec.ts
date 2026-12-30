import { expect, test } from "@playwright/test";

// The numbers page: the latency ladder (a full table with JavaScript off), "tap two steps
// to compare" (a small island), then throughput, link and price tables.

test("the numbers page is complete with JavaScript off", async ({ browser, baseURL }) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  try {
    const response = await page.goto("/numbers");
    expect(response?.status()).toBe(200);
    await expect(page.locator("h1")).toHaveText("Latency, throughput and prices");
    const steps = page.locator("[data-ladder] tr[data-step]");
    expect(await steps.count()).toBeGreaterThanOrEqual(20);
    await expect(steps.first().locator("th .numbers-step")).toHaveText("L1 cache read");
    await expect(steps.first().locator("td").first()).toContainText("1 ns");
    await expect(steps.last().locator("th .numbers-step")).toHaveText("Start a new server");
    // Every step from ns to s, fastest first.
    const times = await steps.evaluateAll((rows) =>
      rows.map((row) => Number((row as HTMLElement).dataset.ms)),
    );
    expect(times).toEqual([...times].sort((a, b) => a - b));
    const units = page.locator("[data-ladder] th[scope=colgroup]");
    await expect(units).toHaveText(["Nanoseconds", "Microseconds", "Milliseconds", "Seconds"]);
    // The compare island needs JavaScript; its bar stays hidden without it.
    await expect(page.locator("[data-compare]")).toBeHidden();
    await expect(page.locator("[data-ladder] button")).toHaveCount(0);
    await expect(page.locator(".read-table table")).toHaveCount(4);
    await expect(page.getByRole("heading", { name: "Throughput", exact: true })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Prices", exact: true })).toBeVisible();
    await expect(page.locator("td", { hasText: "USD/mo" }).first()).toBeVisible();
    // The ladder figure is server-drawn, so its picture shows with JavaScript off.
    const slot = page.locator('[data-figure-slot="numbers-ladder"]');
    await expect(slot).toHaveCount(1);
    await expect(slot.locator('[data-figure="ladder"] svg[role="img"]')).toBeVisible();
    // Each indexable page links to Play and to related level pages.
    await expect(page.locator('main a.btn-primary[href^="/play/"]')).toHaveCount(1);
    expect(await page.locator('main a[href^="/l/"]').count()).toBeGreaterThan(0);
    await expect(page.locator('head meta[name="robots"]')).toHaveAttribute(
      "content",
      "index, follow",
    );
  } finally {
    await context.close();
  }
});

test("tap two steps to compare them", async ({ page }) => {
  await page.goto("/numbers");
  const bar = page.locator("[data-compare]");
  const line = bar.locator("[data-compare-text]");
  await expect(bar).toBeVisible();
  await expect(line).toHaveText("Tap two steps to compare them.");
  const step = (id: string) => page.locator(`tr[data-step="${id}"] button`);
  await step("dram").click();
  await expect(step("dram")).toHaveAttribute("aria-pressed", "true");
  await expect(line).toHaveText("Main memory read: 90 ns. Tap one more step.");
  await step("l1").click();
  await expect(line).toHaveText("L1 cache read is 90 times faster than main memory read.");
  // A third pick replaces the older one.
  await step("l2").click();
  await expect(step("dram")).toHaveAttribute("aria-pressed", "false");
  await expect(line).toHaveText("L1 cache read is 4 times faster than L2 cache read.");
  // Tapping a picked step again removes it.
  await step("l2").click();
  await expect(line).toHaveText("L1 cache read: 1 ns. Tap one more step.");
  // The keyboard works too, and Clear starts over.
  await step("boot").focus();
  await page.keyboard.press("Enter");
  await expect(line).toContainText("L1 cache read is");
  await expect(line).toContainText("times faster than start a new server.");
  await bar.getByRole("button", { name: "Clear" }).click();
  await expect(line).toHaveText("Tap two steps to compare them.");
  await expect(page.locator('[data-ladder] button[aria-pressed="true"]')).toHaveCount(0);
  // Every step button is a full touch target.
  for (const button of (await page.locator("[data-ladder] button").all()).slice(0, 5))
    expect(Math.round((await button.boundingBox())?.height ?? 0)).toBeGreaterThanOrEqual(44);
});

test("read pages never scroll sideways, from 320 px up", async ({ context }) => {
  for (const path of ["/numbers", "/l/signal-01", "/l/cache-05", "/l/light-07"]) {
    const page = await context.newPage();
    await page.setViewportSize({ width: 320, height: 900 });
    await page.goto(path);
    await page.evaluate(() => document.fonts.ready);
    for (const width of [320, 390, 768, 1024, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
        `${path} at ${width}`,
      ).toBeLessThanOrEqual(0);
    }
    await page.close();
  }
});
