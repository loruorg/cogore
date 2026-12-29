import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { enterCode, startEmail } from "./support/auth";
import {
  addBoardPart,
  boardFileAction,
  boardMenu,
  boardParts,
  clearBoardSelection,
  renameBoard,
} from "./support/boards";

// The failure tests must intercept API requests in each browser. A service worker
// can bypass Playwright request routes. Separate origin-stop tests cover the PWA.
test.use({ serviceWorkers: "block" });
// With service workers blocked, offline play cannot start and the page shows its service
// notice. On phones that notice covers board controls: close it when it is in the way.
async function closeServiceNotice(page: Page) {
  await page.addLocatorHandler(page.locator("[data-service-notice]:not([hidden])"), (notice) =>
    notice.getByRole("button", { name: "Close notice", exact: true }).click(),
  );
}
test.beforeEach(async ({ page }) => closeServiceNotice(page));

async function captureState(page: Page, info: TestInfo, name: string) {
  for (const colorScheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme });
    await expect(page.locator("html")).toHaveAttribute(
      "data-theme",
      colorScheme === "dark" ? "oxblood" : "white-mask",
    );
    await page.screenshot({ path: info.outputPath(`${name}-${colorScheme}.png`) });
  }
}

async function signIn(page: Page) {
  const email = `boards-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const start = await startEmail(page, email);
  await enterCode(page, start.code);
  await expect(start.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
}

async function readBoardMetadata(page: Page, id: string) {
  return page.evaluate(async (boardId) => {
    const response = await fetch(`http://localhost:8081/v1/boards/${boardId}`, {
      credentials: "include",
    });
    return {
      status: response.status,
      cache: response.headers.get("cache-control"),
      body: await response.json(),
    };
  }, id);
}

test("account boards sync test settings and protect an open draft from a remote change", async ({
  page,
  context,
  browser,
}) => {
  await page.goto("/sandbox");
  await addBoardPart(page, "Users");
  await page.getByRole("button", { name: "Test settings", exact: true }).click();
  const panel = page.getByRole("complementary", { name: "Test settings" });
  await panel.getByRole("spinbutton", { name: "Requests per second", exact: true }).fill("250");
  await panel.getByRole("button", { name: "Apply settings" }).click();
  await expect(panel).not.toBeVisible();
  await signIn(page);
  await page.goto("/sandbox");
  await (await boardMenu(page)).getByRole("button", { name: "Save to account" }).click();
  await expect(page).toHaveURL(/\/sandbox\/?#[A-Za-z0-9]{12}$/);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
  const peerContext = await browser.newContext({
    storageState: await context.storageState(),
    serviceWorkers: "block",
  });
  try {
    const peer = await peerContext.newPage();
    await closeServiceNotice(peer);
    await peer.goto(page.url());
    await expect(peer.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
    await peer.getByRole("button", { name: "Test settings", exact: true }).click();
    const remote = peer.getByRole("complementary", { name: "Test settings" });
    await expect(
      remote.getByRole("spinbutton", { name: "Requests per second", exact: true }),
    ).toHaveValue("250");
    await page.getByRole("button", { name: "Test settings", exact: true }).click();
    await panel.getByRole("spinbutton", { name: "Requests per second", exact: true }).fill("300");
    await remote.getByRole("spinbutton", { name: "Requests per second", exact: true }).fill("500");
    await remote.getByRole("button", { name: "Apply settings" }).click();
    await expect(remote).not.toBeVisible();
    await expect(panel.getByRole("status")).toContainText("Settings changed in another tab");
    await panel.getByRole("button", { name: "Apply settings" }).click();
    await expect(panel.getByRole("alert")).toContainText("Settings changed in another tab");
    await panel.getByRole("button", { name: "Close settings" }).click();
    await page.reload();
    await page.getByRole("button", { name: "Test settings", exact: true }).click();
    await expect(
      panel.getByRole("spinbutton", { name: "Requests per second", exact: true }),
    ).toHaveValue("500");
  } finally {
    await peerContext.close();
  }
});

test("account boards preserve guest edits, merge two clients, and close after deletion", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(120_000);
  await page.goto("/sandbox");
  await renameBoard(page, "Private orders");
  await addBoardPart(page, "API server");
  await boardFileAction(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  await signIn(page);
  await page.goto("/sandbox");
  const claimed = page.waitForResponse((response) =>
    /\/v1\/boards\/[^/]+\/claim$/.test(response.url()),
  );
  await (await boardMenu(page)).getByRole("button", { name: "Save to account" }).click();
  expect((await claimed).status()).toBe(201);
  await expect(page).toHaveURL(/\/sandbox\/?#[A-Za-z0-9]{12}$/);
  const url = page.url();
  await boardMenu(page);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
  await captureState(page, info, "account-file-menu");
  await page.locator(".board-file-menu summary").click();
  await boardParts(page, 1);
  const peerContext = await browser.newContext({ storageState: await context.storageState() });
  const otherContext = await browser.newContext();
  try {
    const peer = await peerContext.newPage();
    await closeServiceNotice(peer);
    await peer.goto(url);
    await boardParts(peer, 1);
    await addBoardPart(peer, "Postgres");
    await boardParts(page, 2);
    await boardFileAction(peer, "Save");
    await expect(peer.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
    // A real network partition plus the browser's offline notification closes the socket.
    await peerContext.setOffline(true);
    await peer.evaluate(() => window.dispatchEvent(new Event("offline")));
    await addBoardPart(peer, "Redis cache");
    await addBoardPart(page, "Users");
    await peerContext.setOffline(false);
    await peer.evaluate(() => window.dispatchEvent(new Event("online")));
    await boardParts(peer, 4);
    await boardParts(page, 4);
    await renameBoard(peer, "Merged orders");
    await expect(page.getByRole("heading", { name: "Merged orders" })).toBeVisible();
    const savedId = new URL(url).hash.slice(1);
    await expect
      .poll(() =>
        page.evaluate(async (id) => {
          const response = await fetch("http://localhost:8081/v1/boards", {
            credentials: "include",
          });
          const list = await response.json();
          return list.items.find((board: { id: string; title: string }) => board.id === id)?.title;
        }, savedId),
      )
      .toBe("Merged orders");
    const metadata = await readBoardMetadata(page, savedId);
    expect(metadata.status).toBe(200);
    expect(metadata.cache).toBe("no-store");
    expect(metadata.body).toMatchObject({ id: savedId, title: "Merged orders", kind: "sandbox" });
    expect(Object.keys(metadata.body).sort()).toEqual(
      ["id", "ownerId", "title", "levelRef", "kind", "sizeBytes", "updatedAt"].sort(),
    );
    await page.reload();
    await boardParts(page, 4);
    await peer.reload();
    await boardParts(peer, 4);

    const other = await otherContext.newPage();

    await closeServiceNotice(other);
    await signIn(other);
    const denied = await readBoardMetadata(other, savedId);
    expect(denied.status).toBe(404);
    expect(denied.cache).toBe("no-store");
    expect(JSON.stringify(denied.body)).not.toContain("Merged orders");
    await other.goto(url);
    await expect(other.getByText("This board is not available for this account.")).toBeVisible();
    await captureState(other, info, "account-denied");
    await expect(other.getByRole("application")).not.toBeVisible();
    await other.goto("/boards");
    await expect(other.getByRole("link", { name: /Merged orders/ })).not.toBeVisible();

    await page.getByRole("link", { name: "My boards" }).click();
    await expect(page.getByRole("link", { name: "Merged orders Account board" })).toBeVisible();
    await page.getByRole("button", { name: "Delete Merged orders" }).click();
    await captureState(page, info, "delete-account-board");
    const deleted = page.waitForResponse(
      (response) =>
        response.request().method() === "DELETE" && response.url().includes("/v1/boards/"),
    );
    await page.getByRole("button", { name: "Delete board", exact: true }).click();
    expect((await deleted).ok()).toBe(true);
    const removed = await readBoardMetadata(page, savedId);
    expect(removed.status).toBe(404);
    expect(removed.cache).toBe("no-store");
    await expect(page.getByRole("link", { name: /Merged orders/ })).not.toBeVisible();
    await boardMenu(peer);
    await expect(peer.getByRole("status", { name: "Board sync" })).toContainText("Sync stopped.");
    // A closed account board takes no new parts. Phones keep the parts in a sheet.
    const part = peer.locator(".catalog-part").first();
    const addPart = peer.getByRole("button", { name: "Add part", exact: true });
    if (!(await part.isVisible()) && (await addPart.isEnabled())) await addPart.click();
    if (await part.isVisible()) await expect(part).toBeDisabled();
    else await expect(addPart).toBeDisabled();
    await peer.reload();
    await expect(peer.getByText("This board is not available for this account.")).toBeVisible();
    await expect(peer.getByRole("application")).not.toBeVisible();
  } finally {
    await peerContext.close();
    await otherContext.close();
  }
});

test("claim retry keeps notes, account boards reopen during an API outage, and sign-out hides them", async ({
  page,
  context,
}, info) => {
  test.setTimeout(90_000);
  await signIn(page);
  await page.goto("/sandbox");
  await renameBoard(page, "Private notes");
  await addBoardPart(page, "API server");
  await page.getByRole("application").focus();
  await page.keyboard.press("n");
  const note = page.getByRole("region", { name: "Note settings" });
  // Narrow screens open the settings of the selection from the selection bar.
  const open = page.getByRole("button", { name: "Settings", exact: true });
  if (!(await note.isVisible()) && (await open.isVisible())) await open.click();
  const name = note.getByRole("textbox", { name: "Note text" });
  await name.fill("Keep this note");
  await name.press("Tab");
  await clearBoardSelection(page);
  const claimPath = "**/v1/boards/*/claim";
  let savedOnServer = false;
  await page.route(claimPath, async (route) => {
    const response = await route.fetch();
    expect(response.status()).toBe(201);
    savedOnServer = true;
    await route.abort("connectionreset");
  });
  await (await boardMenu(page)).getByRole("button", { name: "Save to account" }).click();
  await expect.poll(() => savedOnServer).toBe(true);
  await expect((await boardMenu(page)).getByRole("alert")).toBeVisible();
  await page.unroute(claimPath);
  await page.getByRole("button", { name: "Save to account" }).click();
  await expect(page).toHaveURL(/\/sandbox\/?#[A-Za-z0-9]{12}$/);
  const savedUrl = page.url();
  await boardMenu(page);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
  await page.locator(".board-file-menu summary").click();
  const downloadEvent = page.waitForEvent("download");
  await boardFileAction(page, "Export");
  const download = await downloadEvent;
  const file = JSON.parse(await readFile((await download.path()) ?? "", "utf8"));
  expect(Object.values(file.snapshot.nodes)).toEqual(
    expect.arrayContaining([expect.objectContaining({ kind: "note", label: "Keep this note" })]),
  );
  await boardFileAction(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  // Drop every API request. Static files still work, as they do from the installed cache.
  await context.route("http://localhost:8081/**", (route) => route.abort("connectionrefused"));
  await page.reload();
  await expect(page.getByRole("heading", { name: "Private notes" })).toBeVisible();
  await boardMenu(page);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Offline.");
  await captureState(page, info, "account-offline");
  await page.locator(".board-file-menu summary").click();
  await addBoardPart(page, "Redis cache");
  await boardFileAction(page, "Save");
  await expect(page.getByRole("status", { name: "Board status" })).toHaveText("Board saved.");
  await page.getByRole("link", { name: "My boards" }).click();
  await expect(page.getByRole("link", { name: "Private notes Account board" })).toBeVisible();
  await page.getByRole("link", { name: "Private notes Account board" }).click();
  await boardParts(page, 2);
  await context.unroute("http://localhost:8081/**");
  await page.evaluate(() => window.dispatchEvent(new Event("online")));
  await boardMenu(page);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
  await page.goto("/settings");
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
  await page.goto("/boards");
  await expect(page.getByRole("button", { name: "New board" })).toBeEnabled();
  await expect(page.getByRole("link", { name: /Private notes/ })).not.toBeVisible();
  await page.goto(savedUrl);
  await expect(page.getByText("Sign in to open this account board.")).toBeVisible();
  await expect(page.getByRole("application")).not.toBeVisible();
  await page.goto("/sandbox");
  await boardParts(page, 0);
});
