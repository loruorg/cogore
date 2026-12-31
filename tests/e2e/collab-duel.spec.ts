import AxeBuilder from "@axe-core/playwright";
import {
  type BrowserContext,
  expect,
  type Page,
  test,
  type WebSocketRoute,
} from "@playwright/test";
import source from "../../packages/content/levels/signal/signal-01.json" with { type: "json" };

// /duel (COL-01) with a mocked API and a mocked duel socket: guest line, lobby, queue
// and cancel, the match status bar, and the result in one shared grid.

test.use({ serviceWorkers: "block" });
const userId = "00000000-0000-7000-8000-00000000000a";
const rival = "00000000-0000-7000-8000-00000000000b";
const duelId = "0190a000-0000-7000-8000-000000000001";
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
const board = source.given;
const duel = (patch: Record<string, unknown> = {}) => ({
  id: duelId,
  levelRef: "signal-01",
  mode: "live",
  phase: "finished",
  ratingStatus: "rated",
  status: "finished",
  isGhost: false,
  winnerId: userId,
  startedAt: "2026-10-11T18:00:00Z",
  endsAt: "2026-10-11T18:04:00Z",
  myBoardId: "duel-board-1",
  // COL-01: duel runs use this decimal seed (required in the Duel object).
  practiceSeed: "4242",
  players: [
    { userId, handle: "ana", ratingBefore: 1500, ratingAfter: 1514, score: 812 },
    { userId: rival, handle: "mira", ratingBefore: 1532, ratingAfter: 1518, score: 744 },
  ],
  ...patch,
});

async function mock(context: BrowserContext, signedIn: boolean) {
  const calls: string[] = [];
  if (signedIn)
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
        "access-control-allow-methods": "GET,POST,DELETE",
      };
      if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      const where = new URL(request.url()).pathname;
      calls.push(`${request.method()} ${where}`);
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (where === "/v1/me")
        return signedIn ? json(200, user) : json(401, { detail: "No session." });
      if (where === "/v1/me/duels") return json(200, { items: [duel()], nextCursor: null });
      if (where === "/v1/duels/queue" && request.method() === "POST")
        return json(202, {
          ticket: "test-ticket",
          expiresAt: new Date(Date.now() + 600_000).toISOString(),
          url: `${new URL(request.url()).origin.replace(/^http/, "ws")}/v1/duel`,
        });
      if (where === "/v1/duels/queue") return route.fulfill({ status: 204, headers: cors });
      if (where === `/v1/duels/${duelId}`) return json(200, duel());
      if (where === `/v1/duels/${duelId}/replay`)
        return json(200, {
          duelId,
          burnInSeed: "7",
          players: [userId, rival].map((id) => ({
            userId: id,
            replay: {
              runId: `run-${id}`,
              levelRef: "signal-01",
              seed: "1",
              durationMs: 1000,
              injectedEvents: [],
              frames: [{ atMs: 900, board }],
            },
          })),
        });
      return json(404, { detail: "Not found." });
    },
  );
  return calls;
}

async function duelSocket(context: BrowserContext) {
  const sockets: WebSocketRoute[] = [];
  await context.routeWebSocket(/\/v1\/duel(\?|$)/, (ws) => {
    sockets.push(ws);
    ws.send(JSON.stringify({ type: "state", data: { serverTime: new Date().toISOString() } }));
    ws.send(
      JSON.stringify({
        type: "queued",
        data: { rating_window: 200, queued_at: new Date().toISOString() },
      }),
    );
  });
  return sockets;
}

async function noSideScroll(page: Page) {
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
  ).toBeLessThanOrEqual(0);
}

test("a guest sees one line and a sign-in action", async ({ page, context }) => {
  await mock(context, false);
  await page.goto("/duel");
  await expect(page.getByRole("heading", { level: 1, name: "Duel" })).toBeVisible();
  await expect(page.getByText("Duels need an account.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
});

for (const colorScheme of ["dark", "light"] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme });
    test("a player queues, cancels, plays a match and reads the result", async ({
      page,
      context,
    }) => {
      const calls = await mock(context, true);
      const sockets = await duelSocket(context);
      await page.goto("/duel");
      await expect(page.getByText("Rating 1,514")).toBeVisible();
      await expect(page.getByRole("link", { name: /mira/ })).toBeVisible();
      // Queue, then cancel.
      await page.getByRole("button", { name: "Find a duel" }).click();
      await expect(page.getByText("Looking within ±200")).toBeVisible();
      await page.getByRole("button", { name: "Cancel" }).click();
      await expect(page.getByRole("button", { name: "Find a duel" })).toBeVisible();
      await expect.poll(() => calls.includes("DELETE /v1/duels/queue")).toBe(true);
      // Queue again and get a match.
      await page.getByRole("button", { name: "Find a duel" }).click();
      await expect(page.getByText("Looking within ±200")).toBeVisible();
      await expect.poll(() => sockets.length).toBe(2);
      const socket = sockets[1] as WebSocketRoute;
      const building = duel({
        status: "building",
        phase: "building",
        winnerId: null,
        endsAt: new Date(Date.now() + 20_000).toISOString(),
        players: duel().players.map((player) => ({ ...player, ratingAfter: null, score: null })),
      });
      socket.send(JSON.stringify({ type: "matched", data: building }));
      socket.send(
        JSON.stringify({
          type: "meters",
          data: { playerId: rival, partCount: 6, sloPasses: { p99: true } },
        }),
      );
      const status = page.getByRole("region", { name: "Duel status" });
      await expect(status).toContainText("You");
      await expect(status).toContainText("mira");
      await expect(status).toContainText("Parts: 6");
      // The last 30 seconds change the timer tone (no flashing).
      await expect(status.locator(".duel-timer")).toHaveClass(/duel-timer-late/);
      await noSideScroll(page);
      // The server finishes the duel.
      socket.send(JSON.stringify({ type: "finished", data: duel() }));
      await expect(page.getByRole("heading", { name: "You won" })).toBeVisible();
      await expect(page).toHaveURL(new RegExp(`id=${duelId}`));
      await expect(page.getByText("Rating 1,500 to 1,514 (+14)")).toBeVisible();
      const sides = page.locator(".duel-side");
      await expect(sides).toHaveCount(2);
      await expect(page.getByRole("img", { name: "Final board of mira" })).toBeVisible();
      // One shared grid: on wide screens the rows line up across both columns.
      // The two cards enter one after the other (a short rise), so read the rows after it ends.
      await sides.evaluateAll((nodes) =>
        Promise.all(
          nodes.flatMap((node) => node.getAnimations()).map((motion) => motion.finished),
        ).then(() => true),
      );
      const rows = await sides.evaluateAll((nodes) =>
        nodes.map((node) =>
          [...node.querySelectorAll(".duel-side-row")].map((row) =>
            Math.round(row.getBoundingClientRect().top),
          ),
        ),
      );
      const wide = (page.viewportSize()?.width ?? 0) >= 640;
      if (wide) expect(rows[0]).toEqual(rows[1]);
      await noSideScroll(page);
      await expect(page.locator("html")).toHaveAttribute(
        "data-theme",
        colorScheme === "dark" ? "oxblood" : "white-mask",
      );
      const analysis = await new AxeBuilder({ page }).analyze();
      expect(
        analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
      ).toEqual([]);
    });
  });
}

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("duel shows a plain line and a link", async ({ page }) => {
    await page.goto("/duel");
    await expect(page.getByRole("heading", { level: 1, name: "Duel" })).toBeVisible();
    // Text and role queries skip <noscript>, so these use the CSS class.
    const line = page.locator(".collab-noscript");
    await expect(line).toBeVisible();
    await expect(line).toContainText("Duels need the Cogore service");
    await expect(line.locator("a")).toHaveAttribute("href", "/map");
  });
});
