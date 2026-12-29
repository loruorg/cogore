import { expect, type Locator, test } from "@playwright/test";
import type { CardFile, Graph, QuestionFile } from "../../apps/web/src/features/review/content";

test("practice repeats a miss, survives reload and finishes once", async ({ page, isMobile }) => {
  test.setTimeout(90_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const lesson = "gpu-memory-hierarchy";
  const graph = (await (await page.request.get("/study/graph.json")).json()) as Graph;
  const track = graph.lessons.find((row) => row.id === lesson)?.track;
  const questions = (await (
    await page.request.get(`/study/questions/${track}.json`)
  ).json()) as QuestionFile;
  const cards = (await (await page.request.get(`/study/cards/${track}.json`)).json()) as CardFile;
  await page.goto(`/practice?lesson=${lesson}`);
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute("content", /noindex/);
  const form = page.locator(".question");
  const button = form.locator(".question-actions .btn-primary");
  const focus = async (field: Locator) => {
    if (isMobile) return field.tap();
    for (let i = 0; i < 15; i++) {
      if (await field.evaluate((el) => el === document.activeElement)) return;
      await page.keyboard.press("Tab");
    }
    throw new Error("The answer field is outside the tab order");
  };
  const submit = async () => {
    await expect(button).toBeEnabled();
    if (isMobile) await button.tap();
    else await page.keyboard.press("Enter");
  };
  const pick = async (i: number) => {
    if (isMobile) await form.locator(`[data-option="${i}"]`).tap();
    else await page.keyboard.press(String(i + 1));
  };
  let miss = "";
  for (let i = 0; i < 11; i++) {
    await expect(form).toHaveAttribute("data-done", "false");
    const id = await form.getAttribute("data-question");
    if (!id) throw new Error("Missing question");
    if (i === 10) expect(id).toBe(miss);
    const kind = await form.getAttribute("data-kind");
    const q = questions[lesson]?.find((entry) => entry.id === id);
    const card = cards[lesson]?.find((entry) => entry.key === `lesson:${id}`);
    let wrong = false;
    if (kind === "recall") {
      await submit();
      await expect(form.locator(".practice-turned")).toBeVisible();
      await pick(1);
    } else {
      if (kind === "match") {
        const pairs = await form
          .locator(".practice-pairs button > div")
          .evaluateAll((els, bank) => {
            const plain = (html: string) =>
              new DOMParser().parseFromString(html, "text/html").body.textContent;
            const texts = els.map((el) => el.textContent);
            const left = texts.filter((_, i) => i % 2 === 0);
            const right = texts.filter((_, i) => i % 2 === 1);
            return left.map((text) =>
              right.indexOf(plain(bank.find((c) => plain(c.front) === text)?.back ?? "")),
            );
          }, cards[lesson] ?? []);
        for (const [j, k] of pairs.entries()) {
          expect(k).toBeGreaterThanOrEqual(0);
          await pick(j);
          await pick(pairs.length + k);
        }
      } else if (q?.kind === "choice") await pick(q.answer);
      else if (q?.kind === "multi") for (const option of q.answers) await pick(option);
      else if (q?.kind === "order") {
        const indexes = await form
          .locator(".question-option > div")
          .evaluateAll(
            (els, items) =>
              items.map((html) =>
                els.findIndex(
                  (el) =>
                    el.textContent ===
                    new DOMParser().parseFromString(html, "text/html").body.textContent,
                ),
              ),
            q.items,
          );
        for (const index of indexes) await pick(index);
      } else {
        const field = form.getByRole("textbox");
        const value = q?.kind === "number" ? String(q.answer) : card?.gap;
        if (!value) throw new Error(`No value for ${id}`);
        if (q?.kind === "number" && !miss) {
          miss = id;
          wrong = true;
        }
        await focus(field);
        await page.keyboard.type(wrong ? "-99" : value);
      }
      await submit();
    }
    await expect(form.locator(".question-verdict")).toHaveAttribute(
      "data-outcome",
      wrong ? "wrong" : "right",
    );
    await expect(form.locator(".question-reply")).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    await submit();
    if (i === 4) {
      await expect(form).toHaveAttribute("data-done", "false");
      const current = await form.getAttribute("data-question");
      await page.reload();
      await expect(form).toHaveAttribute("data-question", current ?? "");
    }
  }
  await expect(page.locator(".practice-finish")).toBeVisible();
  await expect(page.locator(".practice-stats")).toContainText("9/10");
  await expect(page.locator(".practice-xp")).toHaveText("+110 XP");
  const link = page.locator(".practice-finish a");
  if (isMobile) await link.tap();
  else await page.keyboard.press("Enter");
  await expect(page).toHaveURL(new RegExp(`/lessons/${lesson}`), { timeout: 20000 });
  expect(errors).toEqual([]);
});

test("a missed question is ready for review before the lesson ends", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("cogore:path", "inference"));
  await page.goto("/lessons/kv-cache-memory#quiz");
  await expect(page.locator("[data-lesson-test] a")).toHaveAttribute(
    "href",
    "/paths/inference/test?lesson=kv-cache-memory",
  );
  const form = page.locator(".quiz-question[data-active]");
  await form.getByRole("textbox").fill("12 KiB");
  await form.locator(".quiz-check").click();
  await expect(form.locator(".question-verdict")).toHaveAttribute("data-outcome", "wrong");
  await expect(form.locator(".quiz-check")).toBeEnabled();
  await form.locator(".calculation summary").click();
  const line = await form.locator(".calculation > div").innerText();
  expect(line).toContain("bytes");
  await page.goto("/review");
  await expect(page.locator(".review-front")).toContainText("48 layers");
  await page.locator(".review-show").click();
  await expect(page.locator(".review-back")).toContainText("bytes");
  await page.locator(".review-back .calculation summary").click();
  await expect(page.locator(".review-back .calculation > div")).toHaveText(line);
});

test("a finished lesson links back to the path instead of starting a skip test", async ({
  page,
}) => {
  await page.goto("/lessons/logs-and-exponents");
  await expect(page.locator("[data-lesson]")).toHaveAttribute("data-status", "open");
  await page.locator("[data-finish-link]").click();
  await page.waitForURL((url) => url.pathname !== "/lessons/logs-and-exponents");
  await page.goto("/paths/pretraining/test?lesson=logs-and-exponents");
  const section = page.locator('[data-phase="start"]');
  await expect(section.locator('cogore-companion[data-state="sleep"]')).toBeVisible();
  await expect(section.getByRole("link")).toHaveAttribute("href", "/paths/pretraining");
  await expect(page.locator(".placement-estimate")).toHaveCount(0);
  await page.goto("/lessons");
  await expect(page.locator("#math [data-done-count]")).toHaveText("1");
});

test("track links open the list and filters survive reload", async ({ page }) => {
  await page.goto("/lessons#data");
  await expect(page.locator("#data ul")).toBeVisible();
  await page.locator('[name="word"]').fill("next tok");
  await page.locator('[name="left"]').check();
  await page.reload();
  await expect(page.locator('[name="left"]')).toBeChecked();
  await expect(page.locator('[data-lesson-row="next-token-loss"]')).toBeVisible();
  await page.locator('[name="word"]').fill("zzzzzzz");
  await expect(page.locator("[data-none] cogore-companion")).toBeVisible();
  await page.locator("[data-clear]").click();
  await expect(page.getByRole("searchbox")).toBeFocused();
  await page.goto("/labs#data");
  await expect(page.locator("#data .lab-tile").first()).toBeVisible();
  await expect(page.locator("[data-lab]")).toHaveCount(0);
});
