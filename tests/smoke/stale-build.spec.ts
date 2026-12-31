import { expect, test } from "@playwright/test";

/** Tells the page that one of its parts did not load, and counts the times it opens. */
async function failPart(page: import("@playwright/test").Page) {
  await page.evaluate(() => {
    window.dispatchEvent(new Event("vite:preloadError", { cancelable: true }));
  });
}

test("only a page of an old build opens again when a part does not load", async ({ page }) => {
  let opened = 0;
  page.on("load", () => {
    opened += 1;
  });
  await page.goto("/about");
  const checked = page.waitForResponse((r) => new URL(r.url()).pathname === "/about");
  await failPart(page);
  await checked;
  await page.waitForTimeout(300);
  expect(opened).toBe(1);
  // The next copy of the page names other files, as after a release.
  await page.route("**/about", async (route) => {
    if (route.request().isNavigationRequest()) return route.fallback();
    const response = await route.fetch();
    const body = (await response.text()).replace(/(\/_astro\/Root)[\w.-]+\.js/gu, "$1.new.js");
    await route.fulfill({ response, body });
  });
  await failPart(page);
  await expect.poll(() => opened).toBe(2);
  await failPart(page);
  await page.waitForTimeout(500);
  expect(opened).toBe(2);
});
