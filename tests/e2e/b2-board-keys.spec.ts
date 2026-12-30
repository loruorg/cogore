import { expect, type Page, test } from "@playwright/test";
import { partsCatalog } from "./support/boards";
import { playAction } from "./support/c-board";
import { openFirstLevel } from "./support/first-level";

const boardOf = (page: Page) =>
  page.getByRole("application", { name: "System board", exact: true });
const mirrorOf = (page: Page) => page.getByRole("tree", { name: "Board structure" });

test("board keys keep native button and field actions on /sandbox", async ({ page }) => {
  await page.goto("/sandbox");
  const board = boardOf(page),
    mirror = mirrorOf(page);
  await expect(board).toBeVisible();
  // A field keeps its letters. The board does not take "a" as its add key.
  // Phones keep the parts in a sheet: open it first.
  const catalog = await partsCatalog(page);
  const search = catalog.getByRole("searchbox", { name: "Find a part" });
  await search.fill("Memory cache");
  await search.press("a");
  await expect(search).toHaveValue("Memory cachea");
  await search.fill("Memory cache");
  // Enter on a focused part button is a native click: it adds and selects the part.
  const cache = catalog.getByRole("button", { name: "Memory cache", exact: true });
  await cache.focus();
  await page.keyboard.press("Enter");
  const cacheItem = mirror.getByRole("treeitem", { name: /^Memory cache,/ });
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  const count = await mirror.getByRole("treeitem").count();
  // Board keys on a focused button do not delete the selected part.
  const fileMenu = page.locator(".board-file-menu summary");
  await fileMenu.click();
  const exportButton = page.getByRole("button", { name: "Export board file", exact: true });
  await exportButton.focus();
  await page.keyboard.press("Delete");
  await page.keyboard.press("a");
  await expect(mirror.getByRole("treeitem")).toHaveCount(count);
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  // Escape closes the file menu and gives focus back to its button.
  await exportButton.focus();
  await page.keyboard.press("Escape");
  await expect(exportButton).toBeHidden();
  await expect(fileMenu).toBeFocused();
  await fileMenu.click();
  await expect(exportButton).toBeVisible();
  // A press on the board closes the menu and clears the selection.
  await board.click({ position: { x: 8, y: 8 } });
  await expect(exportButton).toBeHidden();
  await expect(cacheItem).toHaveAttribute("aria-selected", "false");
  // On the focused board, arrows select and Delete removes.
  await board.focus();
  await page.keyboard.press("ArrowRight");
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Delete");
  await expect(mirror.getByRole("treeitem")).toHaveCount(count - 1);
});

test("board keys keep native button and field actions on /play/signal-01", async ({ page }) => {
  await openFirstLevel(page);
  const board = boardOf(page),
    mirror = mirrorOf(page);
  const count = (await mirror.getByRole("treeitem").count()) + 1;
  // Enter on a focused tray tile is a native click: it adds the part.
  await page.locator(".tray-part", { hasText: "Redis cache" }).focus();
  await page.keyboard.press("Enter");
  const cacheItem = mirror.getByRole("treeitem", { name: /^Redis cache,/ });
  await expect(cacheItem).toHaveCount(1);
  await expect(mirror.getByRole("treeitem")).toHaveCount(count);
  // The cache wins the level: Run opens the report. Close it to edit again.
  await expect(page.locator(".play-run")).toHaveAttribute("data-ready", "true", {
    timeout: 15_000,
  });
  await page.locator(".play-run").click();
  const report = page.locator(".play-report");
  await expect(report).toContainText("Passed", { timeout: 15_000 });
  await expect(page.locator(".play-run")).toBeEnabled();
  await report.getByRole("button", { name: "Close report", exact: true }).click();
  await expect(report).toHaveCount(0);
  await playAction(page, "Board parts");
  await page
    .getByRole("complementary", { name: "Board parts" })
    .getByRole("button", { name: /^Redis cache \d+ connections$/ })
    .click();
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  // Board keys on a focused button do not delete the selected part or start a run.
  const undo = page.locator(".game-top").getByRole("button", { name: "Undo", exact: true });
  await undo.focus();
  await page.keyboard.press("Delete");
  await page.keyboard.press("a");
  await expect(mirror.getByRole("treeitem")).toHaveCount(count);
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  // A field keeps its editing keys. Backspace edits the text and does not remove the part.
  const replicas = page
    .getByRole("region", { name: "Redis cache settings" })
    .getByRole("spinbutton", { name: "Replicas", exact: true });
  await expect(replicas).toHaveValue("1");
  await replicas.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Backspace");
  await expect(replicas).toHaveValue("");
  await expect(mirror.getByRole("treeitem")).toHaveCount(count);
  // An empty field keeps the saved value when it loses focus.
  await board.focus();
  await expect(replicas).toHaveValue("1");
  await expect(cacheItem).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Delete");
  await expect(mirror.getByRole("treeitem")).toHaveCount(count - 1);
});

// A survive level has no live check, so its board traffic moves only during a run.
test("modified run keys and IME input do not start a run", async ({ page }) => {
  await page.goto("/play/signal-20");
  const board = boardOf(page);
  await expect(board).toHaveAttribute("data-traffic", /^(paused|pausing)$/, { timeout: 15_000 });
  await expect(page.getByRole("button", { name: "Run", exact: true })).toBeEnabled();
  await board.focus();
  for (const key of ["Control+k", "Meta+k", "Alt+k"]) {
    await page.keyboard.press(key);
    await expect(board).not.toHaveAttribute("data-traffic", "running");
    // Mod+K opens the command palette. Close it so that the next key reaches the board.
    await page.keyboard.press("Escape");
  }
  await board.dispatchEvent("keydown", { key: "k", code: "KeyK", isComposing: true });
  // A run starts within a few frames. Give it time, then make sure that none started.
  await page.waitForTimeout(300);
  await expect(board).not.toHaveAttribute("data-traffic", "running");
  await board.focus();
  await page.keyboard.press("k");
  await expect(board).toHaveAttribute("data-traffic", "running");
});
