import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import {
  exportBoard,
  openSandbox,
  partSettings,
  partsPanel,
  selectFirstPart,
  selectPart,
  boardTreeItem as treeItem,
} from "./support/b-board";
import { addBoardPart, boardFileAction, boardParts } from "./support/boards";

async function importFile(page: Page, name: string, data: unknown) {
  await page.getByLabel("Import board file").setInputFiles({
    name,
    mimeType: "application/json",
    buffer: Buffer.from(typeof data === "string" ? data : JSON.stringify(data)),
  });
}

test("parts connect and one undo restores the previous graph", async ({ page }) => {
  await openSandbox(page);
  await addBoardPart(page, "API server");
  await addBoardPart(page, "Postgres");
  let parts = await partsPanel(page);
  await expect(parts.getByText("2 parts · 0 connections")).toBeVisible();
  await selectPart(page, "API server");
  const settings = await partSettings(page, "API server");
  await settings.getByRole("button", { name: "Postgres", exact: true }).click();
  await boardParts(page, 2, 1);
  await expect(
    settings.getByRole("button", { name: "API server to Postgres settings", exact: true }),
  ).toBeVisible();
  parts = await partsPanel(page);
  await expect(parts.getByText("2 parts · 1 connection")).toBeVisible();
  await expect(parts.getByRole("button", { name: "API server 1 connection" })).toBeVisible();
  // The open list covers the view controls, so close it first.
  await parts.getByRole("button", { name: "Close panel" }).click();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await boardParts(page, 2, 0);
  parts = await partsPanel(page);
  await expect(parts.getByText("2 parts · 0 connections")).toBeVisible();
  await parts.getByRole("button", { name: "Close panel" }).click();
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await boardParts(page, 2, 1);
  parts = await partsPanel(page);
  await expect(parts.getByText("2 parts · 1 connection")).toBeVisible();
});

test("settings, labels, and parts survive a saved board reload", async ({ page }) => {
  await openSandbox(page);
  await addBoardPart(page, "API server");
  // Part names come from the board file. The sandbox has no rename field.
  const { file } = await exportBoard(page);
  const node = Object.values(file.snapshot.nodes)[0] as Record<string, unknown>;
  node.label = "Orders API";
  await importFile(page, "named.cogore.json", file);
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board imported.");
  await selectPart(page, "Orders API");
  const settings = await partSettings(page, "Orders API");
  const replicas = settings.getByRole("spinbutton", { name: "Replicas", exact: true });
  await replicas.fill("3");
  await replicas.press("Tab");
  await expect(treeItem(page, "Orders API")).toContainText("Orders API, 3 replicas");
  await boardFileAction(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  await page.reload();
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
  await boardParts(page, 1, 0);
  await expect(treeItem(page, "Orders API")).toContainText("Orders API, 3 replicas, 0 connections");
  await expect((await partsPanel(page)).getByText("1 part · 0 connections")).toBeVisible();
  await selectPart(page, "Orders API");
  await expect(
    (await partSettings(page, "Orders API")).getByRole("spinbutton", {
      name: "Replicas",
      exact: true,
    }),
  ).toHaveValue("3");
});

test("keyboard commands add, copy, delete, and undo without trapping Tab", async ({ page }) => {
  await openSandbox(page);
  await addBoardPart(page, "API server");
  await boardParts(page, 1, 0);
  const board = page.getByRole("application", { name: "System board" });
  await selectFirstPart(page);
  const mac = await page.evaluate(() => /Mac|iPhone|iPad/.test(navigator.platform));
  await page.keyboard.press(mac ? "Meta+d" : "Control+d");
  await boardParts(page, 2, 0);
  await selectFirstPart(page);
  await page.keyboard.press("Delete");
  await boardParts(page, 1, 0);
  await page.keyboard.press(mac ? "Meta+z" : "Control+z");
  await boardParts(page, 2, 0);
  await expect(board).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(board).not.toBeFocused();
  await boardParts(page, 2, 0);
  await expect((await partsPanel(page)).getByText("2 parts · 0 connections")).toBeVisible();
});

test("export contains the current editable document", async ({ page }) => {
  await openSandbox(page);
  await addBoardPart(page, "Redis cache");
  const { name, file } = await exportBoard(page);
  expect(name).toBe("board.cogore.json");
  expect(file.schema).toBe(1);
  expect(Object.values(file.snapshot.nodes)).toEqual([
    expect.objectContaining({ type: "cache.redis", kind: "part" }),
  ]);
});

test("import restores a document and malformed input keeps the current board", async ({ page }) => {
  await openSandbox(page);
  await addBoardPart(page, "Redis cache");
  const { file } = await exportBoard(page);
  await importFile(page, "broken.cogore.json", '{"schema":1}');
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText(
    "Invalid board file.",
  );
  const parts = await partsPanel(page);
  await expect(parts.getByText("1 part · 0 connections")).toBeVisible();
  const node = Object.values(file.snapshot.nodes)[0] as Record<string, unknown>;
  node.label = "Imported cache";
  await importFile(page, "saved.cogore.json", file);
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board imported.");
  await expect(parts.getByRole("button", { name: "Imported cache 0 connections" })).toBeVisible();
  await boardParts(page, 1, 0);
  await expect(
    page.getByRole("tree", { name: "Board structure" }).getByRole("treeitem"),
  ).toContainText("Imported cache, 1 replica, 0 connections");
});

test("a newer document opens read-only and preserves unknown fields on export", async ({
  page,
}) => {
  await openSandbox(page);
  await addBoardPart(page, "API server");
  const { file } = await exportBoard(page);
  file.schema = 2;
  file.snapshot.meta.schema = 2;
  file.snapshot.meta.futureFlag = "keep";
  await importFile(page, "future.cogore.json", file);
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText(
    "Update available. Reload.",
  );
  // No part can be added. Phones keep the parts in a sheet, and a read-only board turns
  // off its opener, so the sheet cannot open.
  const catalog = page.getByRole("region", { name: "Parts" });
  if (await catalog.isVisible())
    await expect(catalog.locator(".catalog-part").first()).toBeDisabled();
  else await expect(page.getByRole("button", { name: "Add part", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
  const { file: saved } = await exportBoard(page);
  expect(saved.snapshot.meta.futureFlag).toBe("keep");
  expect(saved.schema).toBe(2);
});

test("the board remains usable with reduced motion and has no serious accessibility errors", async ({
  page,
}, info) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openSandbox(page);
  await addBoardPart(page, "API server");
  await partSettings(page, "API server");
  const report = await new AxeBuilder({ page }).analyze();
  expect(
    report.violations.filter((issue) => issue.impact === "critical" || issue.impact === "serious"),
  ).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.getByRole("button", { name: "Close settings" }).click();
  await page.screenshot({ path: info.outputPath("board.png") });
});
