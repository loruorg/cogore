import { expect, test } from "@playwright/test";
import type { BoardSnapshot, CoreBossText } from "../../packages/schema/src/index";
import {
  boardPartCount,
  expectStageLayout,
  importStageBoard,
  nextStage,
  stageContent,
  stageMessages,
  startStages,
  testStage,
} from "./support/stage-flow";

const words = stageContent<CoreBossText>("text/en/levels/core/boss-shortener.json");
const reference = stageContent<BoardSnapshot>("core/boss-shortener.s1.ref.json");
const title = (id: string) => words.stages[id]?.title ?? id;

test("boss-shortener starts from the map and stage 2 starts from the stage 1 board", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/map");
  const openAll = page.getByRole("button", { name: stageMessages["map.openAll"], exact: true });
  if (await openAll.isVisible()) await openAll.click();
  const row = page.locator('li.map-row[data-level="boss-shortener"]');
  await expect(row).toHaveAttribute("data-boss", "true");
  if (!(await row.isVisible())) {
    await page.locator('details:has(li[data-level="boss-shortener"]) > summary').click();
  }
  await expect(row.locator(".map-row-title")).toHaveText(words.title);
  await row.locator("a.map-row-body").click();
  const play = page.locator('a.map-pop-play[href="/play/boss-shortener"]');
  if (await play.isVisible()) await play.click();
  await expect(page).toHaveURL(/\/play\/boss-shortener$/);
  await expect(
    page.getByRole("heading", { level: 1, name: words.title, exact: true }),
  ).toBeVisible();
  await expect(page.locator(".challenge-header a")).toHaveAttribute("href", "/map");
  await startStages(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(title("s1"));
  await importStageBoard(page, reference);
  const parts = await boardPartCount(page);
  await testStage(page, true);
  await expectStageLayout(page);
  await nextStage(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(title("s2"));
  await expect(page.locator(".stage-carried")).toBeVisible();
  expect(await boardPartCount(page)).toBe(parts);
  // A failed boss stage links the tested idea to the level that taught it.
  await testStage(page, false);
  await expect(page.locator(".stage-result nav a").first()).toHaveAttribute("href", /^\/play\//);
  expect(errors).toEqual([]);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("the boss page shows the brief and the static board of stage 1", async ({ page }) => {
    await page.goto("/play/boss-shortener");
    await expect(page.getByRole("heading", { level: 1, name: words.title })).toBeVisible();
    await expect(page.getByText(words.brief, { exact: true })).toBeVisible();
    await expect(page.locator(".challenge-preview svg")).toBeVisible();
    await expect(page.locator(".challenge-stages > li")).toHaveCount(4);
    await expectStageLayout(page);
  });
});
