import { readdirSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import type { BoardSnapshot, ChallengeText } from "../../packages/schema/src/index";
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

const words = stageContent<ChallengeText>("text/en/challenges/url-shortener.json");
const reference = stageContent<BoardSnapshot>("challenges/url-shortener.s1.ref.json");
const title = (id: string) => words.stages[id]?.title ?? id;
// Every authored challenge file (not its stage boards) must be registered and listed.
const authored = readdirSync(new URL("../../packages/content/challenges/", import.meta.url))
  .filter((name) => /^[a-z0-9]+(?:-[a-z0-9]+)*\.json$/.test(name))
  .map((name) => name.slice(0, -".json".length))
  .sort();

async function expectListed(page: Page) {
  await page.goto("/challenges");
  const rows = page.locator("section.challenge-list li[data-challenge]");
  await expect(rows).toHaveCount(authored.length);
  const listed = await rows.evaluateAll((nodes) =>
    nodes.map((node) => node.getAttribute("data-challenge")).sort(),
  );
  expect(listed).toEqual(authored);
  for (const id of authored)
    await expect(page.locator(`li[data-challenge="${id}"] h2 a`)).toHaveAttribute(
      "href",
      `/c/${id}`,
    );
}

test("the challenge list shows every authored challenge", async ({ page }) => {
  await expectListed(page);
});

test("URL shortener: stage 1 passes with its reference board and stage 2 starts from it", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/c/url-shortener");
  await expect(
    page.getByRole("heading", { level: 1, name: words.title, exact: true }),
  ).toBeVisible();
  await expect(page.locator(".challenge-footer")).toHaveText(words.attribution);
  await expect(page.locator(".challenge-local")).toHaveText(stageMessages["stage.localOnly"]);
  await expectStageLayout(page);
  await startStages(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(title("s1"));
  await expect(page.locator(".stage-carried")).toHaveCount(0);
  // The unedited given board fails stage 1.
  await testStage(page, false);
  await expect(
    page.getByRole("button", { name: stageMessages["challenge.nextStage"], exact: true }),
  ).toHaveCount(0);
  await importStageBoard(page, reference);
  const parts = await boardPartCount(page);
  await testStage(page, true);
  await expectStageLayout(page);
  await nextStage(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(title("s2"));
  await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(1);
  // Stage 2 carries the passed board: same parts, and the carried notice.
  await expect(page.locator(".stage-carried")).toBeVisible();
  expect(await boardPartCount(page)).toBe(parts);
  // The carried stage 1 design does not solve stage 2: the stage adds new work.
  await testStage(page, false);
  // A reload continues at stage 2 with the carried board.
  await page.reload();
  await startStages(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(title("s2"));
  expect(await boardPartCount(page)).toBe(parts);
  expect(errors).toEqual([]);
});

test("the challenge list loads the data of a challenge only to recheck its saved stage", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const loaded: string[] = [];
  page.on("request", (request) => {
    const file = /^\/packs\/[^/]+\/challenge-([a-z0-9-]+)\.[a-f0-9]{16}\.json$/.exec(
      new URL(request.url()).pathname,
    );
    if (file?.[1]) loaded.push(file[1]);
  });
  const stages = Object.keys(words.stages).length;
  const row = page.locator('li[data-challenge="url-shortener"]');
  const checked = page.locator("section.challenge-list [data-challenge-progress]");
  // A new guest has no saved attempt, so the list checks each row and loads no data.
  await page.goto("/challenges");
  await expect(checked).toHaveCount(authored.length, { timeout: 60_000 });
  await expect(row.locator("[data-challenge-progress]")).toHaveText(
    `${stageMessages["challenge.stages"]}: 0 / ${stages}`,
  );
  expect(loaded).toEqual([]);
  await page.goto("/c/url-shortener");
  await startStages(page);
  await importStageBoard(page, reference);
  await testStage(page, true);
  await nextStage(page);
  // The saved stage shows only after its recheck with the loaded challenge data.
  await page.goto("/challenges");
  await expect(row.locator("[data-challenge-progress]")).toHaveText(
    `${stageMessages["challenge.stages"]}: 1 / ${stages}`,
    { timeout: 60_000 },
  );
  await expect(row.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(1);
  await expect(row.locator(".challenge-stages > li").first()).toContainText(title("s1"));
  await expect(checked).toHaveCount(authored.length, { timeout: 60_000 });
  expect(loaded).toEqual(["url-shortener"]);
  expect(errors).toEqual([]);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("the challenge list shows every authored challenge", async ({ page }) => {
    await expectListed(page);
  });
  test("the brief and the static board of stage 1 show", async ({ page }) => {
    await page.goto("/c/url-shortener");
    await expect(page.getByRole("heading", { level: 1, name: words.title })).toBeVisible();
    await expect(page.getByText(words.brief, { exact: true })).toBeVisible();
    await expect(page.locator(".challenge-preview svg")).toBeVisible();
    await expect(page.getByText(stageMessages["stage.needsScript"], { exact: true })).toBeVisible();
    await expect(page.locator(".challenge-stages > li")).toHaveCount(
      Object.keys(words.stages).length + 1,
    );
    await expect(page.locator(".challenge-footer")).toHaveText(words.attribution);
    await expectStageLayout(page);
  });
});
