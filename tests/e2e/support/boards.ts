import { expect, type Page } from "@playwright/test";

/** Clear the selection, so a new part does not connect to the selected one. */
export async function clearBoardSelection(page: Page) {
  // On narrow screens the parts sheet covers the selection bar: close it first.
  await closePartsSheet(page);
  for (const name of ["Close settings", "Clear the selection"]) {
    const button = page.getByRole("button", { name, exact: true });
    if (await button.isVisible()) await button.click();
  }
}

/** The sandbox parts catalog. Narrow screens keep it in a sheet that "Add part" opens. */
export async function partsCatalog(page: Page) {
  const catalog = page.getByRole("region", { name: "Parts" });
  if (!(await catalog.isVisible()))
    await page.getByRole("button", { name: "Add part", exact: true }).click();
  await expect(catalog).toBeVisible();
  return catalog;
}

/** Add a part from the sandbox catalog with one tap. It lands on a free spot. */
export async function addBoardPart(page: Page, name: string) {
  await clearBoardSelection(page);
  const catalog = await partsCatalog(page);
  await catalog.getByRole("searchbox", { name: "Find a part" }).fill(name);
  await catalog.getByRole("button", { name, exact: true }).click();
  await catalog.getByRole("searchbox", { name: "Find a part" }).fill("");
  await closePartsSheet(page);
}

/** Narrow screens: close the parts sheet, so the whole board shows again. */
export async function closePartsSheet(page: Page) {
  const close = page.getByRole("button", { name: "Close parts", exact: true });
  if (await close.isVisible()) {
    await close.click();
    await expect(close).toBeHidden();
  }
}
export async function boardMenu(page: Page) {
  const menu = page.locator(".board-file-menu");
  if (!(await menu.evaluate((element) => (element as HTMLDetailsElement).open)))
    await menu.locator("summary").click();
  return menu;
}
export async function renameBoard(page: Page, title: string) {
  const menu = await boardMenu(page);
  const field = menu.getByRole("textbox", { name: "Board title" });
  await field.fill(title);
  await field.press("Tab");
  await expect(page.getByRole("heading", { name: title, exact: true })).toBeAttached();
  if (await menu.evaluate((element) => (element as HTMLDetailsElement).open))
    await menu.locator("summary").click();
}
/** The board keeps its part and link counts on its screen reader tree. */
export async function boardParts(page: Page, count: number, connections?: number) {
  const tree = page.getByRole("tree", { name: "Board structure" });
  await expect(tree).toHaveAttribute("data-parts", String(count));
  if (connections !== undefined)
    await expect(tree).toHaveAttribute("data-connections", String(connections));
}
export async function boardFileAction(page: Page, action: "Save" | "Export" | "Import") {
  await boardMenu(page);
  const names = {
    Save: "Save on this device",
    Export: "Export board file",
    Import: "Import board file",
  } as const;
  await page.getByRole("button", { name: names[action], exact: true }).click();
}
