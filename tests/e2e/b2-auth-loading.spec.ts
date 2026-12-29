import { expect, type Page, test } from "@playwright/test";
import type { components } from "../../packages/api-client/src/generated";

// These tests control transport failures and account replies. The existing auth,
// return, and tab tests cover real API verification and saved-progress choices.
// With accounts on, sign-in lives in Settings. A 2FA return also opens there.
test.use({ serviceWorkers: "block" });
const sheetModule = /\/_astro\/AuthSheet\.[^/]+\.js(?:\?.*)?$/;
const user: components["schemas"]["User"] = {
  id: "8a4ecdaa-f60c-4aa1-9bc9-2d1577472081",
  handle: "lazy-auth-check",
  displayName: "Local auth check",
  createdAt: "2026-01-01T00:00:00Z",
  email: "lazy-auth@example.test",
  emailVerified: true,
  hasPasskeys: false,
  locale: "en",
  mfaEnabled: true,
  publicProfile: false,
  showOnLeaderboards: false,
  role: "player",
  rev: "1",
  xp: 0,
  prefs: {
    theme: "oxblood",
    followOsTheme: true,
    reducedMotion: false,
    sound: false,
    boardLabelSizePx: 14,
    routing: "trace",
    keyBindings: {},
    dailyReminder: false,
    webPush: false,
    duelMatchmaking: true,
  },
};

async function guest(page: Page) {
  await page.route("**/v1/me", (route) =>
    route.fulfill({ status: 401, json: { detail: "No local test session." } }),
  );
}

async function settings(page: Page) {
  await page.goto("/settings");
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeEnabled();
}
const twoFactorReturn = "/settings#signin=2fa&pending=local-return-token&keep=1";

function moduleRequests(page: Page) {
  let count = 0;
  page.on("request", (request) => {
    if (sheetModule.test(request.url())) count++;
  });
  return () => count;
}

async function delayedSheet(page: Page) {
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route(sheetModule, async (route) => {
    await gate;
    await route.continue();
  });
  return release;
}

test("Settings loads the sign-in module only after Sign in and reuses it on reopen", async ({
  page,
}) => {
  await guest(page);
  const requests = moduleRequests(page);
  await settings(page);
  expect(requests()).toBe(0);
  const trigger = page.getByRole("button", { name: "Sign in", exact: true });
  await trigger.click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeVisible();
  expect(requests()).toBe(1);
  // A native modal dialog keeps keys and focus out of the page behind it.
  expect(
    await sheet.evaluate((element) => ({
      tag: element.tagName,
      role: element.getAttribute("role"),
      modal: element.matches(":modal"),
    })),
  ).toEqual({ tag: "DIALOG", role: null, modal: true });
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await trigger.click();
  await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeVisible();
  expect(requests()).toBe(1);
  await sheet.getByRole("button", { name: "Close", exact: true }).click();
  await expect(trigger).toBeFocused();
});

async function closeDuringLoad(page: Page, action: "Close" | "Escape") {
  await guest(page);
  const release = await delayedSheet(page);
  const requests = moduleRequests(page);
  try {
    await settings(page);
    const trigger = page.getByRole("button", { name: "Sign in", exact: true });
    await trigger.click();
    const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
    await expect(sheet.getByRole("status")).toHaveText("Opening sign-in…");
    // The page controls loader has its own earlier loading dialog. This test
    // cancels the later AuthSheet request after that request has started.
    await expect.poll(requests).toBe(1);
    if (action === "Escape") await page.keyboard.press("Escape");
    else await sheet.getByRole("button", { name: "Close", exact: true }).click();
    await expect(sheet).toHaveCount(0);
    await expect(trigger).toBeFocused();
    const loaded = page.waitForEvent("requestfinished", (request) =>
      sheetModule.test(request.url()),
    );
    release();
    await loaded;
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => {
            requestAnimationFrame(() => resolve());
          }),
        ),
    );
    await expect(sheet).toHaveCount(0);
    await expect(trigger).toBeFocused();
    await trigger.click();
    await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeVisible();
  } finally {
    release();
  }
}

test("Escape closes a pending sign-in load and its late result cannot reopen it", async ({
  page,
}) => {
  await closeDuringLoad(page, "Escape");
});

test("Close cancels a pending sign-in load and keeps focus on its trigger", async ({ page }) => {
  await closeDuringLoad(page, "Close");
});

test("a failed sign-in module load shows a recoverable error and can close", async ({ page }) => {
  await guest(page);
  const requests = moduleRequests(page);
  let fail = true;
  await page.route(sheetModule, (route) => (fail ? route.abort("failed") : route.continue()));
  await settings(page);
  const trigger = page.getByRole("button", { name: "Sign in", exact: true });
  await trigger.click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await expect(sheet.getByRole("alert")).toContainText("Sign-in could not open.");
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await trigger.click();
  await expect(sheet.getByRole("alert")).toContainText("Sign-in could not open.");
  const beforeReload = requests();
  fail = false;
  const navigated = page.waitForEvent("domcontentloaded");
  await sheet.getByRole("button", { name: "Reload", exact: true }).click();
  await navigated;
  await trigger.click();
  await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeVisible();
  expect(requests()).toBe(beforeReload + 1);
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(trigger).toBeFocused();
});

test("reloading a failed 2FA module load preserves its return token and other fragment fields", async ({
  page,
}) => {
  await guest(page);
  const requests = moduleRequests(page);
  let fail = true;
  await page.route(sheetModule, (route) => (fail ? route.abort("failed") : route.continue()));
  let verification: unknown;
  await page.route("**/v1/auth/2fa/verify", async (route) => {
    verification = route.request().postDataJSON();
    await route.fulfill({ status: 400, json: { detail: "The local test code is invalid." } });
  });
  await page.goto(twoFactorReturn);
  const sheet = page.getByRole("dialog", { name: "Verify sign-in", exact: true });
  await expect(sheet.getByRole("alert")).toContainText("Sign-in could not open.");
  await expect(page).toHaveURL(/\/settings#keep=1$/);
  const beforeReload = requests();
  fail = false;
  const navigated = page.waitForEvent("domcontentloaded");
  await sheet.getByRole("button", { name: "Reload", exact: true }).click();
  await navigated;
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill("123456");
  expect(requests()).toBe(beforeReload + 1);
  await expect(sheet.getByRole("alert")).toHaveText("The local test code is invalid.");
  expect(verification).toEqual({
    pendingToken: "local-return-token",
    method: "totp",
    code: "123456",
  });
  await expect(page).toHaveURL(/\/settings#keep=1$/);
});

test("a 2FA return loads on demand and keeps its recovery token through sign-in completion", async ({
  page,
}) => {
  let signedIn = false;
  await page.route("**/v1/me", (route) =>
    signedIn
      ? route.fulfill({ json: user })
      : route.fulfill({ status: 401, json: { detail: "No local test session." } }),
  );
  let verification: unknown;
  await page.route("**/v1/auth/2fa/verify", async (route) => {
    verification = route.request().postDataJSON();
    signedIn = true;
    await route.fulfill({ json: { needs2fa: false, user } });
  });
  const release = await delayedSheet(page);
  try {
    // A held dynamic module can keep Firefox's load event pending.
    await page.goto(twoFactorReturn, { waitUntil: "domcontentloaded" });
    const sheet = page.getByRole("dialog", { name: "Verify sign-in", exact: true });
    await expect(sheet.getByRole("status")).toHaveText("Opening sign-in…");
    await expect(page).toHaveURL(/\/settings#keep=1$/);
    release();
    await expect(sheet.getByRole("textbox", { name: "Six-digit code" })).toBeVisible();
    await sheet.getByRole("button", { name: "Use recovery code", exact: true }).click();
    await sheet.getByRole("textbox", { name: "Recovery code", exact: true }).fill("recovery-code");
    await sheet.getByRole("button", { name: "Verify", exact: true }).click();
    await expect(sheet).toHaveCount(0);
    expect(verification).toEqual({
      pendingToken: "local-return-token",
      method: "recovery",
      code: "recovery-code",
    });
    const account = page.locator("#account");
    await expect(account).toContainText(`Signed in as ${user.handle}`);
    // Focus must not fall back to the page body when the sheet closes.
    await expect
      .poll(() => page.evaluate(() => Boolean(document.activeElement?.closest("#account"))))
      .toBe(true);
  } finally {
    release();
  }
});

test("account recovery stays available without loading the sign-in module", async ({ page }) => {
  let recovery = true;
  await page.route("**/v1/me", (route) =>
    route.fulfill({
      json: {
        ...user,
        recovery: recovery
          ? {
              eligibleAt: "2026-10-10T09:00:00Z",
              expiresAt: "2026-10-17T09:00:00Z",
            }
          : null,
      },
    }),
  );
  await page.route("**/v1/me/recovery/cancel", async (route) => {
    recovery = false;
    await route.fulfill({ status: 204 });
  });
  // This browser signed in before: the local marker lets the app ask /v1/me (LAND-08).
  await page.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), user.id);
  const requests = moduleRequests(page);
  await page.goto("/settings");
  const notice = page.getByRole("complementary", { name: "Account recovery notice" });
  await expect(notice).toBeVisible();
  expect(requests()).toBe(0);
  await page.getByRole("button", { name: "Cancel recovery", exact: true }).click();
  await expect(notice).toHaveCount(0);
  expect(requests()).toBe(0);
});

test("closing a failed 2FA check returns focus to Finish sign-in", async ({ page }) => {
  await guest(page);
  await page.route("**/v1/auth/2fa/verify", (route) =>
    route.fulfill({ status: 400, json: { detail: "The local test code is invalid." } }),
  );
  await page.goto("/settings#signin=2fa&pending=local-return-token");
  const sheet = page.getByRole("dialog", { name: "Verify sign-in", exact: true });
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill("123456");
  await expect(sheet.getByRole("alert")).toHaveText("The local test code is invalid.");
  await sheet.getByRole("button", { name: "Close", exact: true }).click();
  await expect(sheet).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Finish sign-in", exact: true })).toBeFocused();
});

test("an unfinished sign-in keeps its explicit completion action without loading the sheet", async ({
  page,
}) => {
  await guest(page);
  const requests = moduleRequests(page);
  await settings(page);
  await page.evaluate(
    () =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open("cogore-local");
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result;
          const transaction = db.transaction("boardState", "readwrite");
          transaction
            .objectStore("boardState")
            .put("local-pending-completion", "signin-completion");
          transaction.oncomplete = () => {
            db.close();
            document.dispatchEvent(new CustomEvent("cogore:signin-completion"));
            resolve();
          };
          transaction.onerror = () => reject(transaction.error);
        };
      }),
  );
  await expect(page.getByRole("button", { name: "Finish sign-in", exact: true })).toBeVisible();
  expect(requests()).toBe(0);
});
