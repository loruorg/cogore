import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type Route, test } from "@playwright/test";
import type { components } from "../../packages/api-client/src/generated";
import { houseThemes, themeVariables } from "../../packages/ui/src/themes";

// These cases test browser state and controlled transport failures. The real
// HTTP/native/source/current/seal path has a separate private service suite.
// This transport harness uses the supported no-service-worker browser path.
// PWA behavior is tested by its own suite; a worker must not bypass these routes.
test.use({ serviceWorkers: "block" });
const browserErrors = new WeakMap<Page, string[]>();
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.deleteProperty(Object.getPrototypeOf(navigator), "serviceWorker");
  });
  // LAND-08: the app asks /v1/me only when the signed-in marker exists.
  await page.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), owner.id);
  const errors: string[] = [];
  browserErrors.set(page, errors);
  page.on("pageerror", (error) => errors.push(error.message));
});
test.afterEach(async ({ page }) => {
  expect(browserErrors.get(page)).toEqual([]);
  await expect(page.locator("[data-service-notice]")).toBeHidden();
});
type Types = components["schemas"];
const owner: Types["User"] = {
  id: "018f0000-0000-7000-8000-000000000001",
  handle: "notice-owner",
  displayName: "Notice owner",
  createdAt: "2026-01-01T00:00:00Z",
  email: "notice-owner@example.test",
  emailVerified: true,
  hasPasskeys: false,
  locale: "en",
  mfaEnabled: false,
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
    duelMatchmaking: false,
  },
};
const notice: Types["Notice"] = {
  id: "018f0000-0000-7000-8000-000000000020",
  kind: "friendRecordBeaten",
  createdAt: "2026-10-04T08:00:00Z",
  readAt: null,
  records: [
    {
      peer: {
        userId: "018f0000-0000-7000-8000-000000000002",
        handle: "checked-peer",
        displayName: "Checked peer",
      },
      levelId: "signal-01",
      metrics: ["cost", "p99", "parts"],
    },
  ],
};
type Reply = { status?: number; json?: unknown };
async function fixture(page: Page) {
  const state = {
    user: structuredClone(owner) as Types["User"] | null,
    notices: {
      items: [structuredClone(notice)],
      nextCursor: null,
      pending: false,
    } as Types["NoticePage"],
    settings: [
      { purpose: "dailyReminder", enabled: false, generation: "0", idlePaused: false },
      { purpose: "friendRecordNotices", enabled: false, generation: "0", idlePaused: false },
      { purpose: "friendDigest", enabled: false, generation: "0", idlePaused: false },
    ] as Types["NoticeState"][],
    reads: [] as { path: string; body: string | null; csrf: string | undefined }[],
    enables: [] as { purpose: string; generation: string }[],
    queries: [] as string[],
    patches: [] as Record<string, unknown>[],
    settingsReads: 0,
    settingsRead: undefined as ((route: Route) => Promise<void>) | undefined,
    patch: undefined as ((route: Route) => Promise<void>) | undefined,
    list: undefined as ((route: Route) => Promise<void>) | undefined,
    read: undefined as (() => Promise<Reply>) | undefined,
    enable: undefined as (() => Reply | Promise<Reply>) | undefined,
  };
  await page.route("**/v1/**", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (request.method() === "OPTIONS") return route.fulfill({ status: 204 });
    if (url.pathname === "/v1/me") {
      if (request.method() === "PATCH") {
        const patch = request.postDataJSON() as { prefs?: Record<string, unknown> };
        state.patches.push(patch.prefs ?? {});
        if (state.patch) return state.patch(route);
        for (const [key, value] of Object.entries(patch.prefs ?? {})) {
          const purpose = key === "friendRecordDigest" ? "friendDigest" : key;
          const item = state.settings.find((item) => item.purpose === purpose);
          if (item && value === false) {
            item.enabled = false;
            item.generation = String(Number(item.generation) + 1);
          }
        }
      }
      return route.fulfill({
        status: state.user ? 200 : 401,
        json: state.user ?? { detail: "No test session." },
      });
    }
    if (url.pathname === "/v1/auth/logout") {
      state.user = null;
      return route.fulfill({ status: 204 });
    }
    if (url.pathname === "/v1/me/notice-settings") {
      state.settingsReads++;
      if (state.settingsRead) return state.settingsRead(route);
      return route.fulfill({ json: { items: state.settings } });
    }
    if (url.pathname === "/v1/me/notices") {
      state.queries.push(url.searchParams.get("cursor") ?? "");
      if (state.list) return state.list(route);
      return route.fulfill({ json: state.notices });
    }
    if (/^\/v1\/me\/notices\/[^/]+\/read$/.test(url.pathname)) {
      state.reads.push({
        path: url.pathname,
        body: request.postData(),
        csrf: request.headers()["x-cogore-csrf"],
      });
      if (state.read) return route.fulfill(await state.read());
      for (const item of state.notices.items) item.readAt = "2026-10-05T09:00:00Z";
      return route.fulfill({ status: 204 });
    }
    const enable = /^\/v1\/me\/notices\/([^/]+)\/enable$/.exec(url.pathname);
    if (enable) {
      const purpose = enable[1] ?? "";
      state.enables.push({ purpose, generation: request.postDataJSON().expectedGeneration });
      if (state.enable) return route.fulfill(await state.enable());
      const item = state.settings.find((item) => item.purpose === purpose);
      if (!item) throw new Error("Unknown notice purpose in test.");
      item.enabled = true;
      item.generation = String(Number(item.generation) + 1);
      return route.fulfill({ json: item });
    }
    return route.fulfill({ json: { items: [], incoming: [], outgoing: [], nextCursor: null } });
  });
  return state;
}
async function open(page: Page) {
  await page.goto("/settings");
  expect(await page.evaluate(() => "serviceWorker" in navigator)).toBe(false);
  await expect(
    page.getByRole("checkbox", { name: "Friend records in the app", exact: true }),
  ).toBeEnabled();
  const region = page.getByRole("region", { name: "Your notices", exact: true });
  await expect(region).toHaveAttribute("aria-busy", "false");
  return region;
}

test("Notice inbox shows checked peers, trusted level links, metrics and explicit read state", async ({
  page,
}) => {
  await fixture(page);
  const region = await open(page);
  await expect(
    page.getByRole("navigation", { name: "Settings sections" }).getByRole("link", {
      name: "Notifications",
      exact: true,
    }),
  ).toHaveAttribute("href", "#notifications");
  await expect(region.getByRole("link", { name: "Checked peer", exact: true })).toHaveAttribute(
    "href",
    "/u/checked-peer",
  );
  await expect(region.locator('a[href="/play/signal-01"]')).toBeVisible();
  await expect(
    region.getByText("Monthly cost, p99 latency, Part count", { exact: true }),
  ).toBeVisible();
  await expect(region.getByRole("button", { name: "Mark as read", exact: true })).toBeEnabled();
});

test("Notice inbox marks one item read with empty body and CSRF then checks the current page", async ({
  page,
}) => {
  const state = await fixture(page);
  const region = await open(page);
  await region.getByRole("button", { name: "Mark as read", exact: true }).click();
  await expect(region.getByText("Notice marked as read.", { exact: true })).toBeVisible();
  await expect(region.getByText("Read", { exact: true })).toBeVisible();
  await expect(region.getByRole("heading", { name: "Your notices", exact: true })).toBeFocused();
  expect(state.reads).toEqual([
    { path: `/v1/me/notices/${notice.id}/read`, body: null, csrf: "1" },
  ]);
});

test("Notice inbox pending read clears old peer labels and needs an explicit retry", async ({
  page,
}) => {
  const state = await fixture(page);
  state.read = async () => ({ status: 409, json: { code: "notice.pending" } });
  const region = await open(page);
  await region.getByRole("button", { name: "Mark as read", exact: true }).click();
  await expect(region.getByRole("alert")).toHaveText(
    "Some records are still being checked. Try again later.",
  );
  await expect(region.getByText("Checked peer", { exact: true })).toHaveCount(0);
  expect(state.reads).toHaveLength(1);
  await region.getByRole("button", { name: "Try again", exact: true }).click();
  await expect(region.getByText("Checked peer", { exact: true })).toBeVisible();
  await expect(region.getByRole("button", { name: "Mark as read", exact: true })).toBeEnabled();
  expect(state.reads).toHaveLength(1);
});

test("Notice inbox follows raw cursors from an empty pending page without automatic refill", async ({
  page,
}) => {
  const state = await fixture(page);
  state.notices = { items: [], nextCursor: "opaque-owner-page", pending: true };
  const region = await open(page);
  await expect(region.getByRole("status")).toContainText("Some records are still being checked.");
  expect(state.queries.every((cursor) => cursor === "")).toBe(true);
  state.notices = { items: [structuredClone(notice)], nextCursor: null, pending: false };
  await region.getByRole("button", { name: "Next page", exact: true }).click();
  await expect(region.getByText("Checked peer", { exact: true })).toBeVisible();
  expect(state.queries.at(-1)).toBe("opaque-owner-page");
  await region.getByRole("button", { name: "First page", exact: true }).click();
  await expect(region).toHaveAttribute("aria-busy", "false");
  expect(state.queries.at(-1)).toBe("");
});

test("Notice inbox refresh removes a newly hidden peer and never keeps an old page", async ({
  page,
}) => {
  const state = await fixture(page);
  const region = await open(page);
  await expect(region.getByText("Checked peer", { exact: true })).toBeVisible();
  state.notices = { items: [], nextCursor: null, pending: false };
  await region.getByRole("button", { name: "Refresh notices", exact: true }).click();
  await expect(region.getByText("No notices on this page.", { exact: true })).toBeVisible();
  await expect(region.getByText("Checked peer", { exact: true })).toHaveCount(0);
});

test("Notice inbox hidden read preserves no peer labels and offers a new checked read", async ({
  page,
}) => {
  const state = await fixture(page);
  state.read = async () => ({ status: 404, json: { code: "route.not_found" } });
  const region = await open(page);
  await region.getByRole("button", { name: "Mark as read", exact: true }).click();
  await expect(region.getByRole("alert")).toHaveText(
    "This notice is no longer available. Refresh the list.",
  );
  await expect(region.getByText("Checked peer", { exact: true })).toHaveCount(0);
  await expect(region.getByRole("button", { name: "Try again", exact: true })).toBeEnabled();
});

test("Notice inbox handles offline and service errors with explicit recovery", async ({
  page,
  context,
}) => {
  const state = await fixture(page);
  const region = await open(page);
  state.list = (route) => route.abort("internetdisconnected");
  await context.setOffline(true);
  await region.getByRole("button", { name: "Refresh notices", exact: true }).click();
  await expect(region.getByRole("alert")).toHaveText("Connect to continue.");
  await expect(region.getByText("Checked peer", { exact: true })).toHaveCount(0);
  await context.setOffline(false);
  state.list = (route) => route.fulfill({ status: 503, json: { code: "service.not_ready" } });
  await region.getByRole("button", { name: "Try again", exact: true }).click();
  await expect(region.getByRole("alert")).toHaveText("The notices could not load. Try again.");
  state.list = undefined;
  await region.getByRole("button", { name: "Try again", exact: true }).click();
  await expect(region.getByText("Checked peer", { exact: true })).toBeVisible();
});

test("Notice inbox cancels an old read and focus request when the account signs out", async ({
  page,
}) => {
  const state = await fixture(page);
  let release = () => {};
  const gate = new Promise<Reply>((resolve) => {
    release = () => resolve({ status: 204 });
  });
  state.read = () => gate;
  const region = await open(page);
  await region.getByRole("button", { name: "Mark as read", exact: true }).click();
  try {
    await expect.poll(() => state.reads.length).toBe(1);
    await page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(region).toHaveCount(0);
  } finally {
    release();
  }
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
  await expect(page.getByText("Checked peer", { exact: true })).toHaveCount(0);
});

test("Friend notice controls keep app and weekly email consent separate", async ({ page }) => {
  const state = await fixture(page);
  await open(page);
  const app = page.getByRole("checkbox", { name: "Friend records in the app", exact: true });
  const email = page.getByRole("checkbox", { name: "Weekly friend record email", exact: true });
  await app.click();
  await expect(app).toBeChecked();
  await expect(app).toBeEnabled();
  await expect(email).not.toBeChecked();
  await email.click();
  await expect(email).toBeChecked();
  await expect(email).toBeEnabled();
  expect(state.enables).toEqual([
    { purpose: "friendRecordNotices", generation: "0" },
    { purpose: "friendDigest", generation: "0" },
  ]);
  await app.click();
  await expect(app).not.toBeChecked();
  await expect(app).toBeEnabled();
  await expect(email).toBeChecked();
  expect(state.patches.at(-1)).toEqual({ friendRecordNotices: false });
});

test("Friend notice controls require a new action after a stale consent generation", async ({
  page,
}) => {
  const state = await fixture(page);
  state.enable = () => {
    const setting = state.settings.find((item) => item.purpose === "friendRecordNotices");
    if (!setting) throw new Error("Missing test setting.");
    setting.generation = "8";
    return {
      status: 409,
      json: { code: "notice.stale_generation", detail: "Load the setting again." },
    };
  };
  await open(page);
  const app = page.getByRole("checkbox", { name: "Friend records in the app", exact: true });
  await app.click();
  await expect(app).toBeEnabled();
  await expect(app).not.toBeChecked();
  expect(state.enables).toEqual([{ purpose: "friendRecordNotices", generation: "0" }]);
  state.enable = undefined;
  await app.click();
  await expect(app).toBeChecked();
  expect(state.enables.at(-1)).toEqual({ purpose: "friendRecordNotices", generation: "8" });
});

test("Friend notice controls end a held settings read and allow a manual retry", async ({
  page,
}) => {
  const state = await fixture(page);
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  state.settingsRead = async (route) => {
    await gate;
    await route.fulfill({ json: { items: state.settings } });
  };
  try {
    await page.goto("/settings");
    const settings = page.locator("#notifications");
    const app = settings.getByRole("checkbox", { name: "Friend records in the app", exact: true });
    await expect(app).toBeDisabled();
    await expect(settings.getByRole("alert")).toBeVisible({ timeout: 15_000 });
    expect(state.settingsReads).toBe(1);
    const retry = settings.getByRole("button", { name: "Try again", exact: true });
    await expect(retry).toBeEnabled();
    state.settingsRead = undefined;
    await retry.click();
    await expect(app).toBeEnabled();
    await expect(settings.getByRole("alert")).toHaveCount(0);
    expect(state.settingsReads).toBe(2);
  } finally {
    release();
  }
});

test("Friend notice controls end a held enable without an automatic second write", async ({
  page,
}) => {
  const state = await fixture(page);
  let release = () => {};
  const gate = new Promise<Reply>((resolve) => {
    release = () => resolve({ status: 503, json: { code: "service.not_ready" } });
  });
  state.enable = () => gate;
  await open(page);
  const settings = page.locator("#notifications");
  const app = settings.getByRole("checkbox", { name: "Friend records in the app", exact: true });
  try {
    await app.click();
    await expect(app).toBeDisabled();
    await expect(settings.getByRole("alert")).toBeVisible({ timeout: 15_000 });
    await expect(app).toBeEnabled();
    await expect(app).not.toBeChecked();
    expect(state.enables).toEqual([{ purpose: "friendRecordNotices", generation: "0" }]);
    expect(state.settingsReads).toBe(2);
    state.enable = undefined;
    await app.click();
    await expect(app).toBeChecked();
    await expect(app).toBeEnabled();
    expect(state.enables).toEqual([
      { purpose: "friendRecordNotices", generation: "0" },
      { purpose: "friendRecordNotices", generation: "0" },
    ]);
  } finally {
    release();
  }
});

test("Friend notice controls end a held disable and check the saved consent", async ({ page }) => {
  const state = await fixture(page);
  const item = state.settings.find((item) => item.purpose === "friendRecordNotices");
  if (!item) throw new Error("Missing test setting.");
  item.enabled = true;
  item.generation = "3";
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  state.patch = async (route) => {
    await gate;
    await route.fulfill({ status: 503, json: { code: "service.not_ready" } });
  };
  await open(page);
  const settings = page.locator("#notifications");
  const app = settings.getByRole("checkbox", { name: "Friend records in the app", exact: true });
  try {
    await expect(app).toBeChecked();
    await app.click();
    await expect(app).toBeDisabled();
    await expect(settings.getByRole("alert")).toBeVisible({ timeout: 15_000 });
    await expect(app).toBeEnabled();
    await expect(app).toBeChecked();
    expect(state.patches).toEqual([{ friendRecordNotices: false }]);
    expect(state.settingsReads).toBe(2);
    state.patch = undefined;
    await app.click();
    await expect(app).not.toBeChecked();
    await expect(app).toBeEnabled();
    expect(state.patches).toEqual([{ friendRecordNotices: false }, { friendRecordNotices: false }]);
  } finally {
    release();
  }
});

test("Friend app notices work without email while digest enable requires verified email", async ({
  page,
}) => {
  const state = await fixture(page);
  if (!state.user) throw new Error("Missing test user.");
  state.user.email = null;
  state.user.emailVerified = false;
  await open(page);
  await expect(
    page.getByRole("checkbox", { name: "Friend records in the app", exact: true }),
  ).toBeEnabled();
  await expect(
    page.getByRole("checkbox", { name: "Weekly friend record email", exact: true }),
  ).toBeDisabled();
});

test("Notice inbox supports keyboard or touch and accessible layout in both themes", async ({
  page,
}, info) => {
  const state = await fixture(page);
  const daily = state.settings.find((item) => item.purpose === "dailyReminder");
  if (!daily) throw new Error("Missing test setting.");
  daily.idlePaused = true;
  state.notices.items.push({
    ...structuredClone(notice),
    id: "018f0000-0000-7000-8000-000000000021",
    kind: "reminderPaused",
    records: [],
    readAt: "2026-10-05T09:00:00Z",
  });
  const region = await open(page);
  for (const theme of houseThemes) {
    await page.getByRole("button", { name: theme.name, exact: true }).click();
    await expect(page.getByRole("button", { name: theme.name, exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(page.getByRole("status", { name: "Settings status", exact: true })).toHaveText(
      "Settings saved and synced.",
    );
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    const expected = themeVariables(theme);
    expect(
      await page.evaluate((keys) => {
        const style = getComputedStyle(document.documentElement);
        return Object.fromEntries(keys.map((key) => [key, style.getPropertyValue(key).trim()]));
      }, Object.keys(expected)),
    ).toEqual(expected);
    expect((await new AxeBuilder({ page }).include("#notifications").analyze()).violations).toEqual(
      [],
    );
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    await region.getByRole("heading", { name: "Your notices", exact: true }).focus();
    const skip = await page.locator(".skip-link").evaluate((element) => ({
      bottom: element.getBoundingClientRect().bottom,
      focused: document.activeElement === element,
    }));
    expect(skip.focused).toBe(false);
    expect(skip.bottom).toBeLessThanOrEqual(0);
    await page
      .locator("#notifications")
      .evaluate((element) => element.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: info.outputPath(`notice-controls-${theme.id}.png`) });
    await region.evaluate((element) => element.scrollIntoView({ block: "start" }));
    await page.screenshot({ path: info.outputPath(`notice-inbox-${theme.id}.png`) });
  }
  const action = region.getByRole("button", { name: "Mark as read", exact: true });
  const box = await action.boundingBox();
  expect(box?.height).toBeGreaterThanOrEqual(44);
  if (info.project.use.isMobile) await action.tap();
  else {
    await action.focus();
    await page.keyboard.press("Enter");
  }
  await expect(region.getByText("Notice marked as read.", { exact: true })).toBeVisible();
  await expect(region.getByRole("heading", { name: "Your notices", exact: true })).toBeFocused();
});
