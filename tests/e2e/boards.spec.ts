import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { addBoardPart, boardFileAction, boardParts, renameBoard } from "./support/boards";
import { offlineOrigin, waitForSavedPage } from "./support/offline-origin";

test("guest boards can be created, named, found, reopened, and deleted", async ({
  page,
  context,
}) => {
  await page.goto("/boards");
  await expect(page.getByRole("heading", { name: "Your next system starts here" })).toBeVisible();
  await page.getByRole("button", { name: "New board" }).click();
  await expect(page.getByRole("application")).toBeVisible();
  await renameBoard(page, "Orders design");
  const first = page.url();
  await addBoardPart(page, "API server");
  await boardFileAction(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  await page.getByRole("link", { name: "My boards" }).click();
  await expect(page.getByRole("link", { name: "Orders design On this device" })).toBeVisible();
  await page.getByRole("button", { name: "New board" }).click();
  await renameBoard(page, "Cache design");
  expect(page.url()).not.toBe(first);
  await page.getByRole("link", { name: "My boards" }).click();
  await page.getByRole("searchbox", { name: "Find a board" }).fill("Orders");
  await expect(page.getByRole("link", { name: "Cache design On this device" })).not.toBeVisible();
  await page.getByRole("link", { name: "Orders design On this device" }).click();
  await boardParts(page, 1);
  await page.getByRole("link", { name: "My boards" }).click();
  await page.getByRole("button", { name: "Delete Orders design" }).click();
  await page.getByRole("button", { name: "Keep board" }).click();
  await expect(page.getByRole("link", { name: "Orders design On this device" })).toBeVisible();
  const peer = await context.newPage();
  await peer.goto(first);
  await expect(peer.getByRole("application")).toBeVisible();
  await page.getByRole("button", { name: "Delete Orders design" }).click();
  await page.getByRole("button", { name: "Delete board", exact: true }).click();
  await expect(peer.getByText("This board was deleted.")).toBeVisible();
  await expect(peer.getByRole("application")).not.toBeVisible();
  await peer.close();
  await expect(page.getByRole("link", { name: "Orders design On this device" })).not.toBeVisible();
  await page.reload();
  await expect(page.getByRole("link", { name: "Cache design On this device" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Orders design On this device" })).not.toBeVisible();
  await page.goto(first);
  await expect(page.getByText("Sign in to open this account board.")).toBeVisible();
  await expect(page.getByRole("application")).not.toBeVisible();
});

test("board title validation keeps the old name and long names fit the screen", async ({
  page,
  browserName,
}, info) => {
  await page.goto("/sandbox");
  await expect(page.getByRole("application")).toBeVisible();
  await page.locator(".board-file-menu summary").click();
  const title = page.getByRole("textbox", { name: "Board title" });
  // A new guest board gets a numbered name, such as "Board 1, 9 Oct".
  const name = await title.inputValue();
  expect(name).toMatch(/^Board \d+, \d+ [A-Z][a-z]+$/);
  await title.fill("");
  await title.press(browserName === "webkit" ? "Alt+Tab" : "Tab");
  await expect(page.getByRole("alert")).toContainText("Use a title");
  await expect(title).toHaveValue(name);
  await expect(page.getByRole("heading", { name, exact: true })).toBeAttached();
  for (const colorScheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme });
    await expect(page.locator("html")).toHaveAttribute(
      "data-theme",
      colorScheme === "dark" ? "oxblood" : "white-mask",
    );
    await page.screenshot({ path: info.outputPath(`title-error-${colorScheme}.png`) });
  }
  await page.locator(".board-file-menu summary").click();
  const long = "Orders".repeat(16);
  await renameBoard(page, long);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.getByRole("link", { name: "My boards" }).click();
  await expect(page.getByRole("link", { name: `${long} On this device` })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("local board links and the board list work after the origin stops", {
  tag: "@fixed-origin",
}, async ({ page }) => {
  const origin = await offlineOrigin();
  try {
    await page.goto(`${origin.url}/sandbox`);
    await expect(page.getByRole("application")).toBeVisible();
    await renameBoard(page, "Offline board");
    await addBoardPart(page, "Redis cache");
    await boardFileAction(page, "Save");
    await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
    await page.evaluate(async () => {
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller)
        await new Promise<void>((resolve) =>
          navigator.serviceWorker.addEventListener("controllerchange", () => resolve(), {
            once: true,
          }),
        );
    });
    await waitForSavedPage(page);
    const list = await page.context().newPage();
    await list.goto(`${origin.url}/boards`);
    await waitForSavedPage(list);
    await list.close();
    await origin.stop();
    await page.getByRole("link", { name: "My boards" }).click();
    await page.getByRole("link", { name: "Offline board On this device" }).click();
    await boardParts(page, 1);
    await addBoardPart(page, "API server");
    await boardFileAction(page, "Save");
    await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
    await page.reload();
    await boardParts(page, 2);
  } finally {
    await origin.stop();
  }
});

test("saved boards fit both themes and expose accessible controls", async ({ page }, info) => {
  for (const colorScheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await page.goto("/boards");
    await page.getByRole("button", { name: "New board" }).click();
    await renameBoard(page, "Search and cache");
    await page.getByRole("link", { name: "My boards" }).click();
    await expect(page.getByRole("link", { name: /Search and cache/ }).first()).toBeVisible();
    const scan = await new AxeBuilder({ page }).analyze();
    expect(
      scan.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
    ).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    await page.screenshot({ path: info.outputPath(`boards-${colorScheme}.png`) });
    const create = page.getByRole("button", { name: "New board" });
    await create.focus();
    await page.keyboard.press("ArrowRight");
    await expect(create).toBeFocused();
    expect(await create.evaluate((element) => element.matches(":focus-visible"))).toBe(true);
    await page.screenshot({ path: info.outputPath(`boards-focus-${colorScheme}.png`) });
  }
});
