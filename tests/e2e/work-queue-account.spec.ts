import { expect, test } from "@playwright/test";
import {
  changeQueue,
  expectQueueProps,
  exportQueueBoard,
  nextQueueStage,
  openQueue,
  passQueueStages,
  progressRows,
  queueChallenge,
  queueHint,
  queueMessages,
  queueProps,
  queueReference,
  queueStage,
  queueUrl,
  queueWords,
  startQueue,
  testQueue,
} from "./support/work-queue";
import {
  beginQueueSignIn,
  chooseQueueConsent,
  holdQueueWorkerReplies,
  newQueueAccountDevice,
  passAccountQueueStages,
  queueAccountRows,
  queueApiUrl,
  queueCampaignSnapshot,
  queueGate,
  queueSubmission,
  serverQueueProgress,
  serverQueueReplay,
  signInQueueWithoutGuestWork,
  signOutQueueAccount,
  syncQueueAccount,
  waitQueueSynced,
  watchQueueSubmissions,
} from "./support/work-queue-account";

// Failure tests pass requests to the real API and can lose their real replies.
// The separate stopped-origin guest test covers the PWA path.
test.use({ serviceWorkers: "block" });
const messages = queueMessages();

test("Challenge-only guest work requires consent, syncs six real stages, and restores on a new device", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(240_000);
  await openQueue(page);
  await startQueue(page);
  await changeQueue(page, queueProps(queueReference));
  for (let tier = 0; tier < 3; tier++)
    await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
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
    await passAccountQueueStages(page, 2, 6);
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
      await peer.getByRole("button", { name: messages["challenge.replay"], exact: true }).click();
      await expect(
        peer.getByRole("button", { name: messages["challenge.replay"], exact: true }),
      ).toBeEnabled();
      expect(await serverQueueProgress(device)).toEqual(saved);
      const restored = (await queueAccountRows(peer)).accountAttempts.find(
        (attempt) => attempt.progress.attemptId === saved.attemptId,
      );
      expect(restored?.ownerId).toBe(owner.id);
      expect(restored?.progress.stages[0]?.hintTier).toBe(3);
      expect(restored?.progress.burnIn?.board).toEqual(final.board);
      expect(restored?.progress.burnIn?.result?.report).toEqual(final.report);
    } finally {
      await device.close();
    }
  } finally {
    traffic.dispose();
  }
});

test("An in-progress guest queue draft keeps its board and hint tier after account consent", async ({
  browser,
}, info) => {
  test.setTimeout(240_000);
  for (const ordinal of [1, 2]) {
    const device = await newQueueAccountDevice(browser, info);
    const page = await device.newPage();
    const traffic = watchQueueSubmissions(device);
    try {
      await openQueue(page);
      await startQueue(page);
      if (ordinal === 2) await passQueueStages(page, 1);
      const draftProps = { ...queueProps(queueReference), capacityJobs: 64 };
      await changeQueue(page, draftProps);
      for (let tier = 0; tier < 2; tier++)
        await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
      await expect(
        page.getByText(queueHint(queueWords(), `s${ordinal}`, 2), { exact: true }),
      ).toBeVisible();
      const draft = await exportQueueBoard(page);
      const guest = (await progressRows(page))[0];
      if (!guest) throw new Error("The guest draft has no attempt record.");
      expect(guest.value.stages).toHaveLength(ordinal - 1);
      const signIn = await beginQueueSignIn(page);
      expect(traffic.submissions).toEqual([]);
      const owner = await chooseQueueConsent(page, true, signIn.email);
      await openQueue(page);
      await startQueue(page);
      await expect(page.locator(".challenge-stage h2")).toHaveText(
        queueStage(queueWords(), `s${ordinal}`).title,
      );
      await expectQueueProps(page, draftProps);
      const adopted = await exportQueueBoard(page);
      expect(adopted.snapshot.nodes).toEqual(draft.snapshot.nodes);
      expect(adopted.snapshot.links).toEqual(draft.snapshot.links);
      expect(adopted.snapshot.meta.hintTier).toBe(2);
      expect(
        traffic.submissions.some((row) => row.body.levelRef === `challenge:work-queue:s${ordinal}`),
      ).toBe(false);
      await page.reload();
      await startQueue(page);
      await expectQueueProps(page, draftProps);
      await expect(
        page.getByText(queueHint(queueWords(), `s${ordinal}`, 2), { exact: true }),
      ).toBeVisible();
      await testQueue(page, true);
      await nextQueueStage(page);
      await waitQueueSynced(page, ordinal);
      const saved = await serverQueueProgress(device);
      const stage = saved?.stages[ordinal - 1];
      if (!stage) throw new Error("The adopted draft was not verified by the API.");
      expect(stage.hintTier).toBe(2);
      const replay = await serverQueueReplay(device, stage.runId);
      expect(replay.board.parts?.find((part) => part.type === "queue.work")?.props).toMatchObject(
        draftProps,
      );
      expect(replay.hintTier).toBe(2);
      const record = (await queueAccountRows(page)).accountAttempts.find(
        (row) => row.progress.attemptId === saved?.attemptId,
      );
      expect(record?.ownerId).toBe(owner.id);
      expect(record?.guestAttemptId).toBe(guest.value.attemptId);
      expect((await progressRows(page)).find((row) => row.key === guest.key)).toEqual(guest);
    } finally {
      traffic.dispose();
      await device.close();
    }
  }
});

test("Keep this device only blocks upload of the existing guest attempt after sign-in and reload", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await openQueue(page);
  await startQueue(page);
  await passQueueStages(page, 1);
  const draftProps = { ...queueProps(queueReference), capacityJobs: 64 };
  await changeQueue(page, draftProps);
  for (let tier = 0; tier < 2; tier++)
    await page.getByRole("button", { name: messages["play.hint"], exact: true }).click();
  const guestDraft = await exportQueueBoard(page);
  const guest = (await progressRows(page))[0];
  if (!guest) throw new Error("The real guest stage is missing.");
  const traffic = watchQueueSubmissions(context);
  try {
    const signIn = await beginQueueSignIn(page);
    await expect(signIn.choice).toBeVisible();
    const owner = await chooseQueueConsent(page, false, signIn.email);
    const campaign = await queueCampaignSnapshot(context);
    await openQueue(page);
    await startQueue(page);
    const given = queueChallenge.stages[0]?.level.given;
    if (!given) throw new Error("The initial account design is missing.");
    await expectQueueProps(page, queueProps(given));
    expect((await exportQueueBoard(page)).snapshot.meta.hintTier ?? 0).toBe(0);
    await changeQueue(page, queueProps(queueReference));
    await testQueue(page, true);
    await nextQueueStage(page);
    await page.reload();
    await expect(page.locator(".challenge-overview > button")).toBeEnabled();
    const rows = await queueAccountRows(page);
    expect(rows.guestConsent).toContainEqual({
      ownerId: owner.id,
      attemptId: guest.value.attemptId,
      allowed: false,
    });
    expect(
      rows.envelopes.filter((envelope) => envelope.attemptId === guest.value.attemptId),
    ).toEqual([]);
    expect(
      traffic.submissions.filter((submission) => submission.attemptId === guest.value.attemptId),
    ).toEqual([]);
    const untouched = await context.request.get(
      queueApiUrl(`/v1/me/challenges/work-queue?attemptId=${guest.value.attemptId}`),
    );
    expect(untouched.status()).toBe(404);
    expect(
      (await progressRows(page)).some((row) => row.value.attemptId === guest.value.attemptId),
    ).toBe(true);
    expect(await queueCampaignSnapshot(context)).toEqual(campaign);
    await signOutQueueAccount(page);
    await openQueue(page);
    await startQueue(page);
    await expectQueueProps(page, draftProps);
    const retained = await exportQueueBoard(page);
    expect(retained.snapshot.nodes).toEqual(guestDraft.snapshot.nodes);
    expect(retained.snapshot.links).toEqual(guestDraft.snapshot.links);
    expect(retained.snapshot.meta.hintTier).toBe(2);
  } finally {
    traffic.dispose();
  }
});

test("A lost real account reply retries the same saved envelope and keeps one accepted stage", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  const traffic = watchQueueSubmissions(context);
  let acceptedRun = "",
    loseReply = true,
    injectedTimeouts = 0,
    injectGhostTimeout = false,
    ghostTimeouts = 0,
    lostReplies = 0,
    blockedSummaryReads = 0;
  const summaryRoute = /\/v1\/me\/challenges\/work-queue(?:\?|$)/;
  const ghostRoute = /\/v1\/runs\/[^/]+\/ghost$/;
  await context.route(ghostRoute, (route) => {
    if (!injectGhostTimeout) return route.continue();
    ghostTimeouts++;
    // A failed replay read must also retain the real, already accepted envelope.
    return route.fulfill({
      status: 408,
      contentType: "application/json",
      body: JSON.stringify({ code: "test.transport.timeout", status: 408 }),
    });
  });
  await context.route(queueApiUrl("/v1/runs"), async (route) => {
    const submission = queueSubmission(route.request());
    if (submission?.body.levelRef !== "challenge:work-queue:s1" || !loseReply)
      return route.continue();
    if (injectedTimeouts === 0) {
      injectedTimeouts++;
      // Inject only a transport failure. The API has not accepted this request.
      return route.fulfill({
        status: 408,
        contentType: "application/json",
        body: JSON.stringify({ code: "test.transport.timeout", status: 408 }),
      });
    }
    const response = await route.fetch();
    expect(response.status()).toBe(201);
    const body = (await response.json()) as { id: string; verified: boolean };
    expect(body.verified).toBe(true);
    if (acceptedRun) expect(body.id).toBe(acceptedRun);
    acceptedRun = body.id;
    lostReplies++;
    await route.abort("failed");
  });
  try {
    await passAccountQueueStages(page, 1, 1);
    await expect.poll(() => injectedTimeouts).toBe(1);
    await expect(page.locator('[data-challenge-sync="pending"]')).toBeVisible();
    expect(await serverQueueProgress(context)).toBeNull();
    const timedOut = (await queueAccountRows(page)).envelopes.find(
      (envelope) => envelope.body.levelRef === "challenge:work-queue:s1",
    );
    expect(timedOut?.status).toBe("waiting");
    // Hold the real recovery read before the committed reply is lost. Otherwise
    // hydration can verify the accepted replay and remove this pending envelope.
    await context.route(summaryRoute, (route) => {
      blockedSummaryReads++;
      return route.abort("failed");
    });
    await syncQueueAccount(page);
    await expect.poll(() => acceptedRun).not.toBe("");
    await expect.poll(() => blockedSummaryReads).toBeGreaterThan(0);
    const before = await serverQueueProgress(context);
    expect(before?.nextStage).toBe(1);
    expect(before?.stages[0]?.runId).toBe(acceptedRun);
    const pending = (await queueAccountRows(page)).envelopes.find(
      (envelope) => envelope.body.levelRef === "challenge:work-queue:s1",
    );
    if (!pending) throw new Error("The lost reply must keep its saved envelope.");
    expect(pending).toEqual(timedOut);
    await page.reload();
    await expect.poll(() => traffic.submissions.length).toBeGreaterThanOrEqual(3);
    await expect(page.locator('[data-challenge-sync="pending"]')).toBeVisible();
    expect(
      (await queueAccountRows(page)).envelopes.find((envelope) => envelope.id === pending.id),
    ).toEqual(pending);
    await context.unroute(summaryRoute);
    loseReply = false;
    injectGhostTimeout = true;
    await syncQueueAccount(page);
    await expect.poll(() => ghostTimeouts).toBeGreaterThan(0);
    await expect(page.locator('[data-challenge-sync="pending"]')).toBeVisible();
    expect((await queueAccountRows(page)).envelopes.find((row) => row.id === pending.id)).toEqual(
      pending,
    );
    expect(await serverQueueProgress(context)).toEqual(before);
    injectGhostTimeout = false;
    loseReply = true;
    const previousLostReplies = lostReplies;
    await syncQueueAccount(page);
    await expect
      .poll(async () =>
        (await queueAccountRows(page)).accountAttempts
          .flatMap((attempt) => attempt.receipts)
          .some((receipt) => receipt.runId === acceptedRun),
      )
      .toBe(true);
    expect(lostReplies).toBeGreaterThan(previousLostReplies);
    expect(
      (await queueAccountRows(page)).envelopes.find((row) => row.id === pending.id),
    ).toBeUndefined();
    expect(await serverQueueProgress(context)).toEqual(before);
    const submissions = traffic.submissions.filter(
      (submission) => submission.body.levelRef === "challenge:work-queue:s1",
    );
    expect(submissions.length).toBeGreaterThanOrEqual(3);
    for (const submission of submissions) {
      expect(submission.key).toBe(pending.id);
      expect(submission.body).toEqual(pending.body);
      expect(submission.attemptId).toBe(pending.attemptId);
    }
  } finally {
    traffic.dispose();
    await context.unroute(queueApiUrl("/v1/runs"));
    await context.unroute(ghostRoute);
    await context.unroute(summaryRoute);
  }
});

test("Account stages survive an API outage and a cold reload without running the pending final", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(240_000);
  const hold = await holdQueueWorkerReplies(page, {
    initiallyHeld: false,
    seed: queueChallenge.burnIn.seed,
  });
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const first = await serverQueueProgress(context);
  const traffic = watchQueueSubmissions(context);
  let offline = true;
  await context.route(queueApiUrl("/**"), (route) =>
    offline ? route.abort("internetdisconnected") : route.continue(),
  );
  try {
    await passAccountQueueStages(page, 2, 6);
    await hold.arm();
    await page.getByRole("button", { name: messages["challenge.burnIn"], exact: true }).click();
    await expect.poll(hold.count).toBe(1);
    expect(await hold.runSeeds()).toContain(queueChallenge.burnIn.seed);
    const local = (await queueAccountRows(page)).accountAttempts[0];
    expect(local?.progress.stages).toHaveLength(6);
    expect(local?.progress.burnIn).not.toBeNull();
    expect(local?.progress.burnIn?.result).toBeNull();
    expect(local?.progress.burnIn?.board).toEqual(local?.progress.stages[5]?.board);
    expect((await queueAccountRows(page)).envelopes).toHaveLength(5);
    await page.reload();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(6);
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(messages["challenge.burnIn"]);
    expect(await hold.runSeeds()).not.toContain(queueChallenge.burnIn.seed);
    expect((await queueAccountRows(page)).accountAttempts[0]?.progress).toEqual(local?.progress);
    offline = false;
    await syncQueueAccount(page);
    await waitQueueSynced(page, 6);
    expect(await hold.runSeeds()).not.toContain(queueChallenge.burnIn.seed);
    const saved = await serverQueueProgress(context);
    expect(saved?.attemptId).toBe(first?.attemptId);
    expect(saved?.nextStage).toBe(6);
    expect(saved?.finalResult).toBeNull();
    expect(traffic.submissions.some((row) => row.body.levelRef.endsWith(":burn-in"))).toBe(false);
    const device = await newQueueAccountDevice(browser, info, context);
    try {
      const peer = await device.newPage();
      const reads: string[] = [];
      device.on("request", (request) => {
        if (/\/ghost$/.test(request.url())) reads.push(request.url());
      });
      await openQueue(peer);
      await expect(peer.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(6);
      await startQueue(peer);
      await expect(
        peer.getByRole("button", { name: messages["challenge.burnIn"], exact: true }),
      ).toBeEnabled();
      expect(reads).toHaveLength(6);
      expect((await queueAccountRows(peer)).envelopes).toEqual([]);
      expect(await serverQueueProgress(device)).toEqual(saved);
    } finally {
      await device.close();
    }
  } finally {
    offline = false;
    traffic.dispose();
    await context.unroute(queueApiUrl("/**"));
  }
});

test("A partial account restore keeps the last complete local result and retries the exact attempt", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(180_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const first = await serverQueueProgress(context);
  if (!first) throw new Error("The first server stage is missing.");
  const device = await newQueueAccountDevice(browser, info, context);
  try {
    const peer = await device.newPage();
    await openQueue(peer);
    await startQueue(peer);
    await passAccountQueueStages(peer, 2, 2);
    await waitQueueSynced(peer, 2);
    const remote = await serverQueueProgress(device);
    const runId = remote?.stages[1]?.runId;
    if (!runId) throw new Error("The second server stage is missing.");
    const before = await queueAccountRows(page);
    let fail = true,
      rejected = 0;
    await context.route(queueApiUrl(`/v1/runs/${runId}/ghost`), (route) => {
      if (fail) {
        rejected++;
        return route.abort("failed");
      }
      return route.continue();
    });
    await syncQueueAccount(page);
    await expect.poll(() => rejected).toBeGreaterThan(0);
    await expect(page.locator('[data-challenge-sync="pending"]')).toBeVisible();
    expect(await queueAccountRows(page)).toEqual(before);
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(1);
    fail = false;
    await syncQueueAccount(page);
    await waitQueueSynced(page, 2);
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(2);
    expect((await queueAccountRows(page)).accountAttempts[0]?.progress.attemptId).toBe(
      first.attemptId,
    );
    expect(await serverQueueProgress(context)).toEqual(remote);
  } finally {
    await device.close();
  }
});

test("Two tabs accept one stage and one final, and an old final reply cannot replace a new attempt", async ({
  page,
  context,
}) => {
  test.setTimeout(240_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await changeQueue(page, queueProps(queueReference));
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
    await passAccountQueueStages(page, 2, 6);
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

test("An account change during real native restore cannot publish the previous owner's result", async ({
  page,
  context,
  browser,
}, info) => {
  test.setTimeout(180_000);
  const accountA = await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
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

test("Sign-out waits for a real in-flight account reply and leaves no guest result", async ({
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
    await changeQueue(page, queueProps(queueReference));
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

test("Browsers without Web Locks keep account records and use only guest local play", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const saved = await queueAccountRows(page);
  const remote = await serverQueueProgress(context);
  const traffic = watchQueueSubmissions(context);
  let challengeReads = 0;
  const read = (request: import("@playwright/test").Request) => {
    if (/\/v1\/me\/challenges\//.test(request.url())) challengeReads++;
  };
  context.on("request", read);
  try {
    await page.addInitScript(() =>
      Object.defineProperty(navigator, "locks", { value: undefined, configurable: true }),
    );
    await page.reload();
    await expect(page.getByRole("button", { name: "Sync progress", exact: true })).toHaveCount(0);
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    await startQueue(page);
    await passQueueStages(page, 1);
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(1);
    expect(await queueAccountRows(page)).toEqual(saved);
    expect(traffic.submissions).toEqual([]);
    expect(challengeReads).toBe(0);
    expect(await serverQueueProgress(context)).toEqual(remote);
  } finally {
    traffic.dispose();
    context.off("request", read);
  }
});

test("Native restore rejects a changed cached account board and preserves the saved evidence", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const remote = await serverQueueProgress(context);
  await page.goto(queueUrl("/settings"));
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("cogore-challenges");
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction("accountAttempts", "readwrite");
        const store = tx.objectStore("accountAttempts");
        const cursor = store.openCursor();
        cursor.onsuccess = () => {
          const row = cursor.result;
          if (!row) {
            tx.abort();
            return;
          }
          const value = row.value;
          value.progress.stages[0].board.parts = [];
          value.progress.stages[0].board.connections = [];
          row.update(value);
        };
        tx.oncomplete = () => resolve();
        tx.onabort = () => reject(tx.error);
      });
    } finally {
      db.close();
    }
  });
  const corrupt = await queueAccountRows(page);
  await page.goto(queueUrl());
  await expect(page.locator(".challenge-app").getByRole("alert")).toHaveText(
    messages["challenge.invalidProgress"],
    { timeout: 30_000 },
  );
  await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
  await expect(page.locator(".challenge-overview > button")).toBeDisabled();
  expect(await queueAccountRows(page)).toEqual(corrupt);
  expect(await serverQueueProgress(context)).toEqual(remote);
  await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
  await expect(page.locator(".challenge-stage h2")).toHaveText(
    queueStage(queueWords(), "s1").title,
  );
  const after = await queueAccountRows(page);
  expect(after.accountAttempts).toHaveLength(2);
  expect(
    after.accountAttempts.find(
      (row) => row.progress.attemptId === corrupt.accountAttempts[0]?.progress.attemptId,
    ),
  ).toEqual(corrupt.accountAttempts[0]);
  expect(after.accountActive[0]?.attemptId).not.toBe(corrupt.accountActive[0]?.attemptId);
});

test("A cold account page waits for its owner before it enables Start or shows saved stars", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await signInQueueWithoutGuestWork(page);
  await openQueue(page);
  await startQueue(page);
  await passAccountQueueStages(page, 1, 1);
  await waitQueueSynced(page, 1);
  const before = await queueAccountRows(page);
  const release = queueGate();
  let waiting = 0;
  await context.route(queueApiUrl("/v1/me"), async (route) => {
    const response = await route.fetch();
    expect(response.status()).toBe(200);
    waiting++;
    await release.promise;
    await route.fulfill({ response });
  });
  try {
    await page.reload();
    await expect.poll(() => waiting).toBeGreaterThan(0);
    await expect(page.locator(".challenge-overview > button")).toBeDisabled();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(0);
    expect(await progressRows(page)).toEqual([]);
    expect(await queueAccountRows(page)).toEqual(before);
    release.release();
    await expect(page.locator('.challenge-stages > li[data-passed="true"]')).toHaveCount(1);
    await startQueue(page);
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), "s2").title,
    );
    expect(await progressRows(page)).toEqual([]);
  } finally {
    release.release();
    await context.unroute(queueApiUrl("/v1/me"));
  }
});
