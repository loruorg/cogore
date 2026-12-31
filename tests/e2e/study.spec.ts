import { expect, type Page, test } from "@playwright/test";

// The study pages: a path that reacts to skips, a lesson with its quiz, the lesson
// index and the labs. Progress lives in IndexedDB, so the tests use the page itself.

const path = "/paths/pretraining";
const course = "/courses/ml-math";
const firstLesson = async (page: Page) =>
  (await page.locator(".module-steps a[href^='/lessons/']").first().getAttribute("href")) ?? "";

async function answer(page: Page) {
  const form = page.locator(".quiz-question[data-active]");
  const key = JSON.parse((await form.getAttribute("data-key")) ?? "{}");
  if (key.kind === "number") await form.getByRole("textbox").fill(String(key.answer));
  else if (key.kind === "order")
    for (const item of key.order) await form.locator(`[data-option="${item}"]`).click();
  else for (const item of key.answers) await form.locator(`[data-option="${item}"]`).click();
  await form.getByRole("button", { name: "Check" }).click();
  await expect(form).toHaveAttribute("data-verdict", "right");
  await expect(form.locator(".quiz-why > div")).toBeVisible();
  await form.locator(".quiz-check").click();
}

test("a lesson gives feedback for each question, and finishing it moves the path", async ({
  page,
}) => {
  await page.goto(path);
  const total = await page.locator("[data-total]").textContent();
  await expect(page.locator("[data-stage=ml-math]")).toHaveAttribute("aria-current", "step");
  await page.locator("[data-stage=ml-math] .step-main").click();
  await expect(page).toHaveURL(new RegExp(`${course}$`));
  const href = await firstLesson(page);
  await page.locator(".btn-primary[data-go]").click();
  await expect(page).toHaveURL(new RegExp(`${href}$`));
  await expect(page.locator(".quiz-question[data-active]")).toBeVisible();
  const count = await page.locator(".quiz-question[data-key]").count();
  for (let index = 0; index < count; index++) await answer(page);
  await expect(page.locator("[data-score-line]")).toHaveText(`${count} of ${count} right`);
  await page.locator("[data-finish-link]").click();
  await expect(page).not.toHaveURL(new RegExp(`${href}$`));
  await page.goto(course);
  await expect(page.locator(".step").first()).toHaveAttribute("data-status", "done");
  await expect(page.locator(".btn-primary[data-go]")).toContainText("Continue:");
  await page.goto(path);
  await expect(page.locator("[data-stage=ml-math]")).toHaveAttribute("data-status", "started");
  await expect(page.locator("[data-total]")).not.toHaveText(total ?? "");
  await page.goto("/");
  await expect(page.locator("[data-hero-title]")).toHaveText("Pretraining Engineer");
});

test("a wrong answer shows the right one and its reason", async ({ page }) => {
  await page.goto("/lessons/next-token-loss");
  const form = page.locator(".quiz-question[data-active]");
  await form.getByRole("textbox").fill("200");
  await form.getByRole("button", { name: "Check" }).click();
  await expect(form.getByRole("status")).toHaveText("Not right.");
  await expect(form.locator(".quiz-why > div")).toContainText("10.82");
});

test("the lesson index finds by word and depth and keeps the filter in the address", async ({
  page,
}) => {
  await page.goto("/lessons");
  const shown = page.locator("[data-lesson-row]:visible");
  const all = await shown.count();
  const search = page.getByRole("searchbox", { name: "Find a lesson" });
  const depth = page.locator('[data-filter] select[name="depth"]');
  const lesson = page.locator('[data-lesson-row="next-token-loss"]');
  await search.fill("next tok");
  await expect(lesson).toBeVisible();
  expect(await shown.count()).toBeLessThan(all);
  await depth.selectOption("core");
  await expect(page).toHaveURL("/lessons?word=next+tok&depth=core");
  await expect(lesson).toBeVisible();
  const count = await shown.count();
  await page.reload();
  await expect(search).toHaveValue("next tok");
  await expect(depth).toHaveValue("core");
  await expect(lesson).toBeVisible();
  await expect(shown).toHaveCount(count);
  expect(count).toBeLessThan(all);
});

test("old bookmarks open the course and keep the selected lesson test", async ({ page }) => {
  await page.goto("/paths/staff-interview");
  await expect(page).toHaveURL(/\/courses\/interview-practice$/);
  await page.goto("/paths/staff-interview/test?lesson=kv-cache-memory");
  await expect(page.locator('[data-solo="true"] h1')).toContainText("KV cache memory");
});

test("a failed mixed test links to missed lessons and gives no credit", async ({ page }) => {
  await page.goto("/courses/direction");
  const proof = page.locator('[data-step="proof:direction"]');
  await proof.locator(".step-toggle").click();
  for (let i = 1; i <= 6; i++) {
    await expect(page.locator("main h2")).toContainText(`Question ${i} of 6`);
    await page.getByRole("button", { name: "I do not know" }).click();
    await page.getByRole("button", { name: i === 6 ? "See results" : "Next question" }).click();
  }
  await expect(page.locator(".proof-result h2")).toHaveText("0 of 6 correct");
  await expect(page.locator('.proof-result a[href^="/lessons/"]').first()).toBeVisible();
  await page.getByRole("link", { name: "Open course" }).click();
  await expect(proof).toHaveAttribute("data-status", "open");
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("a path, a lesson and a lab are complete", async ({ page }) => {
    await page.goto(path);
    await expect(page.locator("[data-stage]").last().locator(".step-toggle")).toHaveAttribute(
      "href",
      /interview/,
    );
    await page.locator("[data-stage=ml-math] .step-main").click();
    await expect(page.locator(".module").first()).toBeVisible();
    await expect(page.locator(".module-steps a").first()).toBeVisible();
    await page.goto("/lessons/next-token-loss");
    const questions = page.locator(".quiz-question");
    for (const question of await questions.all()) await expect(question).toBeVisible();
    await questions.first().getByText("Answer", { exact: true }).click();
    await expect(questions.first().locator(".quiz-why > div")).toBeVisible();
    await page.goto("/labs/next-token-loss");
    await expect(page.locator(".lab-stage[data-lab]")).not.toBeEmpty();
  });
});

for (const route of [
  "/paths",
  path,
  "/courses",
  course,
  "/lessons",
  "/lessons/next-token-loss",
  "/labs",
])
  test(`${route} fits the screen with one filled button`, async ({ page }) => {
    await page.goto(route);
    const state = await page.evaluate(() => ({
      sideways: document.documentElement.scrollWidth > innerWidth,
      filled: [...document.querySelectorAll(".btn-primary")].filter((element) => {
        const box = element.getBoundingClientRect();
        return box.width > 0 && box.top < innerHeight && box.bottom > 0;
      }).length,
    }));
    expect(state.sideways).toBe(false);
    expect(state.filled).toBeLessThanOrEqual(1);
  });
