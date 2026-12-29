import { expect, test } from "@playwright/test";

test("Language shows the one published language and no selector (16.6)", async ({ page }) => {
  await page.goto("/settings");
  const section = page.locator("#language");
  await expect(section.getByRole("heading", { name: "Language" })).toBeVisible();
  await expect(section.locator('[lang="en"]')).toHaveText("English");
  await expect(section).toContainText("More languages come later.");
  // No selector that leads nowhere while English is the only published language.
  await expect(section.locator("select, input, a, button")).toHaveCount(0);
  await expect(page.locator(".site-footer")).not.toContainText("Language");
  await page
    .getByRole("navigation", { name: "Settings sections" })
    .getByRole("link", { name: "Language" })
    .click();
  const url = new URL(page.url());
  expect(url.pathname).toBe("/settings");
  expect(url.hash).toBe("#language");
});
