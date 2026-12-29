import { expect, type Page, test } from "@playwright/test";
import { FIRST_LEVEL, openFirstLevel, solveFirstLevel } from "./support/first-level";
import { offlineOrigin } from "./support/offline-origin";
import { localAttempts } from "./support/progress";

const waiting = (page: Page) =>
  page.evaluate(async () => Boolean((await navigator.serviceWorker.getRegistration())?.waiting));

test("an update waits for the player, leaves local anchors alone, and keeps the solved board", {
  tag: "@fixed-origin",
}, async ({ page }) => {
  // The first install saves the open page and the home page with their code.
  test.setTimeout(60_000);
  const origin = await offlineOrigin();
  const level = new URL(FIRST_LEVEL, origin.url).href;
  try {
    await openFirstLevel(page, level);
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller)
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
    });
    await solveFirstLevel(page);
    await expect(
      page.getByRole("button", { name: "Install Cogore", exact: true }),
    ).not.toBeVisible();
    // The update action is on the settings page. A full navigation before the update
    // is ready must not lose the solved board.
    await page.goto(new URL("/settings", origin.url).href);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    origin.updateServiceWorker();
    await page.evaluate(async () => {
      await (await navigator.serviceWorker.getRegistration())?.update();
    });
    const update = page.getByRole("button", { name: "Update ready", exact: true });
    await expect(update).toBeVisible({ timeout: 15_000 });
    expect(await waiting(page)).toBe(true);
    const skip = page.getByRole("link", { name: "Skip to content" });
    await skip.focus();
    await skip.click();
    expect(await waiting(page)).toBe(true);
    await update.click();
    await expect(update).not.toBeVisible({ timeout: 30_000 });
    await expect.poll(() => waiting(page), { timeout: 30_000 }).toBe(false);
    await page.goto(level);
    await expect(page.locator(".goals li", { hasText: "p99 latency" })).toHaveAttribute(
      "data-state",
      "pass",
      { timeout: 30_000 },
    );
    expect(await localAttempts(page)).toBe(1);
  } finally {
    await origin.stop();
  }
});
