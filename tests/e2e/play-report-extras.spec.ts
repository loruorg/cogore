import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { closeOpenReport, scoredRun, selectOnBoard } from "./support/c-board";

// Play report extras with a mocked API: the practice note of a late Daily upload (RET-15),
// the online coach hint with "Show me" (JEV-12b, play.coach-hint) and the trace fields that
// a level link lock fixes (limits.linkLock).

test.use({ serviceWorkers: "block" });
// The API mocks need every request in the page, so the service worker is blocked. Act like
// a browser with no service worker support, so no "Some features could not start" notice.
test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => {
    delete (Navigator.prototype as { serviceWorker?: unknown }).serviceWorker;
  });
});

const userId = "00000000-0000-7000-8000-0000000000c1";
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
const coachHint = "Read the trace delay before you add parts.";

interface Call {
  method: string;
  path: string;
  body: unknown;
}

async function mock(
  context: BrowserContext,
  origin: string,
  options: { signedIn: boolean; practiceReason?: string },
) {
  const calls: Call[] = [];
  if (options.signedIn)
    await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  const cors = {
    "access-control-allow-origin": origin,
    "access-control-allow-credentials": "true",
    "access-control-allow-headers": "content-type,x-cogore-csrf,idempotency-key",
  };
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const request = route.request();
      const where = new URL(request.url()).pathname;
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      calls.push({ method: request.method(), path: where, body: request.postDataJSON() });
      if (where === "/v1/me")
        return options.signedIn ? json(200, user) : json(401, { detail: "No test session." });
      if (where === "/v1/runs" && request.method() === "POST") {
        const body = request.postDataJSON() as { clientReport: unknown };
        return json(201, {
          id: "00000000-0000-7000-8000-0000000000d1",
          report: body.clientReport,
          verified: true,
          stars: 3,
          percentiles: {},
          boardHash: "fixture",
          rank: null,
          practiceReason: options.practiceReason ?? null,
        });
      }
      if (where === "/v1/hints" && request.method() === "POST")
        return json(200, {
          hint: coachHint,
          source: "coach",
          concept: null,
          focusPartId: null,
          focusPartType: "svc.api.fast",
        });
      return json(404, { detail: "Not found." });
    },
  );
  return calls;
}

async function openLevel(page: Page, id: string) {
  await page.goto(`/play/${id}`);
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible({
    timeout: 30_000,
  });
}

test("a Daily pass uploaded after its day says it was saved as practice (RET-15)", async ({
  page,
  context,
  baseURL,
}) => {
  const calls = await mock(context, new URL(baseURL ?? "").origin, {
    signedIn: true,
    practiceReason: "day_ended",
  });
  await openLevel(page, "signal-05");
  await page.getByRole("spinbutton", { name: "Your estimate (hosts)", exact: true }).fill("3");
  const report = await scoredRun(page, true);
  await expect(report.locator(".report-sync")).toHaveText(
    "Uploaded after the day ended. Saved as practice.",
  );
  expect(calls.filter((call) => call.method === "POST" && call.path === "/v1/runs")).toHaveLength(
    1,
  );
});

test("an upload in time says the progress synced", async ({ page, context, baseURL }) => {
  await mock(context, new URL(baseURL ?? "").origin, { signedIn: true });
  await openLevel(page, "signal-05");
  await page.getByRole("spinbutton", { name: "Your estimate (hosts)", exact: true }).fill("3");
  const report = await scoredRun(page, true);
  await expect(report.locator(".report-sync")).toHaveText("Progress synced.");
});

test("play.coach-hint: a failed report shows the coach and Show me selects the part", async ({
  page,
  context,
  baseURL,
}) => {
  const calls = await mock(context, new URL(baseURL ?? "").origin, { signedIn: true });
  await openLevel(page, "wire-04");
  const report = await scoredRun(page, false);
  await report.evaluate((node) =>
    Promise.all(node.getAnimations().map((motion) => motion.finished)).then(() => true),
  );
  const coach = report.getByRole("region", { name: "Coach", exact: true });
  await expect(coach).toContainText(coachHint);
  const hints = calls.filter((call) => call.path === "/v1/hints");
  expect(hints).toHaveLength(1);
  // Part types and counts only, no labels; a signed-in player sends no bot proof.
  expect(hints[0]?.body).toMatchObject({
    levelRef: "wire-04",
    parts: expect.arrayContaining([{ partType: "svc.api.fast", count: 1 }]),
    tiersSeen: [],
    turnstile: null,
  });
  const show = coach.getByRole("button", { name: "Show me", exact: true });
  const box = await show.boundingBox();
  expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
  await show.click();
  await expect(page.locator(".play-report")).toHaveCount(0);
  await expect(page.locator("section.inspector")).toBeVisible();
  await expect(page.locator("section.inspector h2")).not.toHaveText(/^Trace/);
});

test("a guest asks the coach, passes the bot check, and gets the hint", async ({
  page,
  context,
  baseURL,
}) => {
  const calls = await mock(context, new URL(baseURL ?? "").origin, { signedIn: false });
  await openLevel(page, "wire-04");
  const report = await scoredRun(page, false);
  await report.evaluate((node) =>
    Promise.all(node.getAnimations().map((motion) => motion.finished)).then(() => true),
  );
  expect(calls.filter((call) => call.path === "/v1/hints")).toHaveLength(0);
  await report.getByRole("button", { name: "Ask the coach", exact: true }).click();
  await expect(report.getByRole("region", { name: "Coach", exact: true })).toContainText(coachHint);
  const hint = calls.find((call) => call.path === "/v1/hints");
  expect(hint?.body).toMatchObject({ levelRef: "wire-04", turnstile: expect.any(String) });
});

test("a level link lock fixes the latency and bandwidth of a given trace", async ({
  page,
  context,
  baseURL,
}) => {
  await mock(context, new URL(baseURL ?? "").origin, { signedIn: false });
  // No shipped level has a link lock yet: add one to wire-04 in the page data.
  await page.route("**/play/wire-04", async (route) => {
    const response = await route.fetch();
    const html = (await response.text()).replaceAll(
      "limits&quot;:[0,{",
      "limits&quot;:[0,{&quot;linkLock&quot;:[0,{&quot;props&quot;:[1,[[0,&quot;latency&quot;],[0,&quot;bandwidth&quot;]]],&quot;addedLinks&quot;:[0,false]}],",
    );
    await route.fulfill({ response, body: html });
  });
  await openLevel(page, "wire-04");
  await closeOpenReport(page);
  const trace = await selectOnBoard(page, { trace: "users-assets" });
  await expect(trace.getByText("The level fixes these link settings.")).toBeVisible();
  await expect(trace.getByRole("checkbox", { name: "Automatic latency" })).toBeDisabled();
  await expect(trace.getByRole("checkbox", { name: "Automatic bandwidth" })).toBeDisabled();
  await expect(trace.getByRole("spinbutton", { name: "Latency", exact: true })).toBeDisabled();
  // Other trace settings stay open.
  await expect(trace.getByRole("spinbutton", { name: "Retries", exact: true })).toBeEnabled();
});
