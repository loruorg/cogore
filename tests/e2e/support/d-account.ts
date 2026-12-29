import { expect, type Page, type Response } from "@playwright/test";
import { openFirstLevel, solveFirstLevel } from "./first-level";

/** Pass the first level as the current player. The report shows the pass. */
export async function winFirstLevel(page: Page) {
  await openFirstLevel(page);
  return solveFirstLevel(page);
}

/**
 * Open the first level again. The saved board loads and the live check shows every
 * goal as passed, so the earlier win is still on this device.
 */
export async function expectSavedFirstLevelPass(page: Page) {
  await openFirstLevel(page);
  const goals = page.locator(".goals li");
  await expect(goals).toHaveCount(3);
  for (const goal of await goals.all())
    await expect(goal).toHaveAttribute("data-state", "pass", { timeout: 15_000 });
}

/** The level references in the signed-in account's synced progress. */
export async function accountProgress(page: Page) {
  const response = await page.context().request.get("http://localhost:8081/v1/me/progress");
  expect(response.status()).toBe(200);
  const progress = (await response.json()) as { entries: Array<{ levelRef: string }> };
  return progress.entries;
}

/**
 * The idempotency key of the upload for the newest scored run of a level. Each Run
 * uploads, so a test can see more than one upload. The newest local attempt is the
 * run of the current board.
 */
export async function newestRunKey(page: Page, levelRef: string) {
  return page.evaluate(
    (levelRef) =>
      new Promise<string | null>((resolve, reject) => {
        const open = indexedDB.open("cogore-local");
        open.onerror = () => reject(open.error);
        open.onsuccess = () => {
          const db = open.result;
          const tx = db.transaction(["localAttempts", "uploadReceipts"]);
          let newest: { attempt: string; at: string } | null = null;
          let key: string | null = null;
          tx.objectStore("localAttempts").openCursor().onsuccess = (event) => {
            const cursor = (event.target as IDBRequest<IDBCursorWithValue | null>).result;
            if (cursor) {
              const value = cursor.value as { levelRef: string; createdAt: string };
              if (value.levelRef === levelRef && (!newest || value.createdAt > newest.at))
                newest = { attempt: String(cursor.key), at: value.createdAt };
              cursor.continue();
              return;
            }
            const attempt = (newest as { attempt: string } | null)?.attempt;
            if (!attempt) return;
            tx.objectStore("uploadReceipts").openCursor().onsuccess = (next) => {
              const receipt = (next.target as IDBRequest<IDBCursorWithValue | null>).result;
              if (!receipt) return;
              if (String(receipt.key).endsWith(`:${attempt}`)) key = String(receipt.value);
              else receipt.continue();
            };
          };
          tx.oncomplete = () => {
            db.close();
            resolve(key);
          };
          tx.onerror = () => reject(tx.error);
        };
      }),
    levelRef,
  );
}

/**
 * Do the edits and the scored run in `action`, then return the upload of the newest
 * run of the level. A passing edit on a build level can upload a run before the
 * scored run, and a scored run of a board that already ran uploads nothing new.
 */
export async function newestRunUpload(page: Page, levelRef: string, action: () => Promise<void>) {
  const uploads = new Map<string, Response>();
  const listen = (response: Response) => {
    const request = response.request();
    if (
      response.url().endsWith("/v1/runs") &&
      request.method() === "POST" &&
      request.postDataJSON()?.levelRef === levelRef
    )
      uploads.set(request.headers()["idempotency-key"] ?? "", response);
  };
  page.on("response", listen);
  try {
    await action();
    // The level controls stay busy until the run is saved and queued for upload.
    // The toolbar Hint and the open hint panel can both show a Hint button.
    await expect(
      page.locator(".game").getByRole("button", { name: "Hint", exact: true }).first(),
    ).toBeEnabled();
    let key: string | null = null;
    await expect.poll(async () => (key = await newestRunKey(page, levelRef))).not.toBeNull();
    await expect.poll(() => uploads.has(key ?? ""), { timeout: 30_000 }).toBe(true);
    return uploads.get(key ?? "") as Response;
  } finally {
    page.off("response", listen);
  }
}
