import { expect, type Page, test } from "@playwright/test";
import type { StorageCase } from "./fixtures/work-queue-storage/main";
import { workQueueStorageOrigin } from "./support/work-queue-storage";

declare global {
  interface Window {
    challengeStorageFixture: { run(name: StorageCase): Promise<StorageCase> };
  }
}

// These tests prove browser IndexedDB behavior. They do not prove native results or account HTTP flows.
test.describe.configure({ mode: "default" });
let origin: Awaited<ReturnType<typeof workQueueStorageOrigin>>;
test.beforeAll(async () => {
  test.setTimeout(120_000);
  origin = await workQueueStorageOrigin();
});
test.afterAll(async () => {
  await origin?.close();
});

function storageCase(name: StorageCase) {
  return async ({ page }: { page: Page }) => {
    const errors: string[] = [];
    const apiRequests: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("request", (request) => {
      if (new URL(request.url()).pathname.startsWith("/v1/")) apiRequests.push(request.url());
    });
    await page.goto(origin.url);
    await expect.poll(() => page.evaluate(() => !!window.challengeStorageFixture)).toBe(true);
    expect(await page.evaluate((name) => window.challengeStorageFixture.run(name), name)).toBe(
      name,
    );
    expect(errors).toEqual([]);
    expect(apiRequests).toEqual([]);
  };
}

test("draft copy preserves the full board file and hint tier", storageCase("draftFullFile"));
test("concurrent draft opens call the seed callback once", storageCase("draftSeedOnce"));
test("an existing account draft does not read the guest source", storageCase("draftExisting"));
test("a partial account draft cannot be filled from a guest source", storageCase("draftPartial"));
test(
  "failed draft callbacks and imports release storage for a valid retry",
  storageCase("draftFailureCleanup"),
);
test("v1 upgrade preserves guest data", storageCase("upgrade"));
test("save failure rolls back all requests and the active pointer", storageCase("saveAbort"));
test("later writes preserve the exact request and guest origin", storageCase("immutableRequest"));
test(
  "a stale write and another owner cannot change the active attempt",
  storageCase("fenceAndOwner"),
);
test("receipt failure rolls back the receipt and keeps the request", storageCase("acceptAbort"));
test("status failure rolls back earlier status writes", storageCase("rejectAbort"));
test(
  "an older restore keeps the accepted receipt suffix and guest origin",
  storageCase("receiptSuffix"),
);
test("an old receipt cannot change the new active attempt", storageCase("oldReceipt"));
test(
  "an old v2 attempt accepts a receipt and stores an explicit false history marker",
  storageCase("legacyHistory"),
);
test(
  "history survives reopen, receipt writes, and receipt merge with no requests left",
  storageCase("persistentHistory"),
);
test(
  "stale history fences and a status write failure leave all stored rows unchanged",
  storageCase("historyAbort"),
);
test(
  "a new attempt starts current and keeps the old history record",
  storageCase("historyNewAttempt"),
);
test(
  "guest draft stage stays fixed across advancement, receipt and restore",
  storageCase("draftStageCapture"),
);
test("old account records keep an absent guest draft stage", storageCase("legacyDraftStage"));
test(
  "invalid guest draft metadata cannot change stored evidence",
  storageCase("invalidDraftStage"),
);
test(
  "native and completed guest attempts have no transferable draft stage",
  storageCase("noGuestDraftStage"),
);
