import { expect, test } from "@playwright/test";
import {
  nextQueueStage,
  openQueue,
  progressRows,
  queueMessages,
  queueReference,
  queueStage,
  queueUrl,
  queueWords,
  readQueueHints,
  startQueue,
  testQueue,
} from "./support/work-queue";
import {
  beginQueueSignIn,
  chooseQueueConsent,
  holdQueueWorkerReplies,
  newQueueAccountDevice,
  queueAccountRows,
  queueApiUrl,
  queueCampaignSnapshot,
  queueGate,
  queueSubmission,
  serverQueueProgress,
  serverQueueReplay,
  signInQueueWithoutGuestWork,
  signOutQueueAccount,
  waitQueueSynced,
  watchQueueSubmissions,
  withoutQueueServiceWorker,
} from "./support/work-queue-account";
import { importQueueV2, passAccountQueueV2Stages } from "./support/work-queue-v2";

test.use({ serviceWorkers: "block" });
test.beforeEach(async ({ context }) => withoutQueueServiceWorker(context));
const messages = queueMessages();

test("V2 Challenge-only guest work requires consent, syncs six real stages, and restores on a new device", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(240_000);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  await readQueueHints(page, "s1", 3);
  await testQueue(page, true);
  await nextQueueStage(page);
  const guest = (await progressRows(page))[0];
  if (!guest) throw new Error("The real guest stage is missing.");
  expect(guest.value.stages[0]?.hintTier).toBe(3);
  const traffic = watchQueueSubmissions(context);
  try {
    const signIn = await beginQueueSignIn(page);
    await expect(signIn.choice).toBeVisible();
    expect(traffic.submissions).toEqual([]);
    await page.reload();
    await page.getByRole("button", { name: "Finish sign-in", exact: true }).click();
    await expect(signIn.choice).toBeVisible();
    expect(traffic.submissions).toEqual([]);
    const owner = await chooseQueueConsent(page, true, signIn.email);
    // Finish sign-in returns from the link page before the settings assets finish loading.
    await page.waitForURL(queueUrl("/settings"), { waitUntil: "load" });
    const campaign = await queueCampaignSnapshot(context);
    expect(campaign.entries).toEqual([]);
    await openQueue(page);
    await expect
      .poll(async () => (await serverQueueProgress(context))?.nextStage, { timeout: 30_000 })
      .toBe(1);
    await waitQueueSynced(page, 1);
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), "s2").title,
    );
    await passAccountQueueV2Stages(page, 2, 6);
    await testQueue(page, true, "en", "pointer", true);
    await expect
      .poll(async () => Boolean((await serverQueueProgress(context))?.finalResult), {
        timeout: 30_000,
      })
      .toBe(true);
    const saved = await serverQueueProgress(context);
    if (!saved?.finalResult) throw new Error("The verified account final is missing.");
    expect(saved.stages).toHaveLength(6);
    expect(saved.stages[0]?.hintTier).toBe(3);
    expect(saved.stages[0]?.stars).toBeLessThan(3);
    expect(saved.finalResult.passed).toBe(true);
    expect(traffic.submissions.map((submission) => submission.body.levelRef)).toEqual([
      ...[1, 2, 3, 4, 5, 6].map((stage) => `challenge:work-queue:s${stage}`),
      "challenge:work-queue:burn-in",
    ]);
    for (const submission of traffic.submissions) {
      expect(submission.key).not.toBe("");
      expect(submission.attemptId).toBe(saved.attemptId);
      expect(submission.contentVersion).toBe(saved.contentVersion);
      expect(submission.body.mode).toBe("challenge");
      expect(submission.body.lab).toBeNull();
      expect(submission.body.checkpoints).toEqual([]);
    }
    const final = await serverQueueReplay(context, saved.finalResult.runId);
    const lastStage = saved.stages.at(-1);
    if (!lastStage) throw new Error("The last accepted stage is missing.");
    const last = await serverQueueReplay(context, lastStage.runId);
    expect(final.board).toEqual(last.board);
    expect(final.hintTier).toBe(0);
    expect(
      (await queueAccountRows(page)).accountAttempts.some(
        (attempt) => attempt.ownerId === owner.id && attempt.progress.burnIn?.result,
      ),
    ).toBe(true);
    expect((await progressRows(page)).find((row) => row.key === guest.key)).toEqual(guest);
    expect(await queueCampaignSnapshot(context)).toEqual(campaign);

    const device = await newQueueAccountDevice(browser, info, context);
    try {
      const peer = await device.newPage();
      const replayReads: string[] = [];
      const activeReads = new Set<import("@playwright/test").Request>();
      let maximumReads = 0;
      device.on("request", (request) => {
        if (request.method() === "GET" && /\/v1\/runs\/[^/]+\/ghost$/.test(request.url())) {
          replayReads.push(request.url());
          activeReads.add(request);
          maximumReads = Math.max(maximumReads, activeReads.size);
        }
      });
      device.on("requestfinished", (request) => activeReads.delete(request));
      device.on("requestfailed", (request) => activeReads.delete(request));
      await openQueue(peer);
      await expect(peer.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(7);
      expect(replayReads).toHaveLength(7);
      expect(new Set(replayReads).size).toBe(7);
      expect(maximumReads).toBeLessThanOrEqual(2);
      await startQueue(peer);
      await expect(peer.getByText(messages["challenge.complete"], { exact: false })).toBeVisible();
      await peer
        .locator(".challenge-stage")
        .getByRole("button", { name: messages["challenge.replay"], exact: true })
        .click();
      await expect(
        peer
          .locator(".challenge-stage")
          .getByRole("button", { name: messages["challenge.replay"], exact: true }),
      ).toBeEnabled();
      expect(await serverQueueProgress(device)).toEqual(saved);
      const restored = (await queueAccountRows(peer)).accountAttempts.find(
        (attempt) => attempt.progress.attemptId === saved.attemptId,
      );
      expect(restored?.ownerId).toBe(owner.id);
      expect(restored?.progress.stages[0]?.hintTier).toBe(3);
      expect(restored?.progress.burnIn?.board).toEqual(final.board);
      expect(restored?.progress.burnIn?.result?.report).toEqual(final.report);
      await peer.goto(queueUrl("/challenges"));
      await expect(
        peer.locator('[data-challenge="work-queue"] [data-challenge-final="passed"]'),
      ).toBeVisible({ timeout: 15_000 });
      await expect(
        peer.locator(
          '[data-challenge="work-queue"] .challenge-stages > li[data-passed="true"]:not([data-final])',
        ),
      ).toHaveCount(6);
    } finally {
      await device.close();
    }
  } finally {
    traffic.dispose();
  }
});

test("V2 Two tabs accept one stage and one final, and an old final reply cannot replace a new attempt", async ({
  page,
  context,
}) => {
  test.setTimeout(240_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  await testQueue(page, true);
  const peer = await context.newPage();
  const release = queueGate();
  let finalAccepted = "";
  try {
    await openQueue(peer);
    await startQueue(peer);
    await testQueue(peer, true);
    await Promise.all([
      page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }).click(),
      peer.getByRole("button", { name: messages["challenge.nextStage"], exact: true }).click(),
    ]);
    await expect.poll(async () => (await serverQueueProgress(context))?.nextStage).toBe(1);
    const rows = await queueAccountRows(page);
    expect(rows.accountAttempts).toHaveLength(1);
    expect(rows.accountAttempts[0]?.progress.stages).toHaveLength(1);
    const attemptId = rows.accountAttempts[0]?.progress.attemptId;
    await page.reload();
    await startQueue(page);
    await passAccountQueueV2Stages(page, 2, 6);
    await waitQueueSynced(page, 6);
    await peer.reload();
    await startQueue(peer);
    await context.route(queueApiUrl("/v1/runs"), async (route) => {
      const request = queueSubmission(route.request());
      if (!request?.body.levelRef.endsWith(":burn-in")) return route.continue();
      const response = await route.fetch();
      expect(response.status()).toBe(201);
      finalAccepted = ((await response.json()) as { id: string }).id;
      await release.promise;
      await route.fulfill({ response });
    });
    await Promise.all([
      page.getByRole("button", { name: messages["challenge.burnIn"], exact: true }).click(),
      peer.getByRole("button", { name: messages["challenge.burnIn"], exact: true }).click(),
    ]);
    await expect.poll(() => finalAccepted).not.toBe("");
    const finalRows = await queueAccountRows(page);
    expect(finalRows.accountAttempts[0]?.progress.burnIn?.result?.report.pass).toBe(true);
    // Reset waits for the sign-in lock that owns the real final reply.
    const restartPage = (await page
      .getByRole("button", { name: messages["challenge.restart"], exact: true })
      .isVisible())
      ? page
      : peer;
    await restartPage
      .getByRole("button", { name: messages["challenge.restart"], exact: true })
      .click();
    expect((await queueAccountRows(page)).accountActive[0]?.attemptId).toBe(attemptId);
    release.release();
    await expect
      .poll(async () => (await queueAccountRows(page)).accountActive[0]?.attemptId)
      .not.toBe(attemptId);
    const after = await queueAccountRows(page);
    expect(after.accountAttempts).toHaveLength(2);
    expect(
      after.accountAttempts.find(
        (row) => row.progress.attemptId === after.accountActive[0]?.attemptId,
      )?.progress.stages,
    ).toEqual([]);
    const old = await serverQueueProgress(context, attemptId);
    expect(old?.finalResult?.runId).toBe(finalAccepted);
    expect(old?.stages).toHaveLength(6);
    await restartPage.reload();
    await startQueue(restartPage);
    await expect(restartPage.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), "s1").title,
    );
    expect((await queueAccountRows(restartPage)).accountActive[0]?.attemptId).not.toBe(attemptId);
  } finally {
    release.release();
    await context.unroute(queueApiUrl("/v1/runs"));
    await peer.close();
  }
});

test("V2 An account change during real native restore cannot publish the previous owner's result", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(180_000);
  const accountA = await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueV2Stages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const saved = await serverQueueProgress(context);
  const device = await newQueueAccountDevice(browser, info, context);
  try {
    const peer = await device.newPage();
    const hold = await holdQueueWorkerReplies(peer);
    await peer.goto(queueUrl());
    await expect.poll(hold.count, { timeout: 30_000 }).toBeGreaterThan(0);
    await expect(peer.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    const settings = await device.newPage();
    await signOutQueueAccount(settings);
    const accountB = await signInQueueWithoutGuestWork(settings);
    expect(accountB.user.id).not.toBe(accountA.user.id);
    await hold.release();
    await expect(peer.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(peer.locator(".challenge-overview > button")).toHaveText(
      messages["challenge.tryAnyway"],
    );
    const rows = await queueAccountRows(peer);
    expect(rows.accountAttempts.some((row) => row.ownerId === accountA.user.id)).toBe(false);
    expect(await serverQueueProgress(device)).toBeNull();
    await signInQueueWithoutGuestWork(page, accountA.email);
    expect(await serverQueueProgress(context)).toEqual(saved);
    await settings.close();
  } finally {
    await device.close();
  }
});

test("V2 Sign-out waits for a real in-flight account reply and leaves no guest result", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  const account = await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  const release = queueGate();
  let accepted = false;
  await context.route(queueApiUrl("/v1/runs"), async (route) => {
    if (!queueSubmission(route.request())) return route.continue();
    const response = await route.fetch();
    expect(response.status()).toBe(201);
    accepted = true;
    await release.promise;
    await route.fulfill({ response });
  });
  const settings = await context.newPage();
  try {
    await settings.goto(queueUrl("/settings"));
    await importQueueV2(page, queueReference);
    await testQueue(page, true);
    // The next board also needs the lock held by the pending account reply.
    await page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }).click();
    await expect.poll(() => accepted).toBe(true);
    await settings
      .locator("#account")
      .getByRole("button", { name: "Sign out", exact: true })
      .click();
    expect((await queueAccountRows(page)).accountAttempts[0]?.ownerId).toBe(account.user.id);
    release.release();
    await expect(
      settings.locator("#account").getByRole("button", { name: "Sign in", exact: true }),
    ).toBeVisible();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await expect(page.locator(".challenge-overview > button")).toHaveText(
      messages["challenge.tryAnyway"],
    );
    expect(await progressRows(page)).toEqual([]);
    const rows = await queueAccountRows(page);
    expect(rows.accountAttempts[0]?.ownerId).toBe(account.user.id);
    expect(rows.accountAttempts[0]?.progress.stages).toHaveLength(1);
    expect(rows.accountAttempts[0]?.receipts).toHaveLength(1);
    expect((await context.request.get(queueApiUrl("/v1/me"))).status()).toBe(401);
  } finally {
    release.release();
    await context.unroute(queueApiUrl("/v1/runs"));
    await settings.close();
  }
});

test("V2 device-only consent keeps the guest graph and prevents its upload", async ({
  page,
  context,
}) => {
  test.setTimeout(180_000);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  await testQueue(page, true);
  await nextQueueStage(page);
  const guest = (await progressRows(page))[0];
  if (!guest) throw new Error("The real guest stage is missing.");
  expect(guest.value.stages).toHaveLength(1);
  const traffic = watchQueueSubmissions(context);
  try {
    const signIn = await beginQueueSignIn(page);
    expect(traffic.submissions).toEqual([]);
    await chooseQueueConsent(page, false, signIn.email);
    await openQueue(page);
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), "s1").title,
    );
    expect(await serverQueueProgress(context)).toBeNull();
    await page.reload();
    await startQueue(page);
    expect(traffic.submissions).toEqual([]);
    expect((await progressRows(page)).find((row) => row.key === guest.key)).toEqual(guest);
    await signOutQueueAccount(page);
    await openQueue(page);
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), "s2").title,
    );
    expect((await progressRows(page)).find((row) => row.key === guest.key)).toEqual(guest);
  } finally {
    traffic.dispose();
  }
});
