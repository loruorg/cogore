import { randomUUID } from "node:crypto";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { enterCode, startEmail } from "./support/auth";
import { addBoardPart, boardMenu, boardParts, renameBoard } from "./support/boards";

test.use({ serviceWorkers: "block" });
// With service workers blocked, offline play cannot start and the page shows its service
// notice. On phones that notice covers board controls: close it when it is in the way.
async function closeServiceNotice(page: Page) {
  await page.addLocatorHandler(page.locator("[data-service-notice]:not([hidden])"), (notice) =>
    notice.getByRole("button", { name: "Close notice", exact: true }).click(),
  );
}
test.beforeEach(async ({ page }) => closeServiceNotice(page));
const api = "http://localhost:8081";
const apiPath = `${api}/**`;

async function signIn(page: Page, email = `closed-${randomUUID()}@example.test`) {
  await page.goto("/settings");
  const start = await startEmail(page, email);
  await enterCode(page, start.code);
  await expect(start.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  return email;
}
async function signOut(page: Page) {
  await page.goto("/settings");
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
}
async function claimGuest(page: Page, title: string) {
  await page.goto("/sandbox");
  await renameBoard(page, title);
  await addBoardPart(page, "API server");
  const email = await signIn(page);
  await page.goto("/sandbox");
  await (await boardMenu(page)).getByRole("button", { name: "Save to account" }).click();
  await expect(page).toHaveURL(/\/sandbox\/?#[A-Za-z0-9]{12}$/);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Connected.");
  const url = page.url();
  return { id: new URL(url).hash.slice(1), url, email };
}
async function localBoard(page: Page, id: string) {
  return page.evaluate(
    (id) =>
      new Promise<{ ownerId: string; pendingSync?: boolean; title: string } | null>(
        (resolve, reject) => {
          const open = indexedDB.open("cogore-local");
          open.onerror = () => reject(open.error);
          open.onsuccess = () => {
            const db = open.result;
            const read = db.transaction("boards").objectStore("boards").get(id);
            read.onsuccess = () => {
              resolve(read.result ?? null);
              db.close();
            };
            read.onerror = () => {
              reject(read.error);
              db.close();
            };
          };
        },
      ),
    id,
  );
}
async function serverTitle(context: BrowserContext, id: string) {
  const response = await context.request.get(`${api}/v1/boards`);
  expect(response.ok()).toBe(true);
  const list = (await response.json()) as { items: Array<{ id: string; title: string }> };
  return list.items.find((board) => board.id === id)?.title ?? null;
}
async function closeOffline(page: Page, context: BrowserContext, id: string, title: string) {
  // Stop real API traffic and the document socket. Static navigation remains available.
  await context.route(apiPath, (route) => route.abort("connectionrefused"));
  await page.evaluate(() => window.dispatchEvent(new Event("offline")));
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Offline.");
  if (await page.getByRole("button", { name: "Close panel" }).isVisible())
    await page.getByRole("button", { name: "Close panel" }).click();
  await renameBoard(page, title);
  await addBoardPart(page, "Redis cache");
  await boardParts(page, 2);
  await expect.poll(async () => (await localBoard(page, id))?.pendingSync).toBe(true);
  // Do not press Save. Closing the editor must retain its last Yjs updates.
  await page.getByRole("link", { name: "My boards" }).click();
  await expect(page).toHaveURL(/\/boards\/?$/);
  await expect(page.getByRole("link", { name: new RegExp(title) })).toBeVisible();
}

test("closed account boards upload from the list, retain a failed token request, and retry", async ({
  page,
  context,
  browser,
}) => {
  test.setTimeout(120_000);
  const original = `Before close ${randomUUID().slice(0, 8)}`;
  const changed = `Offline close ${randomUUID().slice(0, 8)}`;
  const board = await claimGuest(page, original);
  const peerContext = await browser.newContext({
    storageState: await context.storageState(),
    serviceWorkers: "block",
  });
  try {
    await closeOffline(page, context, board.id, changed);
    expect(await serverTitle(peerContext, board.id)).toBe(original);
    await context.unroute(apiPath);
    const tokenPath = `${api}/v1/boards/${board.id}/token`;
    let failed = 0;
    await context.route(
      tokenPath,
      async (route) => {
        const response = await route.fetch();
        expect(response.status()).toBe(200);
        failed++;
        await route.abort("connectionreset");
      },
      { times: 1 },
    );
    await page.evaluate(() => window.dispatchEvent(new Event("online")));
    await expect.poll(() => failed).toBe(1);
    await expect(page.getByRole("status", { name: "Saved board sync" })).toContainText(
      "Some changes are saved on this device.",
    );
    expect((await localBoard(page, board.id))?.pendingSync).toBe(true);
    expect(await serverTitle(peerContext, board.id)).toBe(original);
    await page.reload();
    await expect.poll(async () => (await localBoard(page, board.id))?.pendingSync).toBe(false);
    await expect.poll(() => serverTitle(peerContext, board.id)).toBe(changed);
    await expect(page).toHaveURL(/\/boards\/?$/);
    const peer = await peerContext.newPage();
    await closeServiceNotice(peer);
    await peer.goto(board.url);
    await expect(peer.getByRole("heading", { name: changed, exact: true })).toBeVisible();
    await boardParts(peer, 2);
    await page.reload();
    await expect(page.getByRole("link", { name: new RegExp(changed) })).toBeVisible();
    expect((await localBoard(page, board.id))?.pendingSync).toBe(false);
  } finally {
    await peerContext.close();
  }
});

test("a deleted account board cannot return from a closed offline document", async ({
  page,
  context,
  browser,
}) => {
  test.setTimeout(120_000);
  const original = `Delete close ${randomUUID().slice(0, 8)}`;
  const changed = `Deleted offline ${randomUUID().slice(0, 8)}`;
  const board = await claimGuest(page, original);
  const peerContext = await browser.newContext({
    storageState: await context.storageState(),
    serviceWorkers: "block",
  });
  try {
    await closeOffline(page, context, board.id, changed);
    const peer = await peerContext.newPage();
    await closeServiceNotice(peer);
    await peer.goto("/boards");
    await peer.getByRole("button", { name: `Delete ${original}`, exact: true }).click();
    await peer.getByRole("button", { name: "Delete board", exact: true }).click();
    await expect.poll(() => serverTitle(peerContext, board.id)).toBeNull();
    const uploads: string[] = [];
    context.on("request", (request) => {
      if (request.method() === "POST" && /\/v1\/boards(?:\/[^/]+\/claim)?$/.test(request.url()))
        uploads.push(request.url());
    });
    await context.unroute(apiPath);
    await page.evaluate(() => window.dispatchEvent(new Event("online")));
    await expect(page.getByRole("link", { name: new RegExp(changed) })).not.toBeVisible();
    await expect.poll(() => localBoard(page, board.id)).toBeNull();
    await page.reload();
    await expect(page.getByRole("button", { name: "New board" })).toBeEnabled();
    await expect(page.getByRole("link", { name: new RegExp(changed) })).not.toBeVisible();
    expect(await serverTitle(peerContext, board.id)).toBeNull();
    expect(uploads).toEqual([]);
  } finally {
    await peerContext.close();
  }
});

test("another account cannot upload the first account's closed pending board", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  const board = await claimGuest(page, `First account ${randomUUID().slice(0, 8)}`);
  const changed = `Owner pending ${randomUUID().slice(0, 8)}`;
  await closeOffline(page, context, board.id, changed);
  const owner = (await localBoard(page, board.id))?.ownerId;
  expect(owner).toBeTruthy();
  // Keep this token unavailable while the first account signs out.
  const tokenPath = `${api}/v1/boards/${board.id}/token`;
  await context.route(tokenPath, (route) => route.abort("connectionrefused"));
  await context.unroute(apiPath);
  await signOut(page);
  await signIn(page);
  await context.unroute(tokenPath);
  const foreignRequests: string[] = [];
  context.on("request", (request) => {
    if (request.url() === tokenPath || request.url().endsWith(`/v1/boards/${board.id}/claim`))
      foreignRequests.push(request.url());
  });
  await page.goto("/boards");
  await expect(page.getByRole("button", { name: "New board" })).toBeEnabled();
  await expect(page.getByRole("link", { name: new RegExp(changed) })).not.toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("online")));
  await page.reload();
  await expect(page.getByRole("button", { name: "New board" })).toBeEnabled();
  expect(foreignRequests).toEqual([]);
  expect(await localBoard(page, board.id)).toEqual(
    expect.objectContaining({ ownerId: owner, title: changed, pendingSync: true }),
  );
  await signOut(page);
  await signIn(page, board.email);
  await page.goto("/boards");
  await expect.poll(async () => (await localBoard(page, board.id))?.pendingSync).toBe(false);
  await expect.poll(() => serverTitle(context, board.id)).toBe(changed);
  await expect(page).toHaveURL(/\/boards\/?$/);
});

test("an open offline editor blocks list sync until another route starts after it closes", async ({
  page,
  context,
  browser,
}) => {
  test.setTimeout(120_000);
  const original = `Open editor ${randomUUID().slice(0, 8)}`;
  const changed = `Locked edits ${randomUUID().slice(0, 8)}`;
  const board = await claimGuest(page, original);
  await context.route(apiPath, (route) => route.abort("connectionrefused"));
  await page.evaluate(() => window.dispatchEvent(new Event("offline")));
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Offline.");
  if (await page.getByRole("button", { name: "Close panel" }).isVisible())
    await page.getByRole("button", { name: "Close panel" }).click();
  await renameBoard(page, changed);
  await addBoardPart(page, "Redis cache");
  await boardParts(page, 2);
  await expect.poll(async () => (await localBoard(page, board.id))?.pendingSync).toBe(true);
  const list = await context.newPage();
  await closeServiceNotice(list);
  await list.goto(new URL("/boards", board.url).toString());
  await expect(list.getByRole("link", { name: new RegExp(changed) })).toBeVisible();
  await context.unroute(apiPath);
  const refreshed = list.waitForResponse(
    (response) => response.url() === `${api}/v1/boards` && response.status() === 200,
  );
  // Only the list gets this event. The editor keeps its offline socket and shared lock.
  await list.evaluate(() => window.dispatchEvent(new Event("online")));
  await refreshed;
  expect((await localBoard(list, board.id))?.pendingSync).toBe(true);
  expect(await serverTitle(context, board.id)).toBe(original);
  await expect(page.getByRole("status", { name: "Board sync" })).toContainText("Offline.");
  await page.close();
  await list.goto(new URL("/map", board.url).toString());
  await expect.poll(async () => (await localBoard(list, board.id))?.pendingSync).toBe(false);
  await expect.poll(() => serverTitle(context, board.id)).toBe(changed);
  await expect(list).toHaveURL(/\/map\/?$/);
  // A separate context has no cached document. It reads the already uploaded board.
  const peerContext = await browser.newContext({
    storageState: await context.storageState(),
    serviceWorkers: "block",
  });
  try {
    const peer = await peerContext.newPage();
    await closeServiceNotice(peer);
    await peer.goto(board.url);
    await expect(peer.getByRole("heading", { name: changed, exact: true })).toBeVisible();
    await boardParts(peer, 2);
    await expect(list).toHaveURL(/\/map\/?$/);
    expect((await localBoard(list, board.id))?.pendingSync).toBe(false);
  } finally {
    await peerContext.close();
  }
});
