import { expect, type Page, test } from "@playwright/test";

/** The Keyboard section; folded groups open on demand. */
/** The island is ready when its buttons are enabled. */
async function openSettings(page: Page) {
  await page.goto("/settings");
  await expect(
    page.locator("#keyboard").getByRole("button", { name: "Change the key for Rename" }),
  ).toBeEnabled();
}

async function keyRow(page: Page, group: string, id: string) {
  const section = page.locator("#keyboard");
  const details = section.locator("details", { has: page.locator(`[data-command="${id}"]`) });
  if ((await details.getAttribute("open")) === null)
    await section.locator("summary", { hasText: group }).click();
  const row = section.locator(`[data-command="${id}"]`);
  await expect(row).toBeVisible();
  return row;
}

async function rebind(page: Page, group: string, id: string, title: string, key: string) {
  const row = await keyRow(page, group, id);
  await row.getByRole("button", { name: `Change the key for ${title}` }).click();
  await expect(row.locator(".key-capture")).toBeFocused();
  await page.keyboard.press(key);
  return row;
}

test("Settings opens the key help and rebinds keys with conflict checks (UX-06)", async ({
  page,
}) => {
  await openSettings(page);
  const section = page.locator("#keyboard");
  await expect(section.getByRole("heading", { name: "Keyboard" })).toBeVisible();
  await expect(section).toContainText("Your keys stay on this device.");
  // The help sheet opens from Settings too.
  await section.getByRole("button", { name: "Show all keys" }).click();
  const help = page.getByRole("dialog", { name: "Keyboard help" });
  await expect(help).toBeVisible();
  await help.getByRole("button", { name: "Close", exact: true }).click();
  await expect(help).toBeHidden();

  // A browser or system key is refused, and capture waits for another key.
  const add = await keyRow(page, "Tools", "add");
  await add.getByRole("button", { name: "Change the key for Quick add" }).click();
  await page.keyboard.press("Alt+q");
  await expect(add.getByRole("alert")).toContainText("The browser or the system uses this key.");
  // A key of another command is a conflict.
  await page.keyboard.press("v");
  await expect(add.getByRole("alert")).toContainText("V is used by Select tool.");
  await add.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(add.getByRole("alert")).toHaveCount(0);

  // "Use it here" moves the key: the hand tool then has no key.
  const select = await rebind(page, "Tools", "select", "Select tool", "h");
  await expect(select.getByRole("alert")).toContainText("H is used by Hand tool.");
  await select.getByRole("button", { name: "Use it here" }).click();
  await expect(select.locator(".key-cap")).toHaveText(["H"]);
  await expect(section.locator('[data-command="hand"]')).toContainText("No key");
  await expect(page.getByRole("status", { name: "Settings status" })).toContainText(
    "Select tool: H.",
  );
  // The help sheet shows the new keys.
  await section.getByRole("button", { name: "Show all keys" }).click();
  await expect(help.locator('[data-command="select"] .key-cap')).toHaveText(["H"]);
  await page.keyboard.press("Escape");

  // One reset, then all.
  await select.getByRole("button", { name: "Reset the key for Select tool" }).click();
  await expect(select.locator(".key-cap")).toHaveText(["V"]);
  await section.getByRole("button", { name: "Reset all keys" }).click();
  await expect(section.locator('[data-command="hand"] .key-cap')).toHaveText(["H"]);
  await expect(section.getByRole("button", { name: "Reset all keys" })).toHaveCount(0);
});

test("a rebound key works on the board, and its old key stops (A11Y-22)", async ({ page }) => {
  await openSettings(page);
  const add = await rebind(page, "Tools", "add", "Quick add", "q");
  await expect(add.locator(".key-cap")).toHaveText(["Q"]);
  const run = await rebind(page, "Run", "toggleRun", "Run or pause", "p");
  await expect(run.locator(".key-cap")).toHaveText(["P"]);

  // The keys stay on this device: the play page reads them.
  await page.goto("/play/signal-20");
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-traffic", /^(paused|pausing)$/, { timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Run", exact: true })).toBeEnabled();
  await board.focus();
  await page.keyboard.press("a");
  await page.keyboard.press("k");
  await page.waitForTimeout(300);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(board).not.toHaveAttribute("data-traffic", "running");
  await page.keyboard.press("q");
  const quickAdd = page.getByRole("dialog", { name: "Add a part" });
  await expect(quickAdd).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(quickAdd).toBeHidden();
  await board.focus();
  await page.keyboard.press("p");
  await expect(board).toHaveAttribute("data-traffic", "running");
});
