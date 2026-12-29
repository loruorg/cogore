import { type BrowserContext, expect, type Page, test } from "@playwright/test";

// Profile (RET-11): the public HTML shows mastery states only; the owner's own view adds
// the percentages. The API fills the page shell; here a route fills it with the same
// markup as crates/api/src/handlers/profile_html.rs (its unit tests check the server
// side): the 40 core concepts as chips, each with its sub-concepts in a closed details.

test.use({ serviceWorkers: "block" });
const userId = "00000000-0000-7000-8000-000000000001";
const cores = [
  "latency",
  "capacity",
  "concurrency",
  "queueing",
  "bandwidth",
  "cost",
  "caching",
  "freshness",
  "data-placement",
  "load-balancing",
  "failure-domains",
  "async-work",
  "backpressure",
  "delivery",
  "idempotency",
  "retries",
  "deadlines",
  "availability",
  "replication",
  "consistency",
  "coordination",
  "transactions",
  "partitioning",
  "data-models",
  "indexing",
  "storage",
  "recovery",
  "observability",
  "deployment",
  "authentication",
  "authorization",
  "cryptography",
  "trust-boundaries",
  "data-pipelines",
  "model-quality",
  "inference",
  "distributed-compute",
  "memory-hierarchy",
  "propagation",
  "transport",
];
const fixed: Record<string, number> = {
  caching: 0.82,
  queueing: 0.44,
  sharding: 0,
  "cache-aside": 0.7,
  "negative-caching": 0,
};
const mastery = (id: string, index: number) => fixed[id] ?? [0.8, 0.3, 0][index % 3] ?? 0;
// A full board: 40 core concepts and their sub-concepts (none for authorization).
const subs = new Map(
  cores.map((core) => [
    core,
    core === "authorization"
      ? []
      : core === "caching"
        ? ["cache-aside", "negative-caching", "sharding", "cache-stampede"]
        : [1, 2, 3].map((n) => `${core}-part-${n}`),
  ]),
);
const concepts: [string, number][] = [...subs.entries()].flatMap(([core, items], index) => [
  [core, mastery(core, index)] as [string, number],
  ...items.map((id, n) => [id, mastery(id, index + n + 1)] as [string, number]),
]);
const masteryOf = new Map(concepts);
const state = (value: number) => (value >= 0.6 ? "mastered" : value > 0 ? "learning" : "unknown");
const word = { mastered: "Mastered", learning: "Learning", unknown: "Not yet learned" };
const title = (id: string) => id.replaceAll("-", " ");
const stateLine = (id: string) =>
  `${word[state(masteryOf.get(id) ?? 0)]}<span class="profile-percent" data-percent></span>`;
const board = cores
  .map((core) => {
    const items = subs.get(core) ?? [];
    const s = state(masteryOf.get(core) ?? 0);
    if (!items.length)
      return `<li class="profile-core"><div class="profile-footprint" data-mastery="${s}" data-concept="${core}"><div class="profile-concept-chip"><p class="profile-concept">${title(core)}</p><p class="profile-mastery">${stateLine(core)}</p></div></div></li>`;
    return `<li class="profile-core"><details class="profile-group"><summary class="profile-footprint" data-mastery="${s}" data-concept="${core}"><span class="profile-concept-chip"><span class="profile-concept">${title(core)}</span> <span class="profile-chip-foot"><span class="profile-mastery">${stateLine(core)}</span> <span class="profile-count"><span class="sr-only">Sub-concepts: </span>${items.length}</span></span></span></summary><ul class="profile-subs" role="list">${items
      .map(
        (id) =>
          `<li class="profile-footprint" data-mastery="${state(masteryOf.get(id) ?? 0)}" data-concept="${id}"><p class="profile-concept">${title(id)}</p><p class="profile-mastery">${stateLine(id)}</p></li>`,
      )
      .join("")}</ul></details></li>`;
  })
  .join("");
const body = `<header class="profile-header"><div class="profile-who"><h1>ana</h1><p class="profile-display">Ana</p><p class="profile-member">Member since <time datetime="2026-03-01">2026-03-01</time></p></div><div class="profile-rev"><p>REV</p><p class="profile-rev-letter">C</p></div></header><section aria-labelledby="profile-concepts"><h2 id="profile-concepts">Concept board</h2><ul class="profile-concepts" role="list">${board}</ul></section><section aria-labelledby="profile-stats"><h2 id="profile-stats">Stats</h2><dl class="profile-stats"><div><dt>Levels passed</dt><dd>12</dd></div></dl></section>`;
const data = JSON.stringify({
  id: userId,
  handle: "ana",
  words: {
    share: "Share profile",
    unavailable: "This profile is not public.",
    retry: "Retry",
    checking: "Checking profile access…",
  },
});
const progression = {
  xp: 1200,
  rev: "C",
  worldsPassed: 2,
  concepts: concepts.map(([conceptId, mastery]) => ({
    conceptId,
    mastery,
    updatedAt: "2026-10-01T00:00:00Z",
  })),
  reviewQueue: [],
  marks: [],
  stats: { levelsPassed: 12, stars: 30, dailyPasses: 20, duelWins: 0, duelLosses: 0 },
  streak: { current: 12, longest: 20, freezes: 1, lastPassDate: "2026-10-11" },
};

async function shell(page: Page): Promise<string | null> {
  for (const path of ["/u", "/u.html"]) {
    const response = await page.request.get(path);
    const html = response.ok() ? await response.text() : "";
    if (html.includes("<!--COGORE_PROFILE_BODY-->")) return html;
  }
  return null;
}

async function openProfile(page: Page, context: BrowserContext, owner: boolean) {
  const html = await shell(page);
  test.skip(!html, "This server has no profile page shell.");
  if (owner)
    await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  await context.route("**/u/ana", (route) =>
    route.fulfill({
      contentType: "text/html",
      body: (html ?? "")
        .replaceAll("COGORE_PROFILE_TITLE", "ana · Public profile")
        .replaceAll("COGORE_PROFILE_DESCRIPTION", "ana on Cogore.")
        .replace("<!--COGORE_PROFILE_BODY-->", body)
        .replace("COGORE_PROFILE_DATA", data),
    }),
  );
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const where = new URL(route.request().url()).pathname;
      const origin = new URL(page.url() || "http://localhost").origin;
      const headers = {
        "access-control-allow-origin": route.request().headers().origin ?? origin,
        "access-control-allow-credentials": "true",
        "access-control-allow-headers": "content-type,x-cogore-csrf",
      };
      if (route.request().method() === "OPTIONS") return route.fulfill({ status: 204, headers });
      const json = (status: number, value: unknown) =>
        route.fulfill({ status, headers, json: value });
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
      if (where === "/v1/me" && owner)
        return json(200, {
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
        });
      if (where === "/v1/me/progression" && owner) return json(200, progression);
      return json(owner ? 404 : 401, { detail: "Not in this test." });
    },
  );
  await page.goto("/u/ana");
  await expect(page.getByRole("heading", { name: "ana", exact: true })).toBeVisible();
}

test("the public profile shows mastery states and no percentage (RET-11)", async ({
  page,
  context,
}) => {
  await openProfile(page, context, false);
  await expect(page.locator(".profile-actions")).toBeVisible();
  const board = page.locator(".profile-concepts");
  await expect(board.locator('[data-concept="caching"] .profile-mastery')).toHaveText("Mastered");
  await expect(board.locator('[data-concept="queueing"] .profile-mastery')).toHaveText("Learning");
  await expect(board.locator('[data-concept="sharding"] .profile-mastery')).toHaveText(
    "Not yet learned",
  );
  expect(await page.locator("#profile-initial").textContent()).not.toContain("%");
  await expect(page.getByText("Only you see the percentages.")).toHaveCount(0);
});

test("the board shows core concepts; sub-concepts open from their chip", async ({
  page,
  context,
}) => {
  await openProfile(page, context, false);
  const board = page.locator(".profile-concepts");
  await expect(board.locator(":scope > li")).toHaveCount(40);
  await expect(board.locator("details.profile-group")).toHaveCount(39);
  await expect(board.locator("details.profile-group[open]")).toHaveCount(0);
  const caching = board.locator('summary[data-concept="caching"]');
  await expect(caching).toHaveAccessibleName("caching Mastered Sub-concepts: 4");
  const sub = board.locator('[data-concept="cache-aside"]');
  await expect(sub).toBeHidden();
  await caching.click();
  await expect(sub).toBeVisible();
  await expect(sub.locator(".profile-mastery")).toHaveText("Mastered");
  await caching.click();
  await expect(sub).toBeHidden();
});

test("the owner's own view adds the percentages (RET-11)", async ({ page, context }) => {
  await openProfile(page, context, true);
  const board = page.locator(".profile-concepts");
  await expect(board.locator('[data-concept="caching"] .profile-mastery')).toHaveText(
    "Mastered · 82%",
  );
  await expect(board.locator('[data-concept="sharding"] .profile-mastery')).toHaveText(
    "Not yet learned · 0%",
  );
  await expect(page.getByText("Only you see the percentages.")).toBeVisible();
  // Every concept, core and sub, gets its number, also inside a closed group.
  await expect(board.locator('[data-concept="cache-aside"] .profile-mastery')).toHaveText(
    "Mastered · 70%",
  );
  const filled = await board
    .locator("[data-percent]")
    .evaluateAll((slots) => slots.filter((slot) => slot.textContent?.endsWith("%")).length);
  expect(filled).toBe(concepts.length);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });

  test("the server HTML is the whole profile and fits the screen", async ({ page, context }) => {
    await openProfile(page, context, false);
    await expect(page.getByRole("heading", { name: "Concept board" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    // A full board of 160 concepts stays short on a phone: the groups are closed.
    expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeLessThan(3000);
    const sub = page.locator('[data-concept="cache-aside"]');
    await expect(sub).toBeHidden();
    await page.locator('summary[data-concept="caching"]').click();
    await expect(sub).toBeVisible();
  });
});
