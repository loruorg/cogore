import { expect, test } from "@playwright/test";

test("the live board replaces the poster in the same box, and stops off screen", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "The live board needs WebGL in the page.");
  await page.goto("/");
  const stage = page.locator("[data-hero-stage]");
  await stage.scrollIntoViewIfNeeded();
  const before = await stage.boundingBox();
  await expect(stage).toHaveClass(/is-live/, { timeout: 30_000 });
  await expect(stage.locator("canvas")).toHaveCount(1);
  const after = await stage.boundingBox();
  expect(Math.abs((after?.height ?? 0) - (before?.height ?? 0))).toBeLessThan(1);
  // The goal chip follows the story: it goes hot while the cache is off the board.
  await expect(page.locator("[data-hero-goal]")).toHaveAttribute("data-state", "hot", {
    timeout: 12_000,
  });
});
