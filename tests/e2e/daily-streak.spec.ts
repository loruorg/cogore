import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";

// Daily page lines (RET-02, RET-09, RET-12) with a mocked API: one published day built
// from the local content pack, served from a fake CDN with checked hashes. As in
// production, the front door sends /daily and /daily/{n} to the API, and the API fills
// the built Daily shell (daily.html). The test database has no published Daily, so the
// mocked API fills that shell too.

const cdn = "http://cdn.test";
// The fake CDN host is not in a real page CSP; the mocks stand in for both services.
test.use({ bypassCSP: true, serviceWorkers: "block" });
const userId = "00000000-0000-7000-8000-000000000001";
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
    words: en.levels[id] as { title: string; brief: string },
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
  country: "AM",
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
interface Streak {
  current: number;
  longest: number;
  freezes: number;
  lastPassDate: string | null;
}
const run = (score: number) => ({
  id: crypto.randomUUID(),
  levelRef: `daily:${today}`,
  stars: 3,
  score,
  costUsdMonth: 16,
  p99Ms: 68,
  parts: 3,
  createdAt: new Date().toISOString(),
});

/** The built Daily shell, read from the front door as a static file. */
async function dailyShell(context: BrowserContext, origin: string): Promise<string | null> {
  const response = await context.request.get(`${origin}/daily.html`);
  const html = response.ok() ? await response.text() : "";
  return html.includes("COGORE_DAILY_DATA") && html.includes('id="cogore-daily"') ? html : null;
}

const escapeHtml = (text: string) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");

/** Fill the shell markers with one published day, as the API Daily page does. */
function fillDaily(shell: string, day: ReturnType<typeof published>) {
  const { serverTime: _time, ...publicDay } = day;
  const title = escapeHtml(`#${day.n} · ${pack.words.title}`);
  const brief = escapeHtml(pack.words.brief);
  const data = JSON.stringify({
    day: publicDay,
    locale: "en",
    title: pack.words.title,
    brief: pack.words.brief,
  }).replace(
    /[<>&\u2028\u2029]/gu,
    (sign) => `\\u${sign.charCodeAt(0).toString(16).padStart(4, "0")}`,
  );
  return shell
    .replaceAll("COGORE_DAILY_TITLE", title)
    .replaceAll("COGORE_DAILY_DESCRIPTION", brief)
    .replace(
      "<!--COGORE_DAILY_BODY-->",
      `<h1>${title}</h1><p>${brief}</p><p><time datetime="${day.date}">${day.date} · UTC</time></p>`,
    )
    .replace("COGORE_DAILY_DATA", data);
}

async function mock(
  context: BrowserContext,
  origin: string,
  account?: { streak: Streak; ranked?: boolean },
) {
  // A blocked registration looks like a failed install. Model an unsupported browser
  // so that the offline warning cannot cover the mocked Daily.
  await context.addInitScript(() => {
    Reflect.deleteProperty(Object.getPrototypeOf(navigator), "serviceWorker");
  });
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
  const shell = await dailyShell(context, origin);
  if (shell)
    await context.route(
      (url) => url.origin === origin && /^\/daily(?:\/[1-9][0-9]*)?$/.test(url.pathname),
      (route) => {
        const n = Number(new URL(route.request().url()).pathname.split("/")[2] ?? today);
        return route.fulfill({
          contentType: "text/html; charset=utf-8",
          headers: { "cache-control": "no-store" },
          body: fillDaily(shell, published(n)),
        });
      },
    );
  const cors = {
    "access-control-allow-origin": origin,
    "access-control-allow-credentials": "true",
    "access-control-allow-headers": "content-type,x-cogore-csrf",
  };
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const request = route.request();
      const where = new URL(request.url()).pathname;
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      if (where === "/v1/daily/today") return json(200, published(today));
      if (/^\/v1\/daily\/\d+$/.test(where))
        return json(200, published(Number(where.split("/").pop())));
      if (where === "/v1/daily") return json(200, { items: [published(today)], nextCursor: null });
      if (where === "/v1/me")
        return account ? json(200, user) : json(401, { detail: "No test session." });
      if (where === "/v1/me/progression" && account)
        return json(200, {
          xp: 1200,
          rev: "C",
          worldsPassed: 2,
          concepts: [],
          reviewQueue: [],
          marks: [],
          stats: { levelsPassed: 12, stars: 30, dailyPasses: 20, duelWins: 0, duelLosses: 0 },
          streak: account.streak,
        });
      if (where === `/v1/me/daily/${today}` && account)
        return json(200, {
          dailyNumber: today,
          ranked: account.ranked ? run(812) : null,
          bestPractice: null,
        });
      if (where.startsWith("/v1/leaderboards/"))
        return json(200, {
          scope: `daily:${today}`,
          period: "day",
          // RET-09: the ranked total and the run numbers of each row.
          total: 1203,
          items: [
            {
              rank: 1,
              userId: "u1",
              handle: "mira",
              score: 990,
              submittedAt: "",
              highlightEligible: false,
              costUsdMonth: 12,
              p99Ms: 41,
              parts: 3,
              solveMs: 95_000,
            },
          ],
          nextCursor: null,
          me: account?.ranked
            ? {
                rank: 41,
                userId,
                handle: "ana",
                score: 812,
                submittedAt: "",
                highlightEligible: false,
                costUsdMonth: 16,
                p99Ms: 68,
                parts: 3,
                solveMs: 134_000,
              }
            : null,
        });
      return json(404, { detail: "Not found." });
    },
  );
}

async function seedDailyPasses(page: Page, days: number[]) {
  await page.evaluate(async (rows) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const open = indexedDB.open("cogore-local", 4);
      open.onupgradeneeded = () => {
        const d = open.result;
        for (const name of ["guest", "settings", "localAttempts", "uploadReceipts", "boardState"])
          if (!d.objectStoreNames.contains(name)) d.createObjectStore(name);
        if (!d.objectStoreNames.contains("progress"))
          d.createObjectStore("progress", { keyPath: "levelRef" });
        if (!d.objectStoreNames.contains("outbox"))
          d.createObjectStore("outbox", { keyPath: "id" });
        if (!d.objectStoreNames.contains("histograms"))
          d.createObjectStore("histograms", { keyPath: "levelRef" });
        if (!d.objectStoreNames.contains("boards"))
          d.createObjectStore("boards", { keyPath: "id" });
      };
      open.onsuccess = () => resolve(open.result);
      open.onerror = () => reject(open.error);
    });
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction("progress", "readwrite");
      for (const n of rows) {
        // Midday UTC of that Daily, or now for today's Daily.
        const noon = Date.UTC(2026, 0, 1) + (n - 1) * 86_400_000 + 43_200_000;
        const at = new Date(Math.min(noon, Date.now())).toISOString();
        const report = { pass: true, stars: 3, costUsdMonth: 16, p99Ms: 68, parts: 3 };
        tx.objectStore("progress").put({
          levelRef: `daily:${n}`,
          bestReport: report,
          stars: 3,
          attempts: 1,
          bestCost: 16,
          bestP99: 68,
          bestParts: 3,
          firstPassAt: at,
          updatedAt: at,
        });
      }
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
    db.close();
  }, days);
}

async function openDaily(page: Page) {
  // Firefox throws on an error answer with no page; the other browsers return it.
  const response = await page.goto("/daily").catch(() => null);
  test.skip(
    !response?.ok() || !(await page.locator("#cogore-daily").count()),
    "This build has no Daily page shell (daily.html).",
  );
  // The app opens the day first: it reads the day and checks its files (slow under load).
  await expect(page.locator(".daily-intro h1")).toBeVisible({ timeout: 30_000 });
}

test("a guest keeps a local streak from local passes, never ranked (RET-12)", async ({
  page,
  context,
  baseURL,
}) => {
  await mock(context, new URL(baseURL ?? "").origin);
  await openDaily(page);
  await seedDailyPasses(page, [today - 1, today]);
  // The app moved the URL to /daily/{n}; open /daily again to read the saved passes.
  await openDaily(page);
  await expect(page.locator(".daily-streak")).toHaveText("Streak 2 · This device");
  await expect(page.locator("[data-daily-result]")).toContainText(
    "Saved on this device. This result is not ranked.",
  );
  await expect(page.locator("[data-daily-rank]")).toHaveCount(0);
});

for (const [name, streak, line, note] of [
  [
    "a running streak with a freeze",
    { current: 12, longest: 20, freezes: 1, lastPassDate: dateOf(today) },
    "Streak 12 · 1 freeze",
    null,
  ],
  [
    "a missed day that a freeze covers",
    { current: 7, longest: 9, freezes: 1, lastPassDate: dateOf(today - 2) },
    "Streak 7",
    "A freeze kept your streak.",
  ],
  [
    "a streak that ended",
    { current: 0, longest: 41, freezes: 0, lastPassDate: "2026-09-01" },
    "Streak ended at 23. Best 41.",
    null,
  ],
] as const)
  test(`the account streak line shows ${name} (RET-02)`, async ({ page, context, baseURL }) => {
    await context.addInitScript((id) => {
      localStorage.setItem("cogore:signed-in", id);
      // This device saw the 23-day streak before it ended.
      localStorage.setItem(
        "cogore:streak-seen",
        JSON.stringify({ user: id, current: 23, lastPassDate: "2026-09-01" }),
      );
    }, userId);
    await mock(context, new URL(baseURL ?? "").origin, { streak });
    await openDaily(page);
    await expect(page.locator(".daily-streak")).toHaveText(line);
    if (note) await expect(page.locator(".daily-streak-note")).toHaveText(note);
    else await expect(page.locator(".daily-streak-note")).toHaveCount(0);
    // No flame, no color change: the line uses the normal text color of the page.
    // The brief is secondary (muted) text, so the check reads the page text color.
    const color = await page
      .locator(".daily-streak")
      .evaluate((element) => getComputedStyle(element).color);
    const body = await page.evaluate(() => getComputedStyle(document.body).color);
    expect(color).toBe(body);
  });

test("a ranked pass shows the rank line and the run numbers in tabular figures (RET-09)", async ({
  page,
  context,
  baseURL,
}) => {
  await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  await mock(context, new URL(baseURL ?? "").origin, {
    streak: { current: 3, longest: 3, freezes: 0, lastPassDate: dateOf(today) },
    ranked: true,
  });
  await openDaily(page);
  await seedDailyPasses(page, [today]);
  // The app moved the URL to /daily/{n}; open /daily again to read the saved passes.
  await openDaily(page);
  await expect(page.locator("[data-daily-rank]")).toHaveText("Rank 41 of 1,203 · top 4%");
  await expect(page.locator(".daily-run").first()).toHaveText(
    "Score 812 · 16 USD/mo · p99 68 ms · 3 parts",
  );
  // The app replaces the score row when the account reply arrives.
  await expect
    .poll(() =>
      page
        .locator(".daily-run")
        .first()
        .evaluate((element) => {
          // WebKit reports the value in the font-variant shorthand.
          const style = getComputedStyle(element);
          return style.fontVariantNumeric || style.fontVariant;
        }),
    )
    .toContain("tabular-nums");
  // The pinned own row joins the table; its columns line up with the others.
  const rows = page.locator(".daily-table tbody tr");
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(1)).toContainText("16 USD/mo");
  await expect(rows.nth(1)).toContainText("2:14");
  const edges = await rows.evaluateAll((items) =>
    items.map((row) => (row.lastElementChild as HTMLElement).getBoundingClientRect().right),
  );
  expect(new Set(edges.map(Math.round)).size).toBe(1);
  // Stars are three pads, not text glyphs.
  await expect(page.locator("[data-daily-result] .daily-stars svg")).toHaveCount(3);
  expect(await page.locator(".daily-page").textContent()).not.toContain("★");
});

test("the Daily fits phones with 44 px targets and one filled button", async ({
  page,
  context,
  baseURL,
  isMobile,
}, info) => {
  test.skip(!isMobile, "Touch layout.");
  await mock(context, new URL(baseURL ?? "").origin);
  await openDaily(page);
  const result = await page.evaluate(() => {
    const shown = (element: Element) => {
      const box = element.getBoundingClientRect();
      return box.width > 0 && box.height > 0;
    };
    return {
      sideways: document.documentElement.scrollWidth > innerWidth,
      small: [...document.querySelectorAll("main a, main button")]
        .filter(shown)
        .filter((element) => {
          const box = element.getBoundingClientRect();
          return box.height < 44 || box.width < 44;
        })
        .map((element) => element.textContent?.trim()),
      filled: [...document.querySelectorAll("main .btn-primary")].filter(shown).length,
    };
  });
  expect(result).toEqual({ sideways: false, small: [], filled: 1 });
  if (info.project.name !== "mobile-chromium") return;
  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
    for (const colorScheme of ["dark", "light"] as const) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      await expect(page.locator("html")).toHaveAttribute(
        "data-theme",
        colorScheme === "dark" ? "oxblood" : "white-mask",
      );
      await page.locator(".daily-about a").scrollIntoViewIfNeeded();
      await expect(page.locator("[data-service-notice]")).toBeHidden();
      await page.screenshot({
        scale: "css",
        path: info.outputPath(`daily-${width}-${colorScheme}.png`),
      });
    }
  }
});
