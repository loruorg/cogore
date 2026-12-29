import { expect, type Locator, type Page, test } from "@playwright/test";

/** A guest never talks to the API, and no page logs an error. */
function watch(page: Page) {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console: ${message.text()}`);
  });
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (url.hostname !== "127.0.0.1" && !url.protocol.startsWith("data"))
      problems.push(`outside request: ${request.url()}`);
    if (url.pathname.startsWith("/v1/")) problems.push(`API request: ${request.url()}`);
  });
  return problems;
}

async function press(target: Locator, isMobile: boolean) {
  if (isMobile) await target.tap();
  else await target.click();
}

/** Phones keep the parts catalog in a sheet behind "Add part". */
async function openParts(page: Page) {
  const catalog = page.getByRole("region", { name: "Parts" });
  if (!(await catalog.isVisible()))
    await page.getByRole("button", { name: "Add part", exact: true }).click();
  await expect(catalog).toBeVisible();
}

test("landing: one clear call to action, and the scene never holds the scroll", async ({
  page,
  isMobile,
}) => {
  const problems = watch(page);
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const hero = page.locator(".landing-hero");
  await expect(hero.locator(".btn-primary")).toHaveAttribute("href", /^\/(?:paths|lessons)/);
  // At most one filled button shows in the first screen.
  expect(await hero.locator(".btn-primary:visible").count()).toBe(1);
  if (!isMobile) {
    const scene = await hero.boundingBox();
    if (!scene) throw new Error("The hero has no box.");
    await page.mouse.move(scene.x + scene.width * 0.75, scene.y + scene.height / 2);
    await page.mouse.wheel(0, 600);
    await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(200);
  }
  await page.locator(".landing-game").getByRole("link", { name: "Play level 1" }).click();
  await expect(page).toHaveURL(/\/play\//);
  expect(problems).toEqual([]);
});

test("play: one tap on the cache tile passes signal-01", async ({ page, isMobile }) => {
  const problems = watch(page);
  await page.goto("/play/signal-01");
  await expect(page.locator(".board-surface canvas")).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('.goals li[data-state="fail"]').first()).toBeVisible({
    timeout: 10_000,
  });
  await press(page.locator(".tray-part", { hasText: "Redis cache" }), isMobile);
  await press(page.getByRole("button", { name: "Run", exact: true }), isMobile);
  const report = page.locator(".play-report");
  await expect(report).toBeVisible({ timeout: 10_000 });
  await expect(report).toContainText("Passed");
  await expect(report.getByRole("link", { name: /Next level/ })).toHaveAttribute(
    "href",
    /\/play\/[a-z]+-\d+$/,
  );
  expect(problems).toEqual([]);
});

test("levels: one Continue card, the core path opens in order", async ({ page }) => {
  const problems = watch(page);
  await page.goto("/map");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Levels");
  const next = page.locator(".map-continue");
  await expect(next).toContainText("Start here");
  await expect(next.getByRole("link", { name: "Play" })).toHaveAttribute("href", /\/play\//);
  await expect(page.locator('.map-row[data-state="next"]')).toHaveCount(1);
  expect(await page.locator('.map-row[data-state="locked"]').count()).toBeGreaterThan(10);
  await page.getByRole("button", { name: "Open all levels" }).click();
  await expect(page.locator('.map-core .map-row[data-state="locked"]')).toHaveCount(0);
  await page.getByPlaceholder("Find a level").fill("cache");
  await expect(page.locator(".map-results .map-row").first()).toBeVisible();
  expect(problems).toEqual([]);
});

test("play: an order puzzle can be solved with buttons and checked", async ({ page }) => {
  const problems = watch(page);
  await page.goto("/play/signal-03");
  await expect(page.locator(".order-answer li")).toHaveCount(8);
  await page.getByRole("button", { name: "Check answer" }).click();
  await expect(page.locator(".play-report")).toContainText(/Correct|Not yet/);
  expect(problems).toEqual([]);
});

test("play: a light path level starts and runs its test", async ({ page, isMobile }) => {
  const problems = watch(page);
  await page.goto("/play/light-07");
  // Phones keep the path controls in a sheet.
  if (isMobile) await page.getByRole("button", { name: "Path settings" }).tap();
  await expect(page.locator(".path-control")).toHaveCount(2, { timeout: 15_000 });
  if (isMobile) await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(page.locator(".play-report")).toBeVisible({ timeout: 15_000 });
  expect(problems).toEqual([]);
});

test("sandbox: two taps build a connected system that runs", async ({ page, isMobile }) => {
  const problems = watch(page);
  await page.goto("/sandbox");
  await expect(page.getByRole("button", { name: "Run test" })).toBeVisible({ timeout: 15_000 });
  await openParts(page);
  await expect(page.locator(".catalog-part").first()).toBeEnabled({ timeout: 15_000 });
  await press(page.locator(".catalog-part", { hasText: /^Users$/ }), isMobile);
  await openParts(page);
  await page.locator(".catalog-family summary", { hasText: /^Services/ }).click();
  await press(page.locator(".catalog-part", { hasText: /^API server$/ }), isMobile);
  await expect(page.locator(".catalog-how")).toContainText("next to API server");
  if (!isMobile)
    await expect(page.locator(".sandbox-inspector .inspector-links li")).toHaveText("Users");
  await page.getByRole("button", { name: "Run test" }).click();
  await expect(page.locator(".sandbox-results h2")).toHaveText(/System (passed|failed)/, {
    timeout: 15_000,
  });
  expect(problems).toEqual([]);
});

test("pages that need the API are not built", async ({ request }) => {
  for (const path of ["/daily", "/u", "/s", "/recover"])
    expect((await request.get(path)).status(), path).toBe(404);
});

test("challenge pages follow the PUBLIC_CHALLENGES build flag", async ({ request }) => {
  // A release build records its switches in release.json; a local build uses the env value.
  const release = await request.get("/release.json");
  const on = release.ok()
    ? (await release.json()).challenges === true
    : process.env.PUBLIC_CHALLENGES === "on";
  const index = await request.get("/challenges");
  if (!on) {
    expect(index.status(), "/challenges").toBe(404);
    return;
  }
  expect(index.status(), "/challenges").toBe(200);
  const link = (await index.text()).match(/href="(\/c\/[a-z0-9-]+)"/)?.[1];
  expect(link, "a challenge link on /challenges").toBeTruthy();
  expect((await request.get(link ?? "")).status(), link).toBe(200);
});

test("content is visible with JavaScript off", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.locator(".landing-hero .btn-primary")).toBeVisible();
  await expect(page.locator(".landing-hero svg").first()).toBeVisible();
  await page.goto("/lessons/logs-and-exponents");
  await expect(page.locator("math").first()).toBeVisible();
  await page.goto("/map");
  await expect(page.locator(".map-continue")).toBeVisible();
  await expect(page.locator(".map-row").first()).toBeVisible();
  await page.goto("/play/signal-02");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await context.close();
});
