import { expect, type Page, test } from "@playwright/test";
import { cachedIdUpdate } from "../../packages/board/src/doc/cached-ids.fixture";

async function storedUpdates(page: Page, name: string) {
  return page.evaluate(async (name) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(name);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      return await new Promise<Array<{ key: IDBValidKey; bytes: number[] }>>((resolve, reject) => {
        const transaction = db.transaction("updates", "readonly");
        const store = transaction.objectStore("updates");
        const keys = store.getAllKeys();
        const values = store.getAll();
        transaction.oncomplete = () =>
          resolve(
            keys.result.map((key, index) => ({
              key,
              bytes: Array.from(values.result[index] as Uint8Array),
            })),
          );
        transaction.onabort = () => reject(transaction.error);
      });
    } finally {
      db.close();
    }
  }, name);
}

async function rejectCachedId(page: Page, kind: "node" | "collision") {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/boards");
  await expect(page.getByRole("button", { name: "New board" })).toBeVisible();
  const id = "CacheBad0001";
  const name = `cogore:board:${id}`;
  await page.evaluate(
    async ({ id, name, update }) => {
      const open = (name: string, create = false) =>
        new Promise<IDBDatabase>((resolve, reject) => {
          const request = indexedDB.open(name);
          request.onupgradeneeded = () => {
            if (create) {
              request.result.createObjectStore("updates", { autoIncrement: true });
              request.result.createObjectStore("custom");
            }
          };
          request.onsuccess = () => resolve(request.result);
          request.onerror = () => reject(request.error);
        });
      const local = await open("cogore-local");
      await new Promise<void>((resolve, reject) => {
        const transaction = local.transaction("boards", "readwrite");
        transaction.objectStore("boards").put({
          id,
          storageId: id,
          title: "Cached board",
          ownerId: null,
          updatedAt: new Date().toISOString(),
        });
        transaction.oncomplete = () => resolve();
        transaction.onabort = () => reject(transaction.error);
      });
      local.close();
      const board = await open(name, true);
      await new Promise<void>((resolve, reject) => {
        const transaction = board.transaction("updates", "readwrite");
        transaction.objectStore("updates").add(new Uint8Array(update));
        transaction.oncomplete = () => resolve();
        transaction.onabort = () => reject(transaction.error);
      });
      board.close();
    },
    { id, name, update: cachedIdUpdate(kind) },
  );
  const before = await storedUpdates(page, name);
  expect(before).toHaveLength(1);
  await page.goto(`/sandbox#${id}`);
  await expect(page.getByText("This saved board has invalid IDs and cannot open.")).toBeVisible();
  await expect(page.getByRole("application")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "My boards" })).toBeVisible();
  expect(await storedUpdates(page, name)).toEqual(before);
  await page.reload();
  await expect(page.getByText("This saved board has invalid IDs and cannot open.")).toBeVisible();
  expect(await storedUpdates(page, name)).toEqual(before);
  expect(errors).toEqual([]);
}

test("an invalid cached node is rejected without changing stored bytes", async ({ page }) => {
  await rejectCachedId(page, "node");
});

test("an invalid cached collision is rejected without changing stored bytes", async ({ page }) => {
  await rejectCachedId(page, "collision");
});
