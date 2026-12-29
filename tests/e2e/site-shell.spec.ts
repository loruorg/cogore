import { expect, type Page, test } from "@playwright/test";

const readPages = ["/about", "/open-source", "/privacy", "/terms", "/press"];
const tab = (browserName: string) => (browserName === "webkit" ? "Alt+Tab" : "Tab");

test("phones open the site menu as a sheet that keeps focus and closes with Esc", async ({
  page,
  browserName,
}, info) => {
  test.skip((page.viewportSize()?.width ?? 0) >= 900, "Wide screens show the nav strip.");
  await page.goto("/map");
  const open = page.getByRole("button", { name: "Menu", exact: true });
  await expect(open).toBeVisible();
  await expect(page.locator(".site-strip .site-pads").first()).toBeHidden();
  await open.click();
  const menu = page.getByRole("dialog", { name: "Menu" });
  await expect(menu).toBeVisible();
  // The sheet docks to the bottom edge of the screen (after its short slide in).
  await expect
    .poll(async () => {
      const box = await menu.boundingBox();
      return Math.round((box?.y ?? 0) + (box?.height ?? 0));
    })
    .toBe(page.viewportSize()?.height);
  const rows = menu.locator(".site-menu-row");
  expect(await rows.count()).toBeGreaterThanOrEqual(3);
  for (const row of await rows.all())
    expect((await row.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
  await expect(menu.getByRole("link", { name: "Level map", exact: true })).toHaveAttribute(
    "aria-current",
    "page",
  );
  // The page behind is inert: Tab never leaves the sheet.
  for (let step = 0; step < 8; step++) {
    await page.keyboard.press(tab(browserName));
    expect(
      await page.evaluate(
        () => !document.activeElement?.closest("main, .site-strip, .site-footer"),
      ),
    ).toBe(true);
  }
  await page.screenshot({ path: info.outputPath("menu.png") });
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await expect(open).toBeFocused();
  // A tap on the backdrop closes it too, and a row navigates.
  await open.click();
  await expect(menu).toBeVisible();
  await page.mouse.click(10, 10);
  await expect(menu).toBeHidden();
  await open.click();
  await menu.getByRole("link", { name: "Sandbox", exact: true }).click();
  await expect(page).toHaveURL(/\/sandbox$/);
});

test("wide screens show the four main places, and the menu holds the rest", async ({ page }) => {
  test.skip((page.viewportSize()?.width ?? 0) < 900, "Phones use the menu sheet.");
  await page.goto("/privacy");
  const strip = page.getByRole("navigation", { name: "Main" }).first();
  await expect(strip.getByRole("link", { name: "Play", exact: true })).toBeVisible();
  await expect(strip.getByRole("link", { name: "Sandbox", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  const menu = page.getByRole("dialog", { name: "Menu" });
  await expect(menu.getByRole("link", { name: "Sandbox", exact: true })).toBeVisible();
});

test("read pages and the shell are complete with JavaScript off", async ({ browser, baseURL }) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({
    baseURL,
    javaScriptEnabled: false,
    viewport: { width: 390, height: 844 },
  });
  try {
    const page = await context.newPage();
    for (const route of readPages) {
      const response = await page.goto(route);
      expect(response?.status(), route).toBe(200);
      await expect(page.locator("h1")).toHaveCount(1);
      await expect(page.locator("h1")).toBeVisible();
      // With no scripts the phone header shows the pads instead of the menu button.
      await expect(page.getByRole("button", { name: "Menu", exact: true })).toBeHidden();
      await expect(
        page.locator(".site-strip").getByRole("link", { name: "Play", exact: true }),
      ).toBeVisible();
      const footer = page.locator(".site-footer");
      await expect(footer.getByRole("link", { name: "Privacy", exact: true })).toBeVisible();
      await expect(footer.getByRole("link", { name: "Terms", exact: true })).toBeVisible();
      await expect(footer).toContainText(/REV \d{4}\.\d{2}\.\d{2}/);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      );
    }
  } finally {
    await context.close();
  }
});

test("the privacy page holds every required section with JavaScript off", async ({
  browser,
  baseURL,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  try {
    const page = await context.newPage();
    await page.goto("/privacy");
    const headings = await page.locator(".read-body h2").allTextContents();
    for (const heading of [
      "In short",
      "Who is responsible",
      "What we collect and why",
      "Who receives data",
      "International transfers",
      "How long we keep data",
      "Cookies and storage on your device",
      "Your rights",
      "Do you have to give data?",
      "California notice",
      "Children",
      "Security",
      "Changes to this policy",
    ])
      expect(headings, heading).toContain(heading);
    const main = page.locator("main");
    await expect(main).toContainText("We do not sell or share personal information.");
    await expect(main).toContainText("Global Privacy Control");
    await expect(main).toContainText("Guests get no cookies.");
    await expect(main).toContainText("standard contractual clauses");
    await expect(main).toContainText("complain to a data protection authority");
    await expect(main).toContainText("not directed to children under 13");
    await expect(main).toContainText("16 or older");
    await expect(main).toContainText(
      "We do not use sensitive personal information to infer characteristics",
    );
    await expect(main).toContainText(/Last updated: \d{4}-\d{2}-\d{2}/);
    // Every contents link leads to a heading on the page.
    for (const href of await page
      .locator(".read-toc a")
      .evaluateAll((links) => links.map((link) => link.getAttribute("href") ?? "")))
      await expect(page.locator(href)).toHaveCount(1);
    await page.goto("/terms");
    await expect(page.locator("main")).toContainText("You must be 16 or older to make an account.");
    await expect(
      page.locator("main").getByRole("link", { name: "privacy policy" }),
    ).toHaveAttribute("href", "/privacy");
  } finally {
    await context.close();
  }
});

/** The product talks only to its own origins: the site and, in account builds, its API. */
const firstParty = (url: URL, page: URL) =>
  url.origin === page.origin ||
  ["data:", "blob:"].includes(url.protocol) ||
  ["localhost", "127.0.0.1"].includes(url.hostname) ||
  url.hostname === "cogore.com" ||
  url.hostname.endsWith(".cogore.com");

async function thirdParty(page: Page, route: string) {
  const found: string[] = [];
  const listener = (request: { url: () => string }) => {
    const url = new URL(request.url());
    if (!firstParty(url, new URL(page.url() === "about:blank" ? "http://x" : page.url())))
      found.push(request.url());
  };
  page.on("request", listener);
  await page.goto(route, { waitUntil: "networkidle" });
  page.off("request", listener);
  return found;
}

test("home and privacy make no third-party request", async ({ page }) => {
  for (const route of ["/", "/privacy"]) expect(await thirdParty(page, route), route).toEqual([]);
});

test("read pages never scroll sideways from 320 px and keep touch targets", async ({
  browser,
  baseURL,
  browserName,
}) => {
  if (!baseURL) throw new Error("A local test base URL is required.");
  // Five widths times five pages.
  test.setTimeout(120_000);
  for (const width of [320, 390, 768, 1024, 1440]) {
    const context = await browser.newContext({
      baseURL,
      viewport: { width, height: 900 },
      hasTouch: width < 1024,
      isMobile: width < 1024 && browserName !== "firefox",
    });
    const page = await context.newPage();
    for (const route of readPages) {
      await page.goto(route);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
        `${route} at ${width}`,
      ).toBe(true);
      // Touch targets apply to a coarse pointer; a mouse may use the compact rows.
      if (!(await page.evaluate(() => matchMedia("(pointer: coarse)").matches))) continue;
      const small = await page
        .locator(".site-header a, .site-header button, .site-footer a, .read-link, .read-toc a")
        .evaluateAll((items) =>
          items
            .filter((item) => item.getBoundingClientRect().width > 0)
            .filter((item) => item.getBoundingClientRect().height < 44)
            .map((item) => item.textContent?.trim()),
        );
      expect(small, `${route} at ${width}`).toEqual([]);
    }
    await context.close();
  }
});
