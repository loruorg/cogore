import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { openFirstLevel, solveFirstLevel } from "./support/first-level";

// RET-18 with a mocked API: the weekly goal setting and its pads on the Daily, and the
// rivals list on the owner's profile and on the level report. The Daily and profile shells
// come from the built static files; a route fills them as the API would.

const cdn = "http://cdn.test";
// The fake CDN host is not in a real page CSP; the mocks stand in for both services.
test.use({ bypassCSP: true, serviceWorkers: "block" });
const userId = "00000000-0000-7000-8000-000000000001";
const mira = { userId: "00000000-0000-7000-8000-000000000002", handle: "mira" };
const leo = { userId: "00000000-0000-7000-8000-000000000003", handle: "leo" };
const day = 86_400_000;
const today = Math.floor((Date.now() - Date.UTC(2026, 0, 1)) / day) + 1;
const dateOf = (n: number) =>
  new Date(Date.UTC(2026, 0, 1) + (n - 1) * day).toISOString().slice(0, 10);

function dailyPack() {
  const root = path.resolve("apps/web/public/packs");
  const manifest = JSON.parse(readFileSync(path.join(root, "manifest.json"), "utf8"));
  const core = JSON.parse(readFileSync(path.join(root, manifest.core.path), "utf8"));
  const en = JSON.parse(readFileSync(path.join(root, manifest.locales.en.path), "utf8"));
  const id = Object.keys(core.levels)[0] as string;
  const files = {
    core: Buffer.from(
      JSON.stringify({
        ...core,
        levels: { [id]: { ...core.levels[id], boards: {} } },
        dailyReserve: {},
      }),
    ),
    en: Buffer.from(JSON.stringify({ ...en, levels: { [id]: en.levels[id] } })),
    preview: Buffer.from(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 540"><rect width="960" height="540"/></svg>',
    ),
  };
  const sha = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
  return {
    files,
    urls: {
      core: `${cdn}/daily/${sha(files.core)}/core.json`,
      en: `${cdn}/daily/${sha(files.en)}/en.json`,
      preview: `${cdn}/daily/${sha(files.preview)}/preview.svg`,
    },
  };
}
const pack = dailyPack();
const published = (n: number) => ({
  n,
  date: dateOf(n),
  levelRef: `daily:${n}`,
  packUrls: pack.urls,
  opensAt: `${dateOf(n)}T00:00:00Z`,
  closesAt: `${dateOf(n + 1)}T00:00:00Z`,
  serverTime: new Date().toISOString(),
});
const user = {
  id: userId,
  handle: "ana",
  displayName: "Ana",
  email: "ana@example.test",
  emailVerified: true,
  hasPasskeys: false,
  locale: "en",
  mfaEnabled: false,
  publicProfile: true,
  rev: "C",
  role: "player",
  showOnLeaderboards: true,
  xp: 1200,
  createdAt: "2026-03-01T10:00:00Z",
  country: null,
  prefs: {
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
  },
};
const progression = {
  xp: 1200,
  rev: "C",
  worldsPassed: 2,
  concepts: [],
  reviewQueue: [],
  marks: [],
  stats: { levelsPassed: 12, stars: 30, dailyPasses: 20, duelWins: 0, duelLosses: 0 },
  streak: { current: 0, longest: 0, freezes: 0, lastPassDate: null },
};
const result = (who: { userId: string; handle: string }, costUsdMonth: number) => ({
  ...who,
  costUsdMonth,
  p99Ms: 68,
  parts: 4,
  runId: crypto.randomUUID(),
});

interface State {
  signedIn: boolean;
  goal: number | null;
  activeDays: number;
  rivals: { userId: string; handle: string }[];
  puts: { path: string; body: unknown }[];
}

async function mock(context: BrowserContext, origin: string, state: State) {
  if (state.signedIn)
    await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  await context.route(`${cdn}/**`, (route) => {
    const file = new URL(route.request().url()).pathname.split("/").pop() ?? "";
    const body = file.endsWith(".svg")
      ? pack.files.preview
      : file === "core.json"
        ? pack.files.core
        : pack.files.en;
    return route.fulfill({
      headers: {
        "access-control-allow-origin": "*",
        "content-type": file.endsWith(".svg") ? "image/svg+xml" : "application/json",
      },
      body,
    });
  });
  const cors = {
    "access-control-allow-origin": origin,
    "access-control-allow-credentials": "true",
    "access-control-allow-headers": "content-type,x-cogore-csrf",
    "access-control-allow-methods": "GET,PUT,POST,PATCH,DELETE",
  };
  const goal = () => ({
    weekStart: dateOf(today),
    activeDays: state.activeDays,
    active: [],
    days: state.goal,
    met: state.goal !== null && state.activeDays >= state.goal,
  });
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const request = route.request();
      const where = new URL(request.url()).pathname;
      const method = request.method();
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (method === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      if (where === "/v1/daily/today") return json(200, published(today));
      if (/^\/v1\/daily\/\d+$/.test(where))
        return json(200, published(Number(where.split("/").pop())));
      if (where === "/v1/daily") return json(200, { items: [published(today)], nextCursor: null });
      if (where.startsWith("/v1/leaderboards/"))
        return json(200, { scope: `daily:${today}`, period: "day", items: [], nextCursor: null });
      if (where === "/v1/profiles/ana")
        return json(200, {
          id: userId,
          handle: "ana",
          displayName: "Ana",
          country: null,
          avatarUrl: null,
          rev: "C",
          createdAt: "2026-03-01T10:00:00Z",
          recentRuns: [],
          progression,
        });
      if (!state.signedIn) return json(401, { detail: "No test session." });
      if (where === "/v1/me") return json(200, user);
      if (where === "/v1/me/progression") return json(200, progression);
      if (where === `/v1/me/daily/${today}`)
        return json(200, { dailyNumber: today, ranked: null, bestPractice: null });
      if (where === "/v1/me/weekly-goal") {
        if (method === "PUT") {
          const body = request.postDataJSON() as { days: number | null };
          state.puts.push({ path: where, body });
          state.goal = body.days;
        }
        return json(200, goal());
      }
      if (where === "/v1/me/friends")
        return json(200, {
          items: [mira, leo].map((friend) => ({ ...friend, displayName: friend.handle })),
          nextCursor: null,
        });
      if (where === "/v1/me/rivals") {
        if (method === "PUT") {
          const body = request.postDataJSON() as { userIds: string[] };
          state.puts.push({ path: where, body });
          state.rivals = [mira, leo].filter((friend) => body.userIds.includes(friend.userId));
        }
        return json(200, { items: state.rivals });
      }
      if (where === "/v1/levels/signal-01/rivals")
        return json(200, {
          levelRef: "signal-01",
          me: result({ userId, handle: "ana" }, 41),
          items: [result(mira, 38)],
        });
      return json(404, { detail: "Not in this test." });
    },
  );
}

const fresh = (patch: Partial<State> = {}): State => ({
  signedIn: true,
  goal: null,
  activeDays: 0,
  rivals: [],
  puts: [],
  ...patch,
});

/** The built page shell with its API markers, or null on a server without it. */
async function shell(page: Page, paths: string[], marker: string): Promise<string | null> {
  for (const where of paths) {
    const response = await page.request.get(where);
    const html = response.ok() ? await response.text() : "";
    if (html.includes(marker)) return html;
  }
  return null;
}

async function openDaily(page: Page, context: BrowserContext) {
  const html = await shell(page, ["/daily.html", "/daily/index.html"], "COGORE_DAILY_DATA");
  test.skip(!html, "This server has no Daily page shell.");
  await context.route(
    (url) => /^\/daily(?:\/\d+)?$/.test(url.pathname),
    (route) =>
      route.fulfill({
        contentType: "text/html",
        body: (html ?? "")
          .replaceAll("COGORE_DAILY_TITLE", "Daily")
          .replaceAll("COGORE_DAILY_DESCRIPTION", "The Daily board.")
          .replace("<!--COGORE_DAILY_BODY-->", "<p>Daily board.</p>")
          .replace("COGORE_DAILY_DATA", "null"),
      }),
  );
  await page.goto("/daily");
  await expect(page.locator(".daily-intro h1")).toBeVisible();
}

const profileBody =
  '<header class="profile-header"><div class="profile-who"><h1>ana</h1><p class="profile-display">Ana</p></div></header><section aria-labelledby="profile-stats"><h2 id="profile-stats">Stats</h2><dl class="profile-stats"><div><dt>Levels passed</dt><dd>12</dd></div></dl></section>';

async function openProfile(page: Page, context: BrowserContext) {
  const html = await shell(page, ["/u", "/u.html", "/u/index.html"], "<!--COGORE_PROFILE_BODY-->");
  test.skip(!html, "This server has no profile page shell.");
  await context.route("**/u/ana", (route) =>
    route.fulfill({
      contentType: "text/html",
      body: (html ?? "")
        .replaceAll("COGORE_PROFILE_TITLE", "ana · Public profile")
        .replaceAll("COGORE_PROFILE_DESCRIPTION", "ana on Cogore.")
        .replace("<!--COGORE_PROFILE_BODY-->", profileBody)
        .replace(
          "COGORE_PROFILE_DATA",
          JSON.stringify({
            id: userId,
            handle: "ana",
            words: {
              share: "Share profile",
              unavailable: "This profile is not public.",
              retry: "Retry",
              checking: "Checking profile access",
            },
          }),
        ),
    }),
  );
  await page.goto("/u/ana");
  await expect(page.getByRole("heading", { name: "ana", exact: true })).toBeVisible();
}

test("settings saves a weekly goal of 3 days (RET-18)", async ({ page, context, baseURL }) => {
  const state = fresh();
  await mock(context, new URL(baseURL ?? "").origin, state);
  await page.goto("/settings");
  const section = page.getByRole("region", { name: "Weekly goal", exact: true });
  const select = section.getByLabel("Active days each week");
  await expect(select).toBeEnabled();
  // Off by default.
  await expect(select).toHaveValue("off");
  const saved = page.waitForRequest(
    (request) => request.method() === "PUT" && request.url().endsWith("/v1/me/weekly-goal"),
  );
  await select.selectOption({ label: "3 days" });
  expect((await saved).postDataJSON()).toEqual({ days: 3 });
  await expect(page.getByRole("status", { name: "Settings status" })).toContainText(
    "Weekly goal saved.",
  );
  await expect(select).toHaveValue("3");
  const box = await select.boundingBox();
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
});

test("the Daily shows 3 goal pads with the active days filled (RET-18)", async ({
  page,
  context,
  baseURL,
}) => {
  await mock(context, new URL(baseURL ?? "").origin, fresh({ goal: 3, activeDays: 2 }));
  await openDaily(page, context);
  const goal = page.locator("[data-weekly-goal]");
  await expect(goal).toHaveAttribute("data-weekly-goal", "3");
  await expect(goal.locator(".daily-goal-pad")).toHaveCount(3);
  await expect(goal.locator('.daily-goal-pad[data-on="true"]')).toHaveCount(2);
  await expect(goal.locator(".daily-goal-line")).toHaveText("Weekly goal: 2 of 3 days");
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("the Daily shows no goal pads when the goal is off (RET-18)", async ({
  page,
  context,
  baseURL,
}) => {
  await mock(context, new URL(baseURL ?? "").origin, fresh({ goal: null, activeDays: 2 }));
  const asked = page.waitForResponse((response) => response.url().endsWith("/v1/me/weekly-goal"));
  await openDaily(page, context);
  await asked;
  await expect(page.locator(".daily-brief")).toBeVisible();
  await expect(page.locator("[data-weekly-goal]")).toHaveCount(0);
});

test("the Daily shows no goal pads for a guest (RET-18)", async ({ page, context, baseURL }) => {
  await mock(context, new URL(baseURL ?? "").origin, fresh({ signedIn: false, goal: 3 }));
  await openDaily(page, context);
  await expect(page.locator(".daily-brief")).toBeVisible();
  await expect(page.locator(".daily-rules")).toContainText("Sign in to rank your first pass.");
  await expect(page.locator("[data-weekly-goal]")).toHaveCount(0);
});

test("the owner picks and removes rivals on the profile (RET-18)", async ({
  page,
  context,
  baseURL,
}) => {
  const state = fresh({ rivals: [mira] });
  await mock(context, new URL(baseURL ?? "").origin, state);
  await openProfile(page, context);
  const rivals = page.getByRole("region", { name: "Rivals", exact: true });
  const handles = rivals.locator(".profile-rival-handle");
  await expect(handles).toHaveText(["@mira"]);
  // The picker lists only friends that are not rivals yet.
  const pick = rivals.getByLabel("Add a friend as a rival");
  await expect(pick.locator("option")).toHaveText(["Choose a friend", "@leo"]);
  await pick.selectOption({ label: "@leo" });
  await rivals.getByRole("button", { name: "Add rival", exact: true }).click();
  await expect(handles).toHaveText(["@mira", "@leo"]);
  await expect(rivals.getByRole("status")).toHaveText("Rival added.");
  expect(state.puts.at(-1)).toEqual({
    path: "/v1/me/rivals",
    body: { userIds: [mira.userId, leo.userId] },
  });
  await rivals.getByRole("button", { name: "Remove @mira from rivals", exact: true }).click();
  await expect(handles).toHaveText(["@leo"]);
  expect(state.puts.at(-1)).toEqual({ path: "/v1/me/rivals", body: { userIds: [leo.userId] } });
  await expect(rivals.getByRole("status")).toHaveText("Rival removed.");
  // Touch targets and no sideways scroll.
  const small = await rivals.evaluate(
    (element) =>
      [...element.querySelectorAll("button, select, a")]
        .map((control) => control.getBoundingClientRect())
        .filter((box) => box.width > 0 && (box.height < 44 || box.width < 44)).length,
  );
  expect(small).toBe(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("a visitor never sees the owner's rivals (RET-18)", async ({ page, context, baseURL }) => {
  await mock(context, new URL(baseURL ?? "").origin, fresh({ signedIn: false, rivals: [mira] }));
  await openProfile(page, context);
  await expect(page.locator(".profile-actions")).toBeVisible();
  await expect(page.getByText("Checking profile access")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Rivals" })).toHaveCount(0);
  expect(await page.content()).not.toContain("@mira");
});

// This test needs the glue2 mount of ReportRivals in features/play/Report.tsx. Until that
// mount lands it fails at the rival row; after it, it is the report check for RET-18.
test("the level report lists a rival's best cost beside the player's (RET-18)", async ({
  page,
  context,
  baseURL,
}) => {
  await mock(context, new URL(baseURL ?? "").origin, fresh());
  await openFirstLevel(page);
  const report = await solveFirstLevel(page);
  const rivals = report.locator(".report-rivals");
  await expect(rivals.getByRole("heading", { name: "Rivals" })).toBeVisible();
  await expect(rivals.getByRole("listitem")).toHaveText(["@mira: 38 USD/mo. You: 41 USD/mo."]);
});
