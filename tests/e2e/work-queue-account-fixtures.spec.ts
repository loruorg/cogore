import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { realpath } from "node:fs/promises";
import { isAbsolute, relative, resolve } from "node:path";
import { promisify } from "node:util";
import { expect, test } from "@playwright/test";
import {
  openQueue,
  queueMessages,
  queueStage,
  queueUrl,
  queueWords,
  startQueue,
  testQueue,
} from "./support/work-queue";
import {
  newQueueAccountDevice,
  passAccountQueueStages,
  queueAccountEvidence,
  queueAccountRows,
  queueApiUrl,
  queueCampaignSnapshot,
  queueSubmission,
  serverQueueProgress,
  serverQueueReplay,
  signInQueueWithoutGuestWork,
  syncQueueAccount,
  waitQueueSynced,
  watchQueueSubmissions,
  withoutQueueServiceWorker,
} from "./support/work-queue-account";

// These tests require explicit local test packs. They make no production-pack claim.
const fixture = process.env.COGORE_WORK_QUEUE_FIXTURE;
const messages = queueMessages();
test.use({ serviceWorkers: "block" });
test.beforeEach(async ({ context }) => withoutQueueServiceWorker(context));

async function historyPack(action: "reset" | "switch") {
  const requested = process.env.COGORE_WORK_QUEUE_HISTORY_CONTROL;
  if (!requested || !isAbsolute(requested))
    throw new Error("The history fixture needs an absolute local control script.");
  const script = await realpath(requested);
  const local = await realpath(resolve(".local"));
  const inside = relative(local, script);
  if (!inside || inside.startsWith("..") || isAbsolute(inside) || !script.endsWith(".mjs"))
    throw new Error("The history control script must be inside workspace .local.");
  await promisify(execFile)(process.execPath, [script, action], {
    timeout: 60_000,
    maxBuffer: 16_384,
    env: process.env,
  });
}

test("Same-label source-history after a lost accepted reply stays historical on cold offline restore", async ({
  page,
  context,
}, info) => {
  test.skip(
    fixture !== "source-history",
    "This case needs the owned source-history API controller.",
  );
  expect(info.config.workers, "The shared history pack controller needs one browser worker.").toBe(
    1,
  );
  test.setTimeout(240_000);
  await historyPack("reset");
  const traffic = watchQueueSubmissions(context);
  let acceptedRun = "",
    loseReply = true;
  await context.route(queueApiUrl("/v1/runs"), async (route) => {
    const submission = queueSubmission(route.request());
    if (submission?.body.levelRef !== "challenge:work-queue:s1" || !loseReply)
      return route.continue();
    const response = await route.fetch();
    expect(response.status()).toBe(201);
    const accepted = (await response.json()) as { id: string; verified: boolean };
    expect(accepted.verified).toBe(true);
    acceptedRun = accepted.id;
    await route.abort("failed");
  });
  try {
    await signInQueueWithoutGuestWork(page);
    await openQueue(page);
    await startQueue(page);
    await passAccountQueueStages(page, 1, 1);
    await expect.poll(() => acceptedRun).not.toBe("");
    const before = await queueAccountRows(page);
    const pending = before.envelopes.find((row) => row.body.levelRef === "challenge:work-queue:s1");
    if (!pending)
      throw new Error("The accepted request must remain pending after its reply is lost.");
    expect(pending.status).toBe("waiting");
    const saved = await serverQueueProgress(context);
    if (!saved) throw new Error("The API did not retain the accepted stage.");
    expect(saved.nextStage).toBe(1);
    expect(saved.stages[0]?.runId).toBe(acceptedRun);
    const original = await serverQueueReplay(context, acceptedRun);
    await historyPack("switch");
    expect((await serverQueueProgress(context, saved.attemptId))?.current).toBe(false);
    loseReply = false;
    const ghostResponse = page.waitForResponse(
      (response) =>
        response.url() === queueApiUrl(`/v1/runs/${acceptedRun}/ghost`) &&
        response.request().method() === "GET",
    );
    const retryResponse = page.waitForResponse(
      (response) =>
        response.url() === queueApiUrl("/v1/runs") && response.request().method() === "POST",
    );
    await syncQueueAccount(page);
    const retry = await retryResponse;
    expect(retry.status()).toBe(201);
    expect(((await retry.json()) as { id: string }).id).toBe(acceptedRun);
    const response = await ghostResponse;
    expect(response.status()).toBe(200);
    const ghost = await response.json();
    expect(ghost.current).toBe(false);
    expect(ghost.report).toEqual(original.report);
    expect(ghost.inputHash).toBe(original.inputHash);
    await expect(page.locator('[data-challenge-sync="history"]')).toBeVisible();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    const historical = await queueAccountRows(page);
    expect(
      historical.accountAttempts.find((row) => row.progress.attemptId === saved.attemptId)
        ?.historical,
    ).toBe(true);
    const kept = historical.envelopes.find((row) => row.id === pending.id);
    expect(kept?.status).toBe("historical");
    expect(kept?.body).toEqual(pending.body);
    expect(queueAccountEvidence(historical)).toEqual(queueAccountEvidence(before));
    expect(traffic.submissions.length).toBeGreaterThanOrEqual(2);
    for (const submission of traffic.submissions) {
      expect(submission.key).toBe(pending.id);
      expect(submission.body).toEqual(pending.body);
    }
    await context.route(queueApiUrl("/**"), (route) => route.abort("internetdisconnected"));
    await page.reload();
    await expect(page.locator('[data-challenge-sync="history"]')).toBeVisible();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    await page.goto(queueUrl("/challenges"));
    const row = page.locator('[data-challenge="work-queue"]');
    await expect(row).toContainText(messages["challenge.syncHistory"]);
    await expect(row.locator('[data-passed="true"]')).toHaveCount(0);
    expect(queueAccountEvidence(await queueAccountRows(page))).toEqual(
      queueAccountEvidence(before),
    );
    await context.unroute(queueApiUrl("/**"));
    const unchanged = await serverQueueProgress(context, saved.attemptId);
    expect(unchanged?.nextStage).toBe(1);
    expect(unchanged?.stages).toEqual(saved.stages);
    expect(unchanged?.finalResult).toBeNull();
  } finally {
    traffic.dispose();
    await context.unroute(queueApiUrl("/v1/runs"));
    await context.unroute(queueApiUrl("/**"));
    await historyPack("reset");
  }
});

test("Trusted failing-final test pack records one real failed final across reload, replay and reset", async ({
  page,
  context,
  browser,
}, info) => {
  test.skip(
    fixture !== "failing-final",
    "This case needs the explicit trusted failing-final pack.",
  );
  expect(info.config.workers, "The owned fixture API needs one browser worker.").toBe(1);
  test.setTimeout(240_000);
  await signInQueueWithoutGuestWork(page);
  const campaign = await queueCampaignSnapshot(context);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 6);
  await waitQueueSynced(page, 6);
  await testQueue(page, false, "en", "pointer", true);
  await waitQueueSynced(page, 7);
  const saved = await serverQueueProgress(context);
  if (!saved?.finalResult) throw new Error("The real failed final is missing.");
  expect(saved.finalResult.passed).toBe(false);
  const final = await serverQueueReplay(context, saved.finalResult.runId);
  expect(final.report.pass).toBe(false);
  expect(final.verified).toBe(true);
  await page.reload();
  await startQueue(page);
  await expect(page.getByText(messages["challenge.finalSaved"], { exact: false })).toContainText(
    messages["challenge.failed"],
  );
  await page.getByRole("button", { name: messages["challenge.replay"], exact: true }).click();
  await expect(
    page.getByRole("button", { name: messages["challenge.replay"], exact: true }),
  ).toBeEnabled();
  expect(await serverQueueProgress(context)).toEqual(saved);
  const device = await newQueueAccountDevice(browser, info, context);
  try {
    const peer = await device.newPage();
    await openQueue(peer);
    await startQueue(peer);
    const restored = (await queueAccountRows(peer)).accountAttempts[0]?.progress;
    expect(restored?.burnIn?.result?.report).toEqual(final.report);
    expect(restored?.burnIn?.board).toEqual(final.board);
    await expect(
      peer.getByRole("button", { name: messages["challenge.replay"], exact: true }),
    ).toBeEnabled();
    await expect(
      peer.getByRole("button", { name: messages["challenge.burnIn"], exact: true }),
    ).toHaveCount(0);
  } finally {
    await device.close();
  }
  await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
  await expect(page.locator(".challenge-stage h2")).toHaveText(
    queueStage(queueWords(), "s1").title,
  );
  expect((await queueAccountRows(page)).accountActive[0]?.attemptId).not.toBe(saved.attemptId);
  expect(await serverQueueProgress(context, saved.attemptId)).toEqual(saved);
  expect(await queueCampaignSnapshot(context)).toEqual(campaign);
});

test("Same-label source-history test pack preserves old final evidence and blocks current unlocks", async ({
  page,
  context,
}, info) => {
  test.skip(
    fixture !== "source-history",
    "This case needs the owned source-history API controller.",
  );
  expect(info.config.workers, "The shared history pack controller needs one browser worker.").toBe(
    1,
  );
  test.setTimeout(300_000);
  await historyPack("reset");
  const traffic = watchQueueSubmissions(context);
  try {
    await signInQueueWithoutGuestWork(page);
    await openQueue(page);
    await startQueue(page);
    await passAccountQueueStages(page, 1, 6);
    await waitQueueSynced(page, 6);
    await testQueue(page, true, "en", "pointer", true);
    await waitQueueSynced(page, 7);
    const before = await queueAccountRows(page);
    const saved = await serverQueueProgress(context);
    if (!saved?.finalResult) throw new Error("The original official final is missing.");
    const finalSubmission = traffic.submissions.find((row) =>
      row.body.levelRef.endsWith(":burn-in"),
    );
    if (!finalSubmission) throw new Error("The original final request is missing.");
    const submissions = traffic.submissions.length;
    await historyPack("switch");
    const historical = await serverQueueProgress(context, saved.attemptId);
    expect(historical?.current).toBe(false);
    expect(historical?.finalResult).toEqual(saved.finalResult);
    await page.reload();
    await expect(page.locator('[data-challenge-sync="history"]')).toBeVisible({ timeout: 30_000 });
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    expect(queueAccountEvidence(await queueAccountRows(page))).toEqual(
      queueAccountEvidence(before),
    );
    expect(traffic.submissions).toHaveLength(submissions);
    const rejected = await context.request.post(queueApiUrl("/v1/runs"), {
      headers: {
        Origin: new URL(queueUrl()).origin,
        "X-Cogore-CSRF": "1",
        "Idempotency-Key": randomUUID(),
        "Challenge-Attempt": saved.attemptId,
        "Content-Version": saved.contentVersion,
      },
      data: finalSubmission.body,
    });
    expect(rejected.status()).toBe(409);
    expect(((await rejected.json()) as { code: string }).code).toBe("challenge.version");
    expect(await serverQueueProgress(context, saved.attemptId)).toEqual(historical);
    await context.route(queueApiUrl("/**"), (route) => route.abort("internetdisconnected"));
    await page.reload();
    await expect(page.locator('[data-challenge-sync="history"]')).toBeVisible({ timeout: 30_000 });
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    expect(queueAccountEvidence(await queueAccountRows(page))).toEqual(
      queueAccountEvidence(before),
    );
    await context.unroute(queueApiUrl("/**"));
    await page.goto(queueUrl("/challenges"));
    const row = page.locator('[data-challenge="work-queue"]');
    await expect(row).toContainText(messages["challenge.syncHistory"], { timeout: 30_000 });
    await expect(row.locator('[data-passed="true"]')).toHaveCount(0);
    await expect(row.locator("[data-challenge-final]")).toHaveCount(0);
    expect(queueAccountEvidence(await queueAccountRows(page))).toEqual(
      queueAccountEvidence(before),
    );
  } finally {
    traffic.dispose();
    await context.unroute(queueApiUrl("/**"));
    await historyPack("reset");
  }
});
