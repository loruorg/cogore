import { expect, type Locator, type Page, test } from "@playwright/test";

// These fixtures intercept requests that the service worker can otherwise answer.
test.use({ serviceWorkers: "block" });

// GitHub sign-in is optional. The local API has it on. For the "off" cases the real
// answer of GET /v1/auth/methods keeps its status and headers, and only its body says
// that GitHub is off. The API side of "off" is tested in crates/api/tests/auth_http.rs.
async function githubOff(page: Page) {
  const answers: number[] = [];
  await page.route("**/v1/auth/methods", async (route) => {
    const response = await route.fetch();
    answers.push(response.status());
    await route.fulfill({ response, json: { github: false } });
  });
  return answers;
}

async function openSheet(page: Page, isMobile: boolean) {
  await page.setViewportSize(isMobile ? { width: 390, height: 844 } : { width: 1440, height: 900 });
  await page.goto("/settings");
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await expect(sheet).toBeVisible();
  // The options are busy until the API answers.
  await expect(sheet.locator(".auth-signin-options")).toHaveAttribute("aria-busy", "false");
  return sheet;
}

const actions = (sheet: Locator) =>
  sheet.locator("form button, .auth-signin-options button, .auth-signin-options a");

test("the sign-in sheet shows GitHub when the API has it on", async ({ page, isMobile }) => {
  const methods = page.waitForResponse((response) =>
    new URL(response.url()).pathname.endsWith("/v1/auth/methods"),
  );
  const sheet = await openSheet(page, isMobile);
  expect(await (await methods).json()).toEqual({ github: true });
  const github = sheet.getByRole("link", { name: "Continue with GitHub", exact: true });
  await expect(github).toBeVisible();
  expect(new URL((await github.getAttribute("href")) ?? "").pathname).toBe("/v1/auth/github/start");
  await expect(actions(sheet)).toHaveCount(3);
});

test("the sign-in sheet hides GitHub when the API has it off; email and passkey stay", async ({
  page,
  isMobile,
}) => {
  const answers = await githubOff(page);
  const sheet = await openSheet(page, isMobile);
  expect(answers).toEqual([200]);
  await expect(sheet.getByText("GitHub")).toHaveCount(0);
  await expect(sheet.locator('a[href*="/auth/github/"]')).toHaveCount(0);
  await expect(actions(sheet)).toHaveCount(2);
  await expect(sheet.getByRole("textbox", { name: "Email", exact: true })).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Send code", exact: true })).toBeVisible();
  const passkey = sheet.getByRole("button", { name: "Use a passkey", exact: true });
  await expect(passkey).toBeVisible();
  const box = await passkey.boundingBox();
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await passkey.click();
  // The sheet takes the name of its new title.
  await expect(
    page.getByRole("dialog", { name: "Sign in with a passkey", exact: true }),
  ).toBeVisible();
});

test("the GitHub age step works when GitHub is on", async ({ page, isMobile }) => {
  await page.setViewportSize(isMobile ? { width: 390, height: 844 } : { width: 1440, height: 900 });
  await page.goto("/signin/link#age=github");
  await expect(page.getByRole("heading", { name: "One question first" })).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Continue with GitHub", exact: true }),
  ).toBeDisabled();
  await page.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
  const github = page.getByRole("link", { name: "Continue with GitHub", exact: true });
  await expect(github).toBeVisible();
  const href = new URL((await github.getAttribute("href")) ?? "");
  expect(href.pathname).toBe("/v1/auth/github/start");
  expect(href.searchParams.get("age_confirmed")).toBe("true");
});

test("a GitHub age link is not valid when GitHub is off", async ({ page, isMobile }) => {
  const answers = await githubOff(page);
  await page.setViewportSize(isMobile ? { width: 390, height: 844 } : { width: 1440, height: 900 });
  await page.goto("/signin/link#age=github");
  await expect(page.getByRole("alert")).toHaveText("This sign-in link is not valid.");
  const main = page.getByRole("main");
  await expect(main.getByText("GitHub")).toHaveCount(0);
  await expect(main.locator('a[href*="/auth/github/"]')).toHaveCount(0);
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await page.getByRole("button", { name: "Start sign-in again", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await expect(sheet).toBeVisible();
  await expect(sheet.locator(".auth-signin-options")).toHaveAttribute("aria-busy", "false");
  await expect(sheet.getByText("GitHub")).toHaveCount(0);
  await expect(sheet.getByRole("button", { name: "Use a passkey", exact: true })).toBeVisible();
  // The sheet reuses the answer of this page.
  expect(answers).toEqual([200]);
});

// Settings with a mocked signed-in account: the GitHub row follows GET /v1/auth/methods.
async function signedInSettings(page: Page, github: boolean) {
  const user = {
    id: "0199d000-0000-7000-8000-000000000002",
    handle: "trace-1203",
    displayName: "trace-1203",
    locale: "en",
    country: null,
    avatarUrl: null,
    role: "player",
    rev: "a",
    xp: 0,
    publicProfile: false,
    showOnLeaderboards: false,
    prefs: { theme: "oxblood", followOsTheme: true, keyBindings: {}, timezone: null },
    email: "settings-player@example.test",
    emailVerified: true,
    mfaEnabled: false,
    hasPasskeys: false,
    createdAt: "2026-10-11T00:00:00Z",
    deletionScheduledAt: null,
    recovery: null,
  };
  await page.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), user.id);
  await page.route(/\/v1\//, async (route) => {
    const request = route.request();
    const headers = {
      "access-control-allow-origin": (await request.headerValue("origin")) ?? "*",
      "access-control-allow-credentials": "true",
      "access-control-allow-headers": "content-type,x-cogore-csrf",
      "access-control-allow-methods": "GET,POST,PATCH,DELETE",
    };
    if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers });
    const path = new URL(request.url()).pathname;
    const json = (body: unknown) =>
      route.fulfill({ status: 200, headers, contentType: "application/json", json: body });
    if (path === "/v1/me") return json(user);
    if (path === "/v1/auth/methods") return json({ github });
    if (path === "/v1/me/friend-requests") return json({ incoming: [], outgoing: [] });
    return json({ items: [], nextCursor: null });
  });
  await page.goto("/settings");
  const security = page.locator("#security");
  await expect(security.getByRole("heading", { name: "Sign-in and security" })).toBeVisible();
  return security;
}

test("settings offers Connect GitHub only when the API has GitHub on", async ({ page }) => {
  const on = await signedInSettings(page, true);
  await expect(on.getByRole("button", { name: "Connect GitHub", exact: true })).toBeVisible();
  await page.unrouteAll({ behavior: "ignoreErrors" });
  const off = await signedInSettings(page, false);
  await expect(off.getByRole("button", { name: "Change email", exact: true })).toBeVisible();
  await expect(off.getByRole("button", { name: "Connect GitHub", exact: true })).toHaveCount(0);
  await expect(off.getByRole("heading", { name: "GitHub", exact: true })).toHaveCount(0);
});
