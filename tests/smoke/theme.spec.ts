import { expect, type Page, test } from "@playwright/test";

const dark = "rgb(5, 5, 5)";
const background = (page: Page) =>
  page.evaluate(() => getComputedStyle(document.body).backgroundColor);
const theme = (page: Page) => page.evaluate(() => document.documentElement.dataset.theme);

test("the page follows the device theme, also after a change", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/about");
  await expect.poll(() => theme(page)).toBe("white-mask");
  expect(await background(page)).not.toBe(dark);
  await page.emulateMedia({ colorScheme: "dark" });
  await expect.poll(() => theme(page)).toBe("oxblood");
  expect(await background(page)).toBe(dark);
  // The scheme of the last visit is not a choice. The next visit starts with the device theme.
  expect(await page.evaluate(() => localStorage.getItem("cogore:theme"))).toBeNull();
});

test("a chosen theme wins over the device theme", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/settings");
  await page.locator('button[aria-labelledby="theme-oxblood-name"]').click();
  await expect.poll(() => theme(page)).toBe("oxblood");
  await page.goto("/about", { waitUntil: "commit" });
  await expect.poll(() => background(page)).toBe(dark);
});

test("a dark mode extension gets the own dark theme and stays out", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/about");
  await expect.poll(() => theme(page)).toBe("white-mask");
  await page.evaluate(() =>
    document.documentElement.setAttribute("data-darkreader-scheme", "dark"),
  );
  await expect.poll(() => background(page)).toBe(dark);
  await expect(page.locator('meta[name="darkreader-lock"]')).toHaveCount(1);
});
