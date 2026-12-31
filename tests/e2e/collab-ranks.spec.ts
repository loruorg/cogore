import AxeBuilder from "@axe-core/playwright";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";

// /ranks (COL-01, RET-08) with a mocked API: tabs, histograms with the "You" bin, a
// shared rank, the pinned row, and the plain states (error, empty, guest, JS off).

test.use({ serviceWorkers: "block" });
const userId = "00000000-0000-7000-8000-00000000000a";
const user = {
  id: userId,
  handle: "ana",
  displayName: "Ana",
  email: "ana@example.test",
  emailVerified: true,
  hasPasskeys: false,
  locale: "en",
  mfaEnabled: false,
  publicProfile: false,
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
const entry = (rank: number, handle: string, score: number, id = `user-${handle}`) => ({
  rank,
  userId: id,
  handle,
  score,
  submittedAt: "2026-10-12T08:00:00Z",
  highlightEligible: true,
});
const items = [
  entry(1, "mira", 12),
  entry(2, "lin", 16),
  entry(2, "oskar", 16),
  entry(4, "an_unusually_long_handle_for_a_player", 20),
];
const me = entry(9, "ana", 40, userId);
const histograms = {
  levelRef: "x",
  updatedAt: "2026-10-12T00:00:00Z",
  cost: [
    { lower: 8, upper: 16, count: 3 },
    { lower: 32, upper: 64, count: 9 },
  ],
  p99: [{ lower: 64, upper: 128, count: 20 }],
  parts: [
    { lower: 3, upper: 4, count: 18 },
    { lower: 5, upper: 6, count: 2 },
  ],
};

type Board = { status: number; body?: unknown };
async function mock(
  context: BrowserContext,
  options: { signedIn: boolean; board?: (scope: string) => Board },
) {
  if (options.signedIn)
    await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const request = route.request();
      const origin = request.headers().origin ?? "*";
      const cors = {
        "access-control-allow-origin": origin,
        "access-control-allow-credentials": "true",
        "access-control-allow-headers": "content-type,x-cogore-csrf",
      };
      if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      const where = new URL(request.url()).pathname;
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (where === "/v1/me")
        return options.signedIn ? json(200, user) : json(401, { detail: "No session." });
      if (where.startsWith("/v1/leaderboards/")) {
        const scope = decodeURIComponent(where.split("/").pop() ?? "");
        const answer = options.board?.(scope) ?? {
          status: 200,
          body: {
            scope,
            period: "all",
            items,
            nextCursor: null,
            me: options.signedIn ? me : null,
          },
        };
        return json(answer.status, answer.body ?? { detail: "Failed." });
      }
      if (/^\/v1\/levels\/[^/]+\/histograms$/.test(where)) return json(200, histograms);
      return json(404, { detail: "Not found." });
    },
  );
}

async function noSideScroll(page: Page) {
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
  ).toBeLessThanOrEqual(0);
}

for (const colorScheme of ["dark", "light"] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme });
    test("ranks shows levels with histograms, a shared rank and the pinned row", async ({
      page,
      context,
    }) => {
      await mock(context, { signedIn: true });
      await page.goto("/ranks?tab=levels&metric=cost");
      await expect(page.getByRole("heading", { level: 1, name: "Ranks" })).toBeVisible();
      await expect(page.getByRole("tab", { name: "Levels" })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      const charts = page.getByRole("region", { name: "How players did on this level" });
      await expect(charts.locator("figure")).toHaveCount(3);
      // The player's best (40 USD/mo, from the pinned row) is in the 32 to 64 bin.
      await expect(
        charts.getByRole("img", { name: /Your best: 32 USD\/mo to 64 USD\/mo/ }),
      ).toBeVisible();
      const table = page.locator(".ranks-table");
      const pinned = table.locator("tbody.ranks-pinned tr");
      await expect(pinned).toContainText("ana");
      await expect(pinned).toContainText("40 USD/mo");
      // RET-08: two rows with rank 2 from the API show one shared rank.
      const shared = table.locator("tbody:not(.ranks-pinned) tr").filter({ hasText: "lin" });
      await expect(shared.locator(".ranks-rank")).toHaveText("=2, shared rank");
      await expect(
        table
          .locator("tbody:not(.ranks-pinned) tr")
          .filter({ hasText: "oskar" })
          .locator(".ranks-rank"),
      ).toHaveText("=2, shared rank");
      await noSideScroll(page);
      // Keyboard: arrows move between tabs, and the link keeps the view.
      await page.getByRole("tab", { name: "Levels" }).focus();
      await page.keyboard.press("ArrowRight");
      await expect(page.getByRole("tab", { name: "Duels" })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      await expect(page).toHaveURL(/tab=duels/);
      await expect(table.getByRole("columnheader", { name: "Rating" })).toBeVisible();
      await expect(page.locator("html")).toHaveAttribute(
        "data-theme",
        colorScheme === "dark" ? "oxblood" : "white-mask",
      );
      // The table rows enter in order after a tab change.
      await table.evaluate((node) =>
        Promise.all(node.getAnimations({ subtree: true }).map((motion) => motion.finished)).then(
          () => true,
        ),
      );
      const analysis = await new AxeBuilder({ page }).analyze();
      expect(
        analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
      ).toEqual([]);
    });
  });
}

test("ranks shows one plain line for errors, empty boards and guests", async ({
  page,
  context,
}) => {
  let fail = true;
  await mock(context, {
    signedIn: false,
    board: (scope) =>
      fail
        ? { status: 500 }
        : {
            status: 200,
            body: {
              scope,
              period: "all",
              items: scope.startsWith("daily:") ? [] : items,
              nextCursor: null,
              me: null,
            },
          },
  });
  await page.goto("/ranks");
  await expect(page.getByRole("tab", { name: "Daily" })).toHaveAttribute("aria-selected", "true");
  // The page-wide service notice can also be an alert here (the mocks fail other services).
  await expect(page.getByRole("alert").filter({ hasText: "Ranks could not load." })).toBeVisible();
  fail = false;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByText("No one has ranked yet. Be the first.")).toBeVisible();
  await expect(page.getByText("Sign in to see your rank.")).toHaveCount(0);
  await page.getByRole("tab", { name: "Duels" }).click();
  await expect(page.locator(".ranks-table")).toContainText("mira");
  await expect(page.getByText("Sign in to see your rank.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in", exact: true }).first()).toBeVisible();
  await noSideScroll(page);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("ranks shows a plain line and a link", async ({ page }) => {
    await page.goto("/ranks");
    await expect(page.getByRole("heading", { level: 1, name: "Ranks" })).toBeVisible();
    // Text and role queries skip <noscript>, so these use the CSS class.
    const line = page.locator(".ranks-noscript");
    await expect(line).toBeVisible();
    await expect(line).toContainText("Ranks load from the Cogore service.");
    await expect(line.locator("a")).toHaveAttribute("href", "/map");
    await expect(page.getByRole("tab")).toHaveCount(0);
  });
});
