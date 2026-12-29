import { expect, test } from "@playwright/test";

test("a guest can finish offline, open the same report and take over", async ({
  page,
  context,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => {
    errors.push(e.message);
  });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.install({ time: new Date("2026-12-29T12:00:00Z") });
  await page.addInitScript(() => {
    document.addEventListener("cogore:reward", () => {
      document.body.dataset.paid = String(Number(document.body.dataset.paid ?? 0) + 1);
    });
  });
  await page.goto("/run");
  await page.locator("[data-run][data-ready]").waitFor();
  await page.clock.pauseAt(new Date("2026-12-29T12:05:00Z"));
  const start = page.locator(".run-setup button");
  await expect(start).toBeInViewport();
  await page.locator("select[name=peak]").selectOption("2");
  await start.click();
  await page.locator("[data-speed]").selectOption("8");
  await page.locator("h1").focus();
  await page.keyboard.press("Space");
  const paused = await page.locator("h1").innerText();
  await page.clock.fastForward(8000);
  await expect(page.locator("h1")).toHaveText(paused);
  await page.keyboard.press("Space");
  await context.setOffline(true);
  const alert = page.locator("[data-alert]");
  const report = page.locator("[data-report]");
  for (let i = 0; i < 26; i++) {
    await page.clock.fastForward(20000);
    if (await report.isVisible()) break;
    await expect(alert).toBeVisible();
    if (await page.locator("#readings").isHidden()) await page.locator("[data-inspect]").click();
    await expect(page.locator("#readings")).toBeVisible();
    if (i === 0) await page.keyboard.press("3");
    else
      await page
        .locator("[data-pick]")
        .nth(i % 4)
        .click();
  }
  await expect(report).toBeVisible();
  await expect(page.locator("body")).toHaveAttribute("data-paid", "1");
  await expect(page).toHaveURL(/\/run\?r=[a-z0-9]+$/);
  const log = page.locator("[data-log]");
  const original = await log.innerText();
  expect(await log.locator("a").count()).toBeGreaterThanOrEqual(10);
  await context.setOffline(false);
  await page.reload();
  await expect(log).toHaveText(original, { useInnerText: true });
  await expect(page.locator("body")).not.toHaveAttribute("data-paid");
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
  ).toBeLessThanOrEqual(0);
  await page.locator("[data-same]").click();
  await page.locator("[data-speed]").selectOption("8");
  for (let i = 0; i < 52 && !(await report.isVisible()); i++) await page.clock.fastForward(31000);
  await expect(report).toBeVisible();
  await page.evaluate(() => navigator.locks.request("cogore:run-2026-12-29", () => true));
  await expect(page.locator("body")).not.toHaveAttribute("data-paid");
  await page.locator("[data-take]").click();
  await expect(alert).toBeVisible();
  await expect(page).toHaveURL(/\/run$/);
  expect(errors).toEqual([]);
});
