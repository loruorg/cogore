import { readFile } from "node:fs/promises";
import { expect, type Page } from "@playwright/test";
import { boardMenu, closePartsSheet } from "./boards";

const escapeText = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The open sandbox board, ready for edits. */
export async function openSandbox(page: Page) {
  await page.goto("/sandbox");
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
  // "Add part" opens the parts catalog (a sheet on narrow screens).
  await expect(page.getByRole("button", { name: "Add part", exact: true })).toBeEnabled();
}

/** The settings of the selected part. Narrow screens open them from the selection bar. */
export async function partSettings(page: Page, name: string) {
  const region = page.getByRole("region", { name: `${name} settings`, exact: true });
  // Wide screens show the settings of the selected part at once.
  const wide = await page.evaluate(() => matchMedia("(min-width: 900px)").matches);
  if (!wide && !(await region.isVisible())) {
    // The parts sheet covers the selection bar until it closes.
    await closePartsSheet(page);
    await page.getByRole("button", { name: "Settings", exact: true }).click();
  }
  await expect(region).toBeVisible();
  return region;
}

/** Select the part on the far left with the keyboard. */
export async function selectFirstPart(page: Page) {
  const board = page.getByRole("application", { name: "System board" });
  await board.focus();
  await page.keyboard.press("Escape");
  await page.keyboard.press("ArrowRight");
}

/** Open the "Board parts" list from the board view controls. */
export async function partsPanel(page: Page) {
  const panel = page.getByRole("complementary", { name: "Board parts" });
  if (!(await panel.isVisible()))
    await page.getByRole("button", { name: "Parts", exact: true }).click();
  await expect(panel).toBeVisible();
  return panel;
}

/** Select a part by name in the "Board parts" list. The list closes after the click. */
export async function selectPart(page: Page, name: string) {
  const panel = await partsPanel(page);
  await panel
    .getByRole("button", { name: new RegExp(`^${escapeText(name)} \\d+ connections$`) })
    .click();
  await expect(panel).toBeHidden();
}

/** The screen reader tree row of one part, found by the start of its name. */
export function boardTreeItem(page: Page, name: string) {
  return page
    .getByRole("tree", { name: "Board structure" })
    .getByRole("treeitem", { name: new RegExp(`^${escapeText(name)},`) });
}

/** Read a board file download as JSON. */
export async function downloadJson(page: Page, start: () => Promise<void>) {
  const result = page.waitForEvent("download");
  await start();
  const download = await result;
  return {
    name: download.suggestedFilename(),
    file: JSON.parse(await readFile((await download.path()) ?? "", "utf8")),
  };
}

/** Export the board file. The menu button is "Export board file". */
export async function exportBoard(page: Page) {
  const menu = await boardMenu(page);
  return downloadJson(page, () =>
    menu.getByRole("button", { name: "Export board file", exact: true }).click(),
  );
}
