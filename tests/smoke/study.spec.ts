import { expect, type Page, test } from "@playwright/test";

/**
 * The study system as a guest uses it: home, skip test, lesson, review, drill, interview,
 * lab and workshop. It fails on a page error and on sideways scroll.
 */
const errors = new WeakMap<Page, string[]>();
test.beforeEach(({ page }) => {
  const list: string[] = [];
  errors.set(page, list);
  page.on("pageerror", (error) => list.push(error.message));
});
test.afterEach(({ page }) => {
  expect(errors.get(page)).toEqual([]);
});
const fits = async (page: Page) =>
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    ),
  ).toBeLessThanOrEqual(0);

test("home leads to a path and its skip test", async ({ page }) => {
  await page.goto("/");
  // The 3D scene loads after the first paint. Safari reports an import that a click cancels.
  await page.waitForLoadState("networkidle");
  await fits(page);
  await page.locator(".landing-hero .btn-primary").click();
  await expect(page).toHaveURL(/\/(?:paths|lessons)/);
  await fits(page);
  await page.goto("/paths/ml-foundations/test");
  await page.getByRole("button", { name: "Start test" }).click();
  for (let question = 1; question <= 3; question++) {
    await expect(page.getByText(`Question ${question}`, { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "I do not know" }).click();
    await page.getByRole("button", { name: /Next question|See the result/ }).click();
  }
  await fits(page);
  await page.getByRole("button", { name: "End the test now" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    /No lesson to skip yet|You skip/,
  );
});

test("a finished lesson gives review cards that a key can rate", async ({ page }) => {
  await page.goto("/lessons/logs-and-exponents");
  await fits(page);
  await expect(page.locator("math").first()).toBeVisible();
  await page.locator("[data-finish-link]").click();
  await expect(page).not.toHaveURL(/logs-and-exponents/);
  await page.goto("/review");
  const show = page.getByRole("button", { name: "Show answer" });
  await expect(show).toBeVisible();
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: /^Good/ })).toBeVisible();
  await page.keyboard.press("3");
  await expect(show).toBeVisible();
  await page.reload();
  await expect(show).toBeVisible();
  await fits(page);
});

test("a drill reads the number and shows the steps", async ({ page }) => {
  await page.goto("/drills?drill=perplexity");
  await page.getByRole("textbox").first().fill("1.2e3");
  await expect(page.getByText(/Reads as/)).toBeVisible();
  await page.getByRole("button", { name: "Check", exact: true }).click();
  await expect(page.getByText(/times too (?:high|low)|Right|The answer is/).first()).toBeVisible();
  await fits(page);
});

test("an interview round keeps its notes after a reload", async ({ page }) => {
  await page.goto("/interview/farmed-grader");
  await fits(page);
  await page
    .getByRole("button", { name: /^Start/ })
    .first()
    .click();
  const notes = page.getByRole("textbox", { name: "Notes" });
  await notes.fill("Read the trajectories first");
  await page.waitForTimeout(600);
  await page.reload();
  await page.getByRole("button", { name: "Resume the round" }).click();
  await expect(notes).toHaveValue("Read the trajectories first");
});

for (const id of ["run-console", "ring-all-reduce", "reward-loophole", "data-mixture"])
  test(`lab ${id} runs`, async ({ page }) => {
    await page.goto(`/labs/${id}`);
    await expect(page.locator(`[data-lab="${id}"][data-live]`)).toBeVisible();
    await fits(page);
  });

test("a workshop serves its file", async ({ page, request }) => {
  await page.goto("/workshops/k-means");
  await fits(page);
  const file = await request.get("/workshops/k-means.py");
  expect(file.status()).toBe(200);
  expect(await file.text()).toContain("def ");
});

// The build once wrote these timelines in a form that browsers reject, so this needs built CSS.
test("scrolling shows the header panel and the place in the lesson", async ({ page, isMobile }) => {
  await page.goto("/lessons/continuous-batching");
  const supported = await page.evaluate(() => CSS.supports("animation-timeline: scroll()"));
  test.skip(!supported, "This browser has no scroll timelines.");
  const panel = () =>
    page
      .locator(".site-strip")
      .evaluate((strip) => Number(getComputedStyle(strip, "::before").opacity));
  const read = () =>
    page
      .locator(".lesson-progress > span")
      .evaluate((line) => new DOMMatrix(getComputedStyle(line).transform).a);
  expect(await panel()).toBe(0);
  await page.evaluate(() => scrollTo({ top: document.body.scrollHeight / 2, behavior: "instant" }));
  await expect.poll(panel).toBe(1);
  // A wide screen has the rail in place of the line.
  if (!isMobile) return;
  await expect.poll(read).toBeGreaterThan(0.1);
  expect(await read()).toBeLessThan(0.95);
});
