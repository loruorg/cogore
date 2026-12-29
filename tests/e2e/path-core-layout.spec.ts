import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { openPathCore, pathCoreFixture } from "./support/path-core";

for (const id of ["metal-01", "fabric-03", "light-01", "light-02", "light-07"] as const) {
  test(`${id} is readable in both house themes with reduced motion`, async ({ page }) => {
    test.setTimeout(60_000);
    const words = pathCoreFixture(id, true);
    for (const [theme, colorScheme] of [
      ["oxblood", "dark"],
      ["white-mask", "light"],
    ] as const) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      await openPathCore(page, id);
      await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
      await expect(page.getByRole("heading", { name: words.title, exact: true })).toBeVisible();
      // Answer levels check the answer; the distance level runs its fixed design.
      await expect(
        page.getByRole("button", {
          name: id === "light-07" ? "Run" : "Check answer",
          exact: true,
        }),
      ).toBeVisible();
      const analysis = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
        .analyze();
      expect(analysis.violations).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1),
      ).toBe(true);
      await test.info().attach(`${id}-${theme}`, {
        contentType: "image/png",
        body: await page.screenshot({ fullPage: true }),
      });
    }
  });
  test(`${id} keeps its title and brief visible with JavaScript off`, async ({
    browser,
    page,
    baseURL,
  }) => {
    const words = pathCoreFixture(id, true);
    if (!baseURL) throw new Error("The Path test needs its fixed local site origin.");
    const context = await browser.newContext({
      javaScriptEnabled: false,
      viewport: page.viewportSize(),
      baseURL,
    });
    try {
      const staticPage = await context.newPage();
      const response = await staticPage.goto(`/play/${id}`);
      expect(response?.status()).toBe(200);
      await expect(
        staticPage.getByRole("heading", { name: words.title, exact: true }),
      ).toBeVisible();
      await expect(staticPage.getByText(words.brief, { exact: true })).toBeVisible();
    } finally {
      await context.close();
    }
  });
}
