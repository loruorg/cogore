import { expect, type Page, test } from "@playwright/test";

// The API is mocked, so this spec checks only the browser side of the privacy rules:
// the one age question at sign-up, private defaults, the GPC line and the delete steps.
// WebKit cannot route the requests of a page that the service worker controls, and the
// worker can take control during sign-in. The mock must see every API request.
test.use({ serviceWorkers: "block" });
const prefs = {
  theme: "oxblood",
  followOsTheme: true,
  reducedMotion: false,
  vibration: true,
  sound: false,
  boardLabelSizePx: 14,
  routing: "trace",
  keyBindings: {},
  dailyReminder: false,
  webPush: false,
  duelMatchmaking: true,
  timezone: null,
};
const user = {
  id: "0199d000-0000-7000-8000-000000000001",
  handle: "trace-4821",
  displayName: "trace-4821",
  locale: "en",
  country: null,
  avatarUrl: null,
  role: "player",
  rev: "a",
  xp: 0,
  publicProfile: false,
  showOnLeaderboards: false,
  prefs,
  email: "new-player@example.test",
  emailVerified: true,
  mfaEnabled: false,
  hasPasskeys: false,
  createdAt: "2026-10-11T00:00:00Z",
  deletionScheduledAt: null,
  recovery: null,
};

async function mockApi(page: Page, verify: (body: Record<string, unknown>) => number) {
  let signedIn = false;
  await page.route(/\/v1\//, async (route) => {
    const request = route.request();
    const origin = (await request.headerValue("origin")) ?? "*";
    const headers = {
      "access-control-allow-origin": origin,
      "access-control-allow-credentials": "true",
      "access-control-allow-headers": "content-type,x-cogore-csrf",
      "access-control-allow-methods": "GET,POST,PATCH,DELETE",
    };
    if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers });
    const path = new URL(request.url()).pathname;
    const json = (status: number, body: unknown) =>
      route.fulfill({ status, headers, contentType: "application/json", json: body });
    if (path === "/v1/me" && request.method() === "GET")
      return signedIn ? json(200, user) : json(401, { code: "auth.required", status: 401 });
    if (path === "/v1/auth/email/start") return json(202, {});
    if (path === "/v1/auth/email/verify") {
      const status = verify(request.postDataJSON());
      if (status === 409)
        return json(409, { code: "auth.age_required", status: 409, title: "Age" });
      signedIn = true;
      return json(200, { needs2fa: false, pendingToken: null, user });
    }
    if (path === "/v1/me/friend-requests") return json(200, { incoming: [], outgoing: [] });
    if (path === "/v1/me/notice-settings")
      return json(200, {
        items: ["dailyReminder", "friendRecordNotices", "friendDigest"].map((purpose) => ({
          purpose,
          enabled: false,
          generation: "0",
          idlePaused: false,
        })),
      });
    return json(200, { items: [], nextCursor: null });
  });
}

test("a new account answers the age question once and starts private", async ({ page }) => {
  const answers: unknown[] = [];
  await mockApi(page, (body) => {
    answers.push(body.ageConfirmed);
    return body.ageConfirmed === true ? 200 : 409;
  });
  await page.goto("/settings");
  await page.getByRole("button", { name: "Sign in", exact: true }).first().click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await sheet.getByRole("textbox", { name: "Email", exact: true }).fill("new-player@example.test");
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill("123456");
  const age = page.getByRole("dialog", { name: "One question first", exact: true });
  await expect(age).toBeVisible();
  const create = age.getByRole("button", { name: "Create account", exact: true });
  await expect(create).toBeDisabled();
  await age.getByRole("checkbox", { name: "I am 16 or older.", exact: true }).check();
  await create.click();
  await expect(age).not.toBeVisible();
  expect(answers).toEqual([undefined, true]);
  const privacy = page.locator("#privacy");
  await expect(privacy.getByRole("checkbox", { name: "Public profile" })).not.toBeChecked();
  await expect(privacy.getByRole("checkbox", { name: "Show me on ranks" })).not.toBeChecked();
  await expect(privacy.getByTestId("gpc-line")).toHaveCount(0);
  await expect(privacy.getByRole("link", { name: "Privacy policy" })).toHaveAttribute(
    "href",
    "/privacy",
  );
});

test("Global Privacy Control shows one line and deletion needs a confirm and a proof", async ({
  page,
}) => {
  await page.addInitScript(() =>
    Object.defineProperty(Navigator.prototype, "globalPrivacyControl", { get: () => true }),
  );
  await mockApi(page, () => 200);
  await page.goto("/settings");
  await page.getByRole("button", { name: "Sign in", exact: true }).first().click();
  const sheet = page.getByRole("dialog", { name: "Sign in", exact: true });
  await sheet.getByRole("textbox", { name: "Email", exact: true }).fill("new-player@example.test");
  await sheet.getByRole("button", { name: "Send code", exact: true }).click();
  await sheet.getByRole("textbox", { name: "Six-digit code" }).fill("123456");
  const privacy = page.locator("#privacy");
  await expect(privacy.getByTestId("gpc-line")).toHaveText(
    "Your browser sends Global Privacy Control. Cogore does not sell or share data.",
  );
  await privacy.getByRole("button", { name: "Delete account", exact: true }).click();
  const confirm = privacy.getByRole("group", { name: /Delete your account\?/ });
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Keep account", exact: true }).click();
  await expect(confirm).toHaveCount(0);
  await privacy.getByRole("button", { name: "Delete account", exact: true }).click();
  await privacy.getByRole("button", { name: "Yes, delete", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Delete account", exact: true })).toBeVisible();
});
