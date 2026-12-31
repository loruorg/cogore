import { expect, type Page, test } from "@playwright/test";

/** Counts the sounds that the page gives to the audio device, with the length of each one. */
async function listen(page: Page) {
  await page.addInitScript(() => {
    const played: number[] = [];
    Object.assign(window, { played });
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...when) {
      played.push(this.buffer?.duration ?? 0);
      return start.apply(this, when);
    };
  });
}
const played = (page: Page) =>
  page.evaluate(() => (window as unknown as { played: number[] }).played.length);

test("controls sound once, and the header switch turns them off for good", async ({ page }) => {
  await listen(page);
  await page.goto("/settings");
  expect(await played(page)).toBe(0);
  const quiet = page.getByRole("checkbox", { name: "Quiet mode" });
  await quiet.click();
  await expect.poll(() => played(page)).toBe(1);
  await quiet.click();
  await expect.poll(() => played(page)).toBe(2);
  const control = page.locator("header [data-sound-switch]");
  await expect(control).toHaveAttribute("aria-pressed", "true");
  await control.click();
  await expect(control).toHaveAttribute("aria-pressed", "false");
  await quiet.click();
  await page.waitForTimeout(300);
  expect(await played(page)).toBe(2);
  await page.reload();
  await expect(control).toHaveAttribute("aria-pressed", "false");
  await control.click();
  await expect.poll(() => played(page)).toBe(1);
});

test("a number drill answers with a sound", async ({ page }) => {
  await listen(page);
  await page.goto("/drills");
  await page.getByRole("button", { name: /start/i }).first().click();
  const answer = page.locator(".drill-field");
  await answer.fill("123456789");
  const before = await played(page);
  await answer.press("Enter");
  await expect.poll(() => played(page)).toBeGreaterThan(before);
});

test("the slider of a lab clicks while it moves", async ({ page }) => {
  await listen(page);
  await page.goto("/labs/load-latency");
  const slider = page.locator("[data-live] [data-grip]").first();
  await slider.focus();
  await slider.press("End");
  await slider.press("Home");
  await expect.poll(() => played(page)).toBeGreaterThan(1);
});
