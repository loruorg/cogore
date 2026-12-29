import { randomUUID } from "node:crypto";
import { expect, type Page, test } from "@playwright/test";
import { finishEmailSignIn, startEmail } from "./support/auth";
import { openBoardParts } from "./support/c-board";
import {
  addCacheNode,
  cacheLevel,
  closeCoreReport,
  incidentLevel,
  openCoreLevel,
  repairIncident,
  setCacheAlgorithm,
  shardLevel,
  shardWords,
  submitCoreLevel,
} from "./support/core-levels";
import { newestRunUpload } from "./support/d-account";

const report = (page: Page) => page.locator(".play-report");

/** Puzzles grade on "Check answer". A tune level grades on Run once its goals are met. */
async function verify(page: Page, level: string, action?: () => Promise<void>) {
  const uploaded = page.waitForResponse(
    (response) =>
      response.url().endsWith("/v1/runs") &&
      response.request().method() === "POST" &&
      response.request().postDataJSON()?.levelRef === level,
  );
  if (action) {
    await action();
    await expect(page.getByText("All goals met. Press Run.", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Run", exact: true }).click();
  } else await page.getByRole("button", { name: "Check answer", exact: true }).click();
  // The heading also shows the solve time ("Correct 0:00").
  await expect(report(page).getByRole("heading", { level: 2 })).toHaveText(
    action ? /^Passed\b/ : /^Correct\b/,
    { timeout: 30_000 },
  );
  const response = await uploaded;
  expect(response.status()).toBe(201);
  expect((await response.json()).verified).toBe(true);
  await expect(page.getByRole("status", { name: "Progress sync" })).toHaveText("Progress synced.");
  return response.request().postDataJSON();
}

test("signed-in puzzle answers and trace changes are verified by the real API", async ({
  page,
}) => {
  test.setTimeout(60_000);
  const email = `play-${randomUUID()}@example.test`;
  await page.goto("/settings");
  const signIn = await startEmail(page, email);
  await finishEmailSignIn(page, signIn.code);
  await expect(signIn.sheet).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);

  await page.goto("/play/signal-05");
  await page.getByRole("spinbutton", { name: "Your estimate (hosts)" }).fill("3");
  const estimate = await verify(page, "signal-05");
  expect(estimate.answer).toEqual({ type: "estimate", value: 3, unit: "hosts" });
  expect(estimate.seed).toMatch(/^\d+$/);

  await page.goto("/play/signal-08");
  await page.getByRole("radio", { name: "Three small servers", exact: true }).check();
  const choice = await verify(page, "signal-08");
  expect(choice.answer).toEqual({ type: "choose", option: "three-small" });

  await page.goto("/play/wire-12");
  await expect(page.getByRole("application", { name: "System board" })).toBeVisible();
  await openBoardParts(page);
  await page
    .getByRole("complementary", { name: "Board parts" })
    .getByRole("button", { name: / to API server/ })
    .click();
  const trace = page.getByRole("region", { name: "Trace settings" });
  for (const [name, value] of [
    ["Max connections", "6"],
    ["Idle timeout", "60000"],
  ] as const) {
    const field = trace.getByRole("spinbutton", { name, exact: true });
    await field.fill(value);
    await field.press("Tab");
    await expect(field).toHaveValue(value);
  }
  await page.getByRole("button", { name: "Close settings" }).click();
  await openBoardParts(page);
  await page
    .getByRole("complementary", { name: "Board parts" })
    .getByRole("button", { name: /^API server \d connections$/ })
    .click();
  // The inspector shows the knobs of this level first, with no "More settings" step.
  const api = page.getByRole("region", { name: "API server settings" });
  const compression = api.getByRole("spinbutton", { name: "Compression level", exact: true });
  // The trace changes alone do not pass. This last change meets the goals, and Run
  // records the scored run.
  const tune = await verify(page, "wire-12", async () => {
    await compression.fill("4");
    await expect(compression).toHaveValue("4");
    await compression.press("Tab");
  });
  expect(tune.board.connections[0].pool.maxConnections).toBe(6);
  expect(tune.board.connections[0].pool.idleTimeoutMs).toBe(60000);
  expect(
    tune.board.parts.find((part: { id: string }) => part.id === "api").props.compressionLevel,
  ).toBe(4);

  const progress = await page.evaluate(async () =>
    (await fetch("http://localhost:8081/v1/me/progress", { credentials: "include" })).json(),
  );
  expect(progress.entries.map((entry: { levelRef: string }) => entry.levelRef)).toEqual(
    expect.arrayContaining(["signal-05", "signal-08", "wire-12"]),
  );
  let extra = 0;
  page.on("request", (request) => {
    if (request.method() === "POST" && request.url().endsWith("/v1/runs")) extra++;
  });
  await page.goto("/play/signal-05");
  await expect(page.getByRole("spinbutton", { name: "Your estimate (hosts)" })).toHaveValue("3");
  await page.getByRole("button", { name: "Check answer", exact: true }).click();
  await expect(report(page).getByRole("heading", { level: 2 })).toHaveText(/^Correct\b/);
  await expect(page.getByRole("status", { name: "Progress sync" })).toHaveText("Progress synced.");
  expect(extra).toBe(0);
});

test("the real API verifies shard choices, cache growth and the two-edit incident repair", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/settings");
  const signIn = await startEmail(page, `core-${randomUUID()}@example.test`);
  await finishEmailSignIn(page, signIn.code);
  await expect(signIn.sheet).not.toBeVisible();

  async function checkedRun<T>(levelRef: string, pass: boolean, edit?: () => Promise<T>) {
    // Check the upload for the scored run of the final board.
    let edited: T | undefined;
    const response = await newestRunUpload(page, levelRef, async () => {
      if (edit) edited = await edit();
      await submitCoreLevel(page, pass);
    });
    expect(response.status()).toBe(201);
    const result = await response.json();
    expect(result.verified).toBe(true);
    expect(result.report.pass).toBe(pass);
    if (pass) {
      await expect(page.getByRole("status", { name: "Progress sync" })).toHaveText(
        "Progress synced.",
      );
    }
    await closeCoreReport(page);
    return { request: response.request().postDataJSON(), report: result.report, edited };
  }

  await openCoreLevel(page, shardLevel.id);
  for (const option of shardLevel.choose.options as string[]) {
    await page.getByRole("radio", { name: shardWords.options[option], exact: true }).check();
    const result = await checkedRun(shardLevel.id, option === "hash");
    expect(result.request.answer).toEqual({ type: "choose", option });
  }
  await openCoreLevel(page, incidentLevel.id);
  const initial = await checkedRun(incidentLevel.id, false);
  expect(initial.report.edits).toBe(0);
  const repaired = await checkedRun(incidentLevel.id, true, () => repairIncident(page));
  expect(repaired.report.edits).toBe(2);
  expect(repaired.report.edits).toBeLessThanOrEqual(incidentLevel.limits.maxEdits);
  expect(
    repaired.request.board.connections.find((item: { id: string }) => item.id === "incidentCall")
      .timeoutMs,
  ).toBe(100);
  expect(
    repaired.request.board.connections.find((item: { id: string }) => item.id === "incidentReq1")
      .retries,
  ).toBe(0);
  await openCoreLevel(page, cacheLevel.id);
  const cacheInitial = await checkedRun(cacheLevel.id, false);
  expect(
    cacheInitial.report.targets.find(
      (target: { metric: string }) => target.metric === "cpuUtilization",
    ).measured,
  ).toBeGreaterThan(0.55);
  const cacheAdded = await checkedRun(cacheLevel.id, true, () => addCacheNode(page));
  const newNode = cacheAdded.edited;
  expect(cacheAdded.request.board.parts).toHaveLength(cacheLevel.given.parts.length + 1);
  expect(cacheAdded.request.board.parts.some((part: { id: string }) => part.id === newNode)).toBe(
    true,
  );
  expect(
    cacheAdded.report.targets.find((target: { metric: string }) => target.metric === "remappedKeys")
      .measured,
  ).toBeGreaterThan(0);
  expect(
    cacheAdded.report.targets.find((target: { metric: string }) => target.metric === "remappedKeys")
      .measured,
  ).toBeLessThanOrEqual(0.3);
  const modulo = await checkedRun(cacheLevel.id, false, () =>
    setCacheAlgorithm(page, "modulo_hash"),
  );
  expect(
    modulo.report.targets.find((target: { metric: string }) => target.metric === "remappedKeys")
      .measured,
  ).toBeGreaterThan(0.3);
});
