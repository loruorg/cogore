import { expect } from "@playwright/test";

/**
 * Open Settings for a signed-in player and wait until the app shows the account. The page
 * HTML shows the controls before the app starts and loads the account, and a click or an
 * input before that does nothing (seen on WebKit, which starts the app later).
 */
export async function openSignedInSettings(page, url) {
  await page.goto(url);
  await expect(
    page.locator("#account").getByRole("button", { name: "Sign out", exact: true }),
  ).toBeVisible({ timeout: 30_000 });
}
