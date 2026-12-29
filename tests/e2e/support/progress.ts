import type { Page } from "@playwright/test";
export async function localAttempts(page: Page, level = "signal-01") {
  return page.evaluate(
    (level) =>
      new Promise<number>((resolve, reject) => {
        const open = indexedDB.open("cogore-local");
        open.onerror = () => reject(open.error);
        open.onsuccess = () => {
          const db = open.result,
            tx = db.transaction("progress"),
            get = tx.objectStore("progress").get(level);
          get.onsuccess = () => resolve(get.result?.attempts ?? 0);
          get.onerror = () => reject(get.error);
          tx.oncomplete = () => db.close();
        };
      }),
    level,
  );
}
