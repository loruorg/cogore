import { expect, type Locator, type Page, test } from "@playwright/test";

// Isometric figures (viz plan): a complete static drawing first, motion only on screen,
// a stage that becomes a control with JavaScript, and the reduced-motion end state.

async function figure(page: Page, kind: string): Promise<Locator> {
  const card = page.locator(`[data-figure="${kind}"]`).first();
  await expect(card).toBeAttached();
  return card;
}

/** Waits until the live code has started on this card (it marks the root). */
async function live(card: Locator) {
  await card.scrollIntoViewIfNeeded();
  await expect(card).toHaveAttribute("data-fx-live", "", { timeout: 15_000 });
}

test.describe("chapter figures on the level map", () => {
  test("the first chapter figure is in the page, complete with JavaScript off", async ({
    browser,
  }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto("/map");
    const card = await figure(page, "one-machine");
    await expect(card.locator("svg.fx-svg")).toHaveAttribute("role", "img");
    await expect(card.locator("[data-fx-readout]")).not.toBeEmpty();
    await expect(card.locator(".fx-title")).not.toBeEmpty();
    // Figures of the other chapters are drawn on the device when they come near the screen.
    expect(await page.locator("[data-figure]").count()).toBe(1);
    expect(await page.locator(".map-figure").count()).toBeGreaterThan(1);
    await context.close();
  });

  test("a later chapter draws its figure when it opens", async ({ page }) => {
    await page.goto("/map");
    await page.getByRole("button", { name: "Open all levels" }).click();
    const fold = page.locator(".map-chapter").nth(1).locator("> details > summary.map-head");
    await fold.click();
    const card = page.locator('[data-figure="caching"]');
    await card.scrollIntoViewIfNeeded().catch(() => {});
    await expect(card).toBeVisible({ timeout: 15_000 });
    await expect(card.locator("svg.fx-svg")).toHaveAttribute("role", "img");
    await expect(card).toHaveAttribute("data-fx-live", "", { timeout: 15_000 });
  });

  test("the first chapter figure is a slider for the load", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/map");
    const card = await figure(page, "one-machine");
    await live(card);
    const stage = card.locator(".fx-stage");
    await expect(stage).toHaveAttribute("role", "slider");
    const before = await card.locator("[data-fx-readout]").textContent();
    await stage.focus();
    await page.keyboard.press("End");
    await expect(stage).toHaveAttribute("aria-valuenow", "440");
    await expect(card.locator("[data-fx-readout]")).not.toHaveText(before ?? "");
    await expect(card.locator("[data-fx-readout]")).toContainText("110%");
    await page.keyboard.press("Home");
    await expect(stage).toHaveAttribute("aria-valuenow", "40");
  });
});

test.describe("figures in the level brief", () => {
  test("a Light level shows the planet and a Metal node level the server board", async ({
    page,
    isMobile,
  }) => {
    test.skip(isMobile, "Phones show the brief figure in the brief sheet.");
    await page.goto("/play/light-01");
    await expect(page.locator('.brief-figure [data-figure="planet"]').first()).toBeVisible();
    // Memory levels of the node span show the chip (figures-round2); others the server board.
    await page.goto("/play/metal-06");
    await expect(page.locator('.brief-figure [data-figure="one-machine"]').first()).toBeVisible();
  });

  test("a level outside Light and Metal has no brief figure", async ({ page }) => {
    await page.goto("/play/signal-01");
    await expect(page.locator(".brief-figure")).toHaveCount(0);
  });
});

test.describe("numbers page", () => {
  test("the ladder figure reads the same steps as the table", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/numbers");
    const card = await figure(page, "ladder");
    // The static frame names the slowest step, as the last table row does.
    await expect(card.locator("[data-fx-readout]")).toContainText("·");
    await live(card);
    const stage = card.locator(".fx-stage");
    await expect(stage).toHaveAttribute("role", "slider");
    await stage.focus();
    await page.keyboard.press("Home");
    const first =
      (
        await page.locator(".numbers-ladder tbody tr[data-step] th").first().textContent()
      )?.trim() ?? "";
    await expect(card.locator("[data-fx-readout]")).toContainText(first.slice(0, 8));
  });
});
