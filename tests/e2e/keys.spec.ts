import { expect, type Page, test } from "@playwright/test";
import { commands } from "../../packages/board/src/keys/registry";
import { openFirstLevel } from "./support/first-level";

const boardOf = (page: Page) =>
  page.getByRole("application", { name: "System board", exact: true });
const mirrorOf = (page: Page) => page.getByRole("tree", { name: "Board structure" });

/** Quick add from the focused board: A, the part name, Enter. */
async function quickAdd(page: Page, name: string) {
  await page.keyboard.press("a");
  const add = page.getByRole("dialog", { name: "Add a part" });
  await expect(add).toBeVisible();
  await expect(add.getByRole("combobox")).toBeFocused();
  await page.keyboard.type(name);
  await expect(add.getByRole("option").first()).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(add).toBeHidden();
}

test("solves signal-01 with board keys only (A11Y-22)", async ({ page }) => {
  await openFirstLevel(page);
  const board = boardOf(page),
    mirror = mirrorOf(page);
  await board.focus();
  await quickAdd(page, "cache");
  // The tray order wins a tie: the first cache is the Redis cache, on the hot trace.
  const cache = mirror.getByRole("treeitem", { name: /^Redis cache,/ });
  await expect(cache).toHaveCount(1);
  // The guided first level clears the selection after the part lands: the next step is Run.
  await expect(cache).toContainText("2 connections");
  await page.keyboard.press("ControlOrMeta+Enter");
  const report = page.locator(".play-report");
  await expect(report).toContainText("Passed", { timeout: 20_000 });
});

test("connects two parts with C, an arrow and Enter on /sandbox", async ({ page }) => {
  await page.goto("/sandbox");
  const board = boardOf(page),
    mirror = mirrorOf(page);
  await expect(board).toBeVisible();
  await board.focus();
  await quickAdd(page, "Postgres");
  // The part lands one frame after the list closes. Wait for it, or the Escape below
  // runs first and the next part is chained to Postgres.
  await expect(mirror.getByRole("treeitem", { name: /^Postgres,/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  // Esc clears the selection, so the next part is not chained to this one.
  await expect(board).toBeFocused();
  // The first Escape can close the quick-add list (WebKit is slower); then one clears the selection.
  const selected = mirror.locator('[role="treeitem"][aria-selected="true"]');
  for (let i = 0; i < 3 && (await selected.count()) > 0; i++) await page.keyboard.press("Escape");
  await expect(selected).toHaveCount(0);
  await quickAdd(page, "API server");
  const api = mirror.getByRole("treeitem", { name: /^API server,/ });
  await expect(api).toHaveAttribute("aria-selected", "true");
  await expect(api).toContainText("0 connections");
  await page.keyboard.press("c");
  // The free spot depends on the screen size. An arrow with no part there says so.
  const status = page.getByRole("status", { name: "Board status" });
  for (const arrow of ["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"]) {
    await page.keyboard.press(arrow);
    await expect(status).toHaveText(/Press Enter/);
    if ((await status.textContent())?.includes("Postgres")) break;
  }
  await expect(status).toHaveText("Press Enter to connect to Postgres.");
  await page.keyboard.press("Enter");
  await expect(api).toContainText("1 connection");
});

test("the help sheet lists every command, filters and highlights a pressed key", async ({
  page,
}) => {
  await page.goto("/sandbox");
  const board = boardOf(page),
    mirror = mirrorOf(page);
  await board.focus();
  await quickAdd(page, "Postgres");
  await expect(mirror.getByRole("treeitem")).toHaveCount(1);
  await board.focus();
  await page.keyboard.press("Shift+?");
  const help = page.getByRole("dialog", { name: "Keyboard help" });
  await expect(help).toBeVisible();
  await expect(help.locator("[data-command]")).toHaveCount(commands.length);
  for (const command of commands)
    await expect(help.locator(`[data-command="${command.id}"] dt`)).not.toBeEmpty();
  const search = help.getByRole("searchbox", { name: "Find a command" });
  await search.fill("undo");
  await expect(help.locator("[data-command]")).toHaveCount(1);
  await expect(help.locator("[data-command]")).toContainText("Undo");
  await search.fill("");
  // Mod+Z while the sheet is open shows Undo and does not undo.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(help.locator('[data-command="undo"]')).toHaveAttribute("aria-current", "true");
  await expect(help.getByRole("status")).toContainText("Undo:");
  await expect(mirror.getByRole("treeitem")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(help).toBeHidden();
  await expect(board).toBeFocused();
});

test("Mod+K opens the command palette from the board and runs a command", async ({ page }) => {
  await page.goto("/sandbox");
  const board = boardOf(page);
  await board.focus();
  await page.keyboard.press("ControlOrMeta+k");
  const palette = page.getByRole("dialog", { name: "Commands" });
  await expect(palette).toBeVisible();
  // Every row shows its key.
  await expect(palette.getByRole("option").first().locator(".key-cap").first()).toBeVisible();
  const viewport = page.viewportSize();
  if (viewport && viewport.width < 640) {
    // Phones: full screen.
    const box = await palette.boundingBox();
    expect(Math.round(box?.height ?? 0)).toBeGreaterThanOrEqual(viewport.height - 1);
  }
  await page.keyboard.type("keyboard help");
  await page.keyboard.press("Enter");
  await expect(palette).toBeHidden();
  await expect(page.getByRole("dialog", { name: "Keyboard help" })).toBeVisible();
});

test("the context menu opens with Shift+F10 and closes back to the board", async ({ page }) => {
  await page.goto("/sandbox");
  const board = boardOf(page);
  await board.focus();
  await quickAdd(page, "Postgres");
  await board.focus();
  await page.keyboard.press("Shift+F10");
  const menu = page.getByRole("menu", { name: "Board menu" });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem").first()).toBeFocused();
  await expect(menu.getByRole("menuitem", { name: /^Duplicate/ })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(menu.getByRole("menuitem").nth(1)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await expect(board).toBeFocused();
});
