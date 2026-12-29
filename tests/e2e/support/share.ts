import { expect, type Page } from "@playwright/test";
import { openFirstLevel, solveFirstLevel } from "./first-level";

/** The Share action in the play report after the first level passes. */
export const reportShare = (page: Page) =>
  page.locator(".play-report").getByRole("button", { name: "Share", exact: true });

export async function prepareShare(page: Page, publicShare = false) {
  await openFirstLevel(page);
  await solveFirstLevel(page);
  await reportShare(page).click();
  const sheet = page.getByRole("dialog", { name: "Share your system" });
  await expect(sheet).toBeVisible();
  if (publicShare)
    await sheet.getByRole("switch", { name: "Allow public discovery and embeds" }).check();
  await sheet.getByRole("button", { name: "Prepare share" }).click();
  for (let attempt = 0; attempt < 8; attempt++) {
    await expect
      .poll(
        async () =>
          (await sheet.getByRole("textbox", { name: "Share link", exact: true }).count()) > 0 ||
          (await sheet.getByRole("button", { name: "Retry share" }).count()) > 0,
        { timeout: 20_000 },
      )
      .toBe(true);
    if (await sheet.getByRole("textbox", { name: "Share link", exact: true }).count()) break;
    await page.waitForTimeout(2100); // Respect the real fallback Retry-After interval.
    await sheet.getByRole("button", { name: "Retry share" }).click();
  }
  const link = sheet.getByRole("textbox", { name: "Share link", exact: true });
  await expect(link).toHaveValue(/\/s\/[A-Za-z0-9]+$/);
  return { sheet, url: await link.inputValue() };
}
