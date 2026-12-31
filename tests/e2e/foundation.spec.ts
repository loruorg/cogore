import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });

  test("the static shell is readable", async ({ page }) => {
    await page.goto("/");
    await expect(
      page.getByRole("heading", { name: "Learn to pretrain language models", exact: true }),
    ).toBeVisible();
    await expect(page.locator(".landing-lead")).toContainText(
      "train on many GPUs and evaluate the result",
    );
    // The static poster of the hero board (landing.boardAlt).
    await expect(page.getByRole("img", { name: /^A circuit board in 3D\./ })).toBeVisible();
    await expect(
      page.locator(".landing-hero").getByRole("link", { name: "Start with pretraining" }),
    ).toHaveAttribute("href", /^\/paths\//);
    await expect(
      page.locator(".landing-game").getByRole("link", { name: "Play level 1" }),
    ).toHaveAttribute("href", "/play/signal-01");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });
});

test("the shell has no serious accessibility error or horizontal overflow", async ({
  page,
  browserName,
}) => {
  // Sections below the fold rise in with a scroll-driven fade. Axe would read
  // their start opacity as low contrast, so it checks the end state that reduced motion shows.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  // The large footer wordmark is decoration (aria-hidden), exempt from text contrast.
  const result = await new AxeBuilder({ page }).exclude(".site-footer-mark").analyze();
  expect(
    result.violations.filter((issue) => issue.impact === "serious" || issue.impact === "critical"),
  ).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(
    true,
  );
  // WebKit uses Option+Tab to include links in keyboard navigation.
  await page.keyboard.press(browserName === "webkit" ? "Alt+Tab" : "Tab");
  await expect(page.getByRole("link", { name: "Skip to content" })).toBeFocused();
});
