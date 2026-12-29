import { expect, test } from "@playwright/test";

test("a shared lab restores its rate, with no new history entry", async ({ page }) => {
  await page.goto("/labs/load-latency");
  const rate = page.locator("[data-live] [data-grip]");
  await expect(rate).toHaveValue("52");
  const length = await page.evaluate(() => history.length);
  await rate.press("Home");
  await expect(page).toHaveURL(/#v1:/);
  expect(await page.evaluate(() => history.length)).toBe(length);
  await page.reload();
  await expect(rate).toHaveValue("1");
  await page.goto("/labs/load-latency#v0:unknown");
  await expect(rate).toHaveValue("52");
});

test("a narrow lab frame keeps the settings in its link and stores nothing", async ({ page }) => {
  await page.goto("/embed/labs/load-latency");
  await page.setViewportSize({ width: 320, height: 700 });
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute("content", "noindex, follow");
  const rate = page.locator("[data-live] [data-grip]");
  await rate.press("End");
  const full = page.locator("[data-full-lab]");
  await expect(full).toHaveAttribute("href", /^\/labs\/load-latency#v1:/);
  await expect(page.locator("[data-sound-switch],[data-lab-share]")).toHaveCount(0);
  expect(
    await page.evaluate(async () => [
      document.documentElement.scrollWidth,
      localStorage.length,
      sessionStorage.length,
      (await indexedDB.databases()).length,
    ]),
  ).toEqual([320, 0, 0, 0]);
  const link = await full.evaluate((a) => (a as HTMLAnchorElement).href);
  await page.goto(link);
  await expect(rate).toHaveValue("60");
});
