import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

for (const colorScheme of ["dark", "light"] as const) {
  for (const viewport of [
    { width: 390, height: 844 },
    { width: 1440, height: 900 },
  ]) {
    test.describe(`${colorScheme} ${viewport.width}`, () => {
      test.use({ colorScheme, viewport, reducedMotion: "reduce" });

      test("the missing page keeps its error status and offers a visible keyboard return", async ({
        page,
        browserName,
        request,
      }, info) => {
        const response = await page.goto("/does-not-exist?next=%2Fmap");
        expect(response?.status()).toBe(404);
        expect(response?.request().redirectedFrom()).toBeNull();
        await expect(
          page.getByRole("heading", { level: 1, name: "This trace goes nowhere." }),
        ).toBeVisible();
        await expect(page.locator('meta[name="robots"]')).toHaveAttribute(
          "content",
          "noindex, follow",
        );
        // One static error body is reused for any missing URL. It has no canonical to a different page.
        await expect(page.locator('link[rel="canonical"]')).toHaveCount(0);
        const back = page.getByRole("link", { name: "Back to Cogore", exact: true });
        await expect(back).toBeVisible();
        await expect(
          page.getByRole("link", { name: "See all levels", exact: true }),
        ).toHaveAttribute("href", "/map");
        const bounds = await back.boundingBox();
        expect(bounds).not.toBeNull();
        expect(bounds?.height).toBeGreaterThanOrEqual(44);
        expect((bounds?.y ?? 0) + (bounds?.height ?? 0)).toBeLessThanOrEqual(viewport.height);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
          true,
        );
        // The large footer wordmark is decoration (aria-hidden), exempt from text contrast.
        const a11y = await new AxeBuilder({ page })
          .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
          .exclude(".site-footer-mark")
          .analyze();
        expect(a11y.violations).toEqual([]);
        await page.screenshot({ path: info.outputPath("not-found.png"), fullPage: true });
        for (const route of ["/does-not-exist", "/play/absent", "/404", "/404.html"]) {
          for (const method of ["GET", "HEAD"]) {
            const result = await request.fetch(route, { method, maxRedirects: 0 });
            expect(result.status()).toBe(404);
            expect(result.headers()["content-type"]).toContain("text/html");
            if (method === "HEAD") expect(await result.body()).toHaveLength(0);
            else expect(await result.text()).toContain("This trace goes nowhere.");
          }
        }
        // The site header comes first. The skip link moves the keyboard to the page content,
        // where the return link is the first stop.
        const tab = browserName === "webkit" ? "Alt+Tab" : "Tab";
        await page.keyboard.press(tab);
        await expect(page.getByRole("link", { name: "Skip to content" })).toBeFocused();
        await page.keyboard.press("Enter");
        await page.keyboard.press(tab);
        await expect(back).toBeFocused();
        await page.keyboard.press("Enter");
        await expect(page).toHaveURL(/\/$/);
        await expect(
          page.getByRole("heading", { name: "Learn to pretrain language models", exact: true }),
        ).toBeVisible();
      });
    });
  }
}

test("the missing page remains complete with JavaScript disabled", async ({ browser, baseURL }) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  try {
    const page = await context.newPage();
    const response = await page.goto("/absent/route");
    expect(response?.status()).toBe(404);
    await expect(
      page.getByRole("heading", { name: "This trace goes nowhere.", exact: true }),
    ).toBeVisible();
    await expect(page.locator(".broken-board [data-figure]")).toBeVisible();
    await page.getByRole("link", { name: "Back to Cogore", exact: true }).click();
    await expect(page).toHaveURL(/\/$/);
    await expect(
      page.getByRole("heading", { name: "Learn to pretrain language models", exact: true }),
    ).toBeVisible();
  } finally {
    await context.close();
  }
});
