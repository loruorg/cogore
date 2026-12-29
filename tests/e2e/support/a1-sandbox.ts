import { readFile } from "node:fs/promises";
import { expect, type Page } from "@playwright/test";
import { boardMenu, closePartsSheet, partsCatalog } from "./boards";

/** Add a catalog part and keep the selection. A selected part connects to the new part. */
export async function addNextPart(page: Page, name: string) {
  const catalog = await partsCatalog(page);
  const search = catalog.getByRole("searchbox", { name: "Find a part" });
  await search.fill(name);
  await catalog.getByRole("button", { name, exact: true }).click();
  await search.fill("");
  await closePartsSheet(page);
}

/** Import a board file into the open sandbox board. */
export async function importBoard(page: Page, file: unknown, name = "test.cogore.json") {
  await page.getByLabel("Import board file").setInputFiles({
    name,
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board imported.");
}

/** Export the sandbox board and read the file. The board file menu closes again. */
export async function exportBoard(page: Page) {
  const next = page.waitForEvent("download");
  const menu = await boardMenu(page);
  await menu.getByRole("button", { name: "Export board file", exact: true }).click();
  const path = await (await next).path();
  if (!path) throw new Error("The export is missing.");
  const file = JSON.parse(await readFile(path, "utf8"));
  if (await menu.evaluate((element) => (element as HTMLDetailsElement).open))
    await menu.locator("summary").click();
  return file;
}
