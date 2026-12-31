import { randomUUID } from "node:crypto";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { finishEmailSignIn, startEmail } from "./support/auth";
import { closeCoreReport, submitCoreLevel } from "./support/core-levels";
import { waitForControl } from "./support/offline-origin";
import {
  openPathCore,
  type PathCoreLevel,
  pathCoreFixture,
  pathWrongEstimate,
  setPathEstimate,
  setPathOrder,
  setPathTune,
} from "./support/path-core";

type SubmittedRun = Record<string, unknown>;
async function signIn(page: Page) {
  await page.goto("/settings");
  const email = `path-${randomUUID()}@example.test`;
  const signIn = await startEmail(page, email);
  await finishEmailSignIn(page, signIn.code);
  await expect(signIn.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  await waitForControl(page);
  const response = await page.context().request.get("http://localhost:8081/v1/me/progression");
  expect(response.status()).toBe(200);
  const initial = await response.json();
  expect(initial.worldsPassed).toBe(0);
  expect(initial.stats.levelsPassed).toBe(0);
  expect(initial.stats.stars).toBe(0);
  expect(initial.xp).toBe(0);
  expect(initial.concepts.every((row: { mastery: number }) => row.mastery === 0)).toBe(true);
}
async function checkedUpload(page: Page, id: PathCoreLevel, pass: boolean) {
  const uploaded = page.waitForResponse(
    (response) =>
      response.url().endsWith("/v1/runs") &&
      response.request().method() === "POST" &&
      response.request().postDataJSON()?.levelRef === id,
  );
  await submitCoreLevel(page, pass);
  const response = await uploaded;
  expect(response.status()).toBe(201);
  const result = await response.json();
  expect(result.verified).toBe(true);
  expect(result.report.pass).toBe(pass);
  const body = response.request().postDataJSON() as SubmittedRun;
  expect(result.report).toEqual(body.clientReport);
  expect(body).not.toHaveProperty("lab");
  expect(body).not.toHaveProperty("checkpoints");
  expect(body).not.toHaveProperty("editLog");
  if (body.pathSelection !== undefined) expect(result.pathSelection).toEqual(body.pathSelection);
  const idempotencyKey = response.request().headers()["idempotency-key"];
  expect(idempotencyKey).toBeTruthy();
  await closeCoreReport(page);
  return { body, id: result.id as string, idempotencyKey, result };
}
async function checkedLearning(page: Page, id: PathCoreLevel, report: Record<string, unknown>) {
  const response = await page.context().request.get("http://localhost:8081/v1/me/progression");
  expect(response.status()).toBe(200);
  const progress = await response.json();
  const level = pathCoreFixture(id);
  expect(progress.worldsPassed).toBe(1);
  expect(progress.stats.levelsPassed).toBe(1);
  expect(progress.stats.stars).toBe(report.stars);
  expect(progress.xp).toBe(50 * level.difficulty + 25 * (Number(report.stars) - 1));
  expect(progress.rev).toBe("A");
  expect(progress.reviewQueue).toEqual([]);
  const learned = new Set(level.concepts as string[]);
  for (const concept of learned) {
    const row = progress.concepts.find((item: { conceptId: string }) => item.conceptId === concept);
    expect(row).toBeTruthy();
    // These tests complete within two minutes. Retain the real 30-day decay.
    expect(row.mastery).toBeGreaterThanOrEqual(2 ** (-120 / (30 * 86400)));
    expect(row.mastery).toBeLessThanOrEqual(1);
  }
  for (const row of progress.concepts) {
    if (!learned.has(row.conceptId)) expect(row.mastery).toBe(0);
  }
}
async function checkedRanks(page: Page, id: PathCoreLevel, report: Record<string, unknown>) {
  await checkedLearning(page, id, report);
  // New accounts start private (no ranks). Opt in, as the privacy settings do.
  const optIn = await page.context().request.patch("http://localhost:8081/v1/me", {
    headers: { Origin: new URL(page.url()).origin, "X-Cogore-CSRF": "1" },
    data: { showOnLeaderboards: true },
  });
  expect(optIn.status()).toBe(200);
  const accountResponse = await page.context().request.get("http://localhost:8081/v1/me");
  expect(accountResponse.status()).toBe(200);
  const actor = await accountResponse.json();
  expect(actor.showOnLeaderboards).toBe(true);
  for (const [metric, field] of [
    ["cost", "costUsdMonth"],
    ["p99", "p99Ms"],
    ["parts", "parts"],
  ] as const) {
    const response = await page
      .context()
      .request.get(`http://localhost:8081/v1/leaderboards/level:${id}:${metric}`);
    expect(response.status()).toBe(200);
    const ranks = await response.json();
    const row = ranks.items.find((item: { userId: string }) => item.userId === actor.id);
    expect(row).toBeTruthy();
    expect(row.score).toBe(report[field]);
    expect(ranks.me.userId).toBe(actor.id);
    expect(ranks.me.score).toBe(report[field]);
  }
}
async function rejected(
  context: BrowserContext,
  page: Page,
  body: SubmittedRun,
  status: 400 | 409,
  code: string,
) {
  const response = await context.request.post("http://localhost:8081/v1/runs", {
    headers: {
      Origin: new URL(page.url()).origin,
      "X-Cogore-CSRF": "1",
      "Idempotency-Key": randomUUID(),
    },
    data: body,
  });
  expect(response.status()).toBe(status);
  expect((await response.json()).code).toBe(code);
}
async function rejectForeignInput(
  context: BrowserContext,
  page: Page,
  id: PathCoreLevel,
  valid: SubmittedRun,
) {
  const foreign = structuredClone(valid);
  const board = foreign.board as { parts: { type: string }[] };
  expect(board.parts.length).toBeGreaterThan(0);
  const first = board.parts[0];
  if (!first) throw new Error("The submitted Path board is empty.");
  first.type = "cache.redis";
  await rejected(context, page, foreign, 400, "request.invalid");
  const lab = structuredClone(pathCoreFixture(id).lab);
  lab.source.physics.sha256 = "0".repeat(64);
  await rejected(context, page, { ...valid, lab }, 400, "request.invalid");
}
for (const id of ["metal-01", "light-01"] as const) {
  test(`the API verifies ${id} and rejects old reports for missing or wrong answers`, async ({
    page,
    context,
  }) => {
    test.setTimeout(120_000);
    await signIn(page);
    await openPathCore(page, id);
    const level = pathCoreFixture(id);
    await setPathEstimate(page, id, pathWrongEstimate[id]);
    await checkedUpload(page, id, false);
    await setPathEstimate(page, id, level.estimate.answer);
    const { body: valid, result } = await checkedUpload(page, id, true);
    await checkedRanks(page, id, result.report);
    expect(valid.answer).toEqual({
      type: "estimate",
      value: level.estimate.answer,
      unit: level.estimate.unit,
    });
    for (const answer of [
      null,
      { type: "estimate", value: level.estimate.answer, unit: "seconds" },
      { type: "estimate", value: pathWrongEstimate[id], unit: level.estimate.unit },
    ]) {
      await rejected(context, page, { ...valid, answer }, 409, "run.verify_mismatch");
    }
    await rejectForeignInput(context, page, id, valid);
  });
}
test("the API grades all Fabric choices and rejects a foreign board or Path resource", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signIn(page);
  await openPathCore(page, "fabric-03");
  const words = pathCoreFixture("fabric-03", true);
  let valid: SubmittedRun | undefined;
  for (const option of ["pipeline", "offload", "tensor"]) {
    await page.getByRole("radio", { name: words.options[option], exact: true }).check();
    const uploaded = await checkedUpload(page, "fabric-03", option === "tensor");
    valid = uploaded.body;
    if (option === "tensor") await checkedRanks(page, "fabric-03", uploaded.result.report);
    expect(valid.answer).toEqual({ type: "choose", option });
  }
  if (!valid) throw new Error("The Fabric submission is missing.");
  await rejected(context, page, { ...valid, answer: null }, 409, "run.verify_mismatch");
  await rejectForeignInput(context, page, "fabric-03", valid);
});
test("the API verifies the measured Light order and rejects a changed answer", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signIn(page);
  await openPathCore(page, "light-02");
  const level = pathCoreFixture("light-02");
  await setPathOrder(page, [...level.orderPuzzle.solution].reverse());
  await checkedUpload(page, "light-02", false);
  await setPathOrder(page, level.orderPuzzle.solution);
  const { body: valid, result } = await checkedUpload(page, "light-02", true);
  await checkedRanks(page, "light-02", result.report);
  expect(valid.answer).toEqual({ type: "order", steps: level.orderPuzzle.solution });
  await rejected(
    context,
    page,
    { ...valid, answer: { type: "order", steps: [...level.orderPuzzle.solution].reverse() } },
    409,
    "run.verify_mismatch",
  );
  await rejected(context, page, { ...valid, answer: null }, 409, "run.verify_mismatch");
  await rejectForeignInput(context, page, "light-02", valid);
});
test("the API verifies both Light Tune designs and rejects unknown or altered controls", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signIn(page);
  await openPathCore(page, "light-07");
  await setPathTune(page, 1000, 1);
  const { body: failed } = await checkedUpload(page, "light-07", false);
  await setPathTune(page, 3000, 1);
  const { body: reference, result: referenceResult } = await checkedUpload(page, "light-07", true);
  await checkedRanks(page, "light-07", referenceResult.report);
  expect(reference.pathSelection).toEqual({
    controls: [
      { kind: "distance", controlId: "distance", valueUm: 3_000_000_000_000 },
      { kind: "routeFactor", controlId: "fiberFactor", valuePpm: 1_000_000 },
    ],
  });
  await setPathTune(page, 1500, 1.35);
  const { body: valid, id, idempotencyKey, result } = await checkedUpload(page, "light-07", true);
  expect(valid.pathSelection).toEqual({
    controls: [
      { kind: "distance", controlId: "distance", valueUm: 1_500_000_000_000 },
      { kind: "routeFactor", controlId: "fiberFactor", valuePpm: 1_350_000 },
    ],
  });
  const storedResponse = await context.request.get(`http://localhost:8081/v1/runs/${id}`);
  expect(storedResponse.status()).toBe(200);
  const stored = await storedResponse.json();
  expect(stored.pathSelection).toEqual(valid.pathSelection);
  if (!idempotencyKey) throw new Error("The UI submission needs its idempotency key.");
  const repeatedResponse = await context.request.post("http://localhost:8081/v1/runs", {
    headers: {
      Origin: new URL(page.url()).origin,
      "X-Cogore-CSRF": "1",
      "Idempotency-Key": idempotencyKey,
    },
    data: valid,
  });
  expect(repeatedResponse.status()).toBe(201);
  const repeated = await repeatedResponse.json();
  expect(repeated).toEqual(result);
  expect(repeated.id).toBe(id);
  expect(repeated.pathSelection).toEqual(valid.pathSelection);
  await checkedLearning(page, "light-07", result.report);
  await rejected(
    context,
    page,
    { ...valid, board: failed.board, pathSelection: failed.pathSelection },
    409,
    "run.verify_mismatch",
  );
  await rejected(context, page, { ...valid, pathSelection: null }, 400, "request.invalid");
  await rejected(
    context,
    page,
    {
      ...valid,
      pathSelection: {
        controls: [{ kind: "distance", controlId: "unknown", valueUm: 1_500_000_000_000 }],
      },
    },
    400,
    "request.invalid",
  );
  await rejectForeignInput(context, page, "light-07", valid);
});
