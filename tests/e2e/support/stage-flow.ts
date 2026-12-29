import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { createDocument, exportDocument } from "../../../packages/board/src/doc/document";
import type { Messages } from "../../../packages/i18n/src/index";
import type { BoardSnapshot } from "../../../packages/schema/src/index";

/** Authored content files, read the same way the CLI reads them. */
export const stageContent = <T>(file: string) =>
  JSON.parse(
    readFileSync(new URL(`../../../packages/content/${file}`, import.meta.url), "utf8"),
  ) as T;
export const stageMessages = JSON.parse(
  readFileSync(new URL("../../../packages/i18n/messages/en.json", import.meta.url), "utf8"),
) as Messages;

/** Start or continue the attempt and wait for the live board. */
export async function startStages(page: Page) {
  const button = page.locator(".challenge-overview > button");
  await expect(button).toBeEnabled({ timeout: 30_000 });
  await button.click();
  await expect(
    page.getByRole("application", { name: stageMessages["board.system"], exact: true }),
  ).toBeVisible({ timeout: 30_000 });
  await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled({
    timeout: 30_000,
  });
}

/** Put an authored board on the stage through the board file import. */
export async function importStageBoard(page: Page, board: BoardSnapshot) {
  const doc = createDocument(board);
  const file = exportDocument(doc);
  doc.destroy();
  await page.getByLabel(stageMessages["board.importFile"], { exact: true }).setInputFiles({
    name: "stage.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
  await expect(page.locator(".challenge-actions > output")).toHaveCount(0);
}

export async function testStage(page: Page, pass: boolean) {
  await page.getByRole("button", { name: stageMessages["challenge.submit"], exact: true }).click();
  await expect(page.locator(`.challenge-actions > output[data-pass="${pass}"]`)).toBeVisible({
    timeout: 60_000,
  });
  await expect(page.locator(`.stage-result[data-pass="${pass}"]`)).toBeVisible();
}

export async function nextStage(page: Page) {
  await page
    .getByRole("button", { name: stageMessages["challenge.nextStage"], exact: true })
    .click();
  await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled({
    timeout: 30_000,
  });
}

/** The part count of the live board, from the board structure tree. */
export async function boardPartCount(page: Page) {
  const tree = page.getByRole("tree", { name: stageMessages["board.structure"], exact: true });
  await expect(tree).toHaveAttribute("data-parts", /\d+/);
  return Number(await tree.getAttribute("data-parts"));
}

/** No sideways page scroll and at most one filled button in view. */
export async function expectStageLayout(page: Page) {
  const width = await page.evaluate(() => ({
    scroll: document.documentElement.scrollWidth,
    inner: window.innerWidth,
  }));
  expect(width.scroll).toBeLessThanOrEqual(width.inner);
  const filled = await page.locator(".challenge-app .challenge-primary:visible").count();
  expect(filled).toBeLessThanOrEqual(1);
}
