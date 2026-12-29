import { readFile } from "node:fs/promises";
import type { Page } from "@playwright/test";
import type { BoardFile } from "../../../packages/board/src/doc/schema";

const names = {
  Save: "Save on this device",
  Export: "Export board file",
  Import: "Import board file",
} as const;

/** Open the board file menu: the sandbox menu or the full board menu. */
export async function openBoardFile(page: Page) {
  const menu = page.locator("details.board-file-menu, details.board-menu").first();
  if (!(await menu.evaluate((element) => (element as HTMLDetailsElement).open)))
    await menu.locator("summary").click();
  return menu;
}

/** Use one action in the board file menu. */
export async function boardFile(page: Page, action: keyof typeof names) {
  const menu = await openBoardFile(page);
  await menu.getByRole("button", { name: names[action], exact: true }).click();
}

/** Export the open board and read the downloaded file. */
export async function exportBoard(page: Page): Promise<BoardFile> {
  const pending = page.waitForEvent("download");
  await boardFile(page, "Export");
  const path = await (await pending).path();
  if (!path) throw Error("The board file was not downloaded.");
  return JSON.parse(await readFile(path, "utf8"));
}
