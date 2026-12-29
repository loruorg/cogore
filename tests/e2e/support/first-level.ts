import { expect, type Page } from "@playwright/test";

export const FIRST_LEVEL = "/play/signal-01";

/** Open the first level and wait until its board and parts tray can take input. */
export async function openFirstLevel(page: Page, url = FIRST_LEVEL) {
  await page.goto(url);
  await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 30_000 });
  await expect(cacheTile(page)).toBeEnabled({ timeout: 30_000 });
}

export const cacheTile = (page: Page) => page.locator(".tray-part", { hasText: "Redis cache" });

/** One tap on the cache tile and Run solve the first level; the report shows the pass. */
export async function solveFirstLevel(page: Page) {
  if (!new URL(page.url()).pathname.startsWith(FIRST_LEVEL)) await openFirstLevel(page);
  await cacheTile(page).click();
  // The live preview turns every goal green; Run grades the board and opens the report.
  await expect(page.locator(".play-run")).toHaveAttribute("data-ready", "true", {
    timeout: 15_000,
  });
  await page.locator(".play-run").click();
  const report = page.locator(".play-report");
  await expect(report).toBeVisible({ timeout: 15_000 });
  await expect(report).toContainText("Passed");
  return report;
}
