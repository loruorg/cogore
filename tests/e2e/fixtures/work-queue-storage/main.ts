import { openChallengeDB } from "../../../../apps/web/src/features/challenges/account/db";
import { makeEnvelopes } from "../../../../apps/web/src/features/challenges/account/envelopes";
import {
  fence,
  accountStore as store,
} from "../../../../apps/web/src/features/challenges/account/store";
import {
  attemptKey,
  identityKey,
  type Scope,
} from "../../../../apps/web/src/features/challenges/account/types";
import { newProgress, passStage } from "../../../../apps/web/src/features/challenges/progress";
import source from "../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.json";
import design from "../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.ref.json";
import type {
  BoardSnapshot,
  BuiltChallenge,
  ChallengeSpec,
  TestReport,
} from "../../../../packages/schema/src";
import { draftCases } from "./draft";

const spec = source as unknown as ChallengeSpec;
const board = design as unknown as BoardSnapshot;
const challenge: BuiltChallenge = {
  spec,
  stages: Object.fromEntries(
    spec.stages.map((stage) => [
      stage.id,
      {
        spec: stage.level,
        par: { costUsdMonth: 0, p99Ms: 0, parts: 6 },
        boards: {},
      },
    ]),
  ),
};
const scope: Scope = {
  ownerId: "storage-owner-a",
  identity: {
    challengeId: spec.id,
    contentVersion: "storage-test",
    simVersion: spec.stages[0]?.level.simVersion ?? "",
  },
  challenge,
  prices: {},
  defaults: {},
};
// This report is input to storage tests. It is not native or server evidence.
const report: TestReport = {
  simVersion: scope.identity.simVersion,
  pass: true,
  targets: [],
  limits: [],
  costUsdMonth: 0,
  invoice: [],
  p50Ms: 0,
  p99Ms: 0,
  parts: 6,
  availability: 1,
  correctness: {
    lostWrites: 0,
    staleReads: 0,
    readYourWritesViolations: 0,
    duplicates: 0,
    doubleSpends: 0,
    doubleBookings: 0,
    outOfOrder: 0,
    lateEventsDropped: 0,
    splitBrainWrites: 0,
  },
  classes: [],
  edits: null,
  stars: 3,
  compositeScore: 100,
  bottleneck: null,
  ticksCompleted: 1,
};

function initial() {
  let progress = newProgress(scope.identity);
  for (const [index, stage] of spec.stages.slice(0, 2).entries()) {
    progress = passStage(progress, challenge, {
      stageId: stage.id,
      board,
      report,
      inputHash: String(index + 1).repeat(64),
      hintTier: 0,
    });
  }
  return progress;
}
function assert(value: unknown, label: string): asserts value {
  if (!value) throw Error(label);
}
async function rejected(action: () => Promise<unknown>) {
  let failed = false;
  try {
    await action();
  } catch {
    failed = true;
  }
  assert(failed, "The storage operation did not reject.");
}
async function savedPair() {
  const progress = initial();
  const [first, second] = makeEnvelopes(scope, progress, 100);
  assert(first && second, "The two storage requests are missing.");
  const current = await store.save(
    scope,
    progress,
    fence(null),
    [first, second],
    undefined,
    progress.attemptId,
  );
  return { progress, first, second, current };
}
const receipt = (ordinal: number, inputHash: string) => ({
  ordinal,
  inputHash,
  runId: `storage-run-${ordinal}`,
});
const cases = {
  ...draftCases,
  async upgrade() {
    const guest = initial();
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.open("cogore-challenges", 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore("progress").createIndex("challenge", "challengeId");
      };
      request.onerror = () => reject(request.error);
      request.onsuccess = () => {
        const db = request.result;
        const tx = db.transaction("progress", "readwrite");
        tx.objectStore("progress").put(guest, identityKey(scope.identity));
        tx.oncomplete = () => {
          db.close();
          resolve();
        };
        tx.onabort = () => {
          db.close();
          reject(tx.error);
        };
      };
    });
    assert(
      JSON.stringify(await store.guest(scope.identity)) === JSON.stringify(guest),
      "The upgrade changed guest data.",
    );
    const db = await openChallengeDB();
    assert(db.version === 2, "The database did not upgrade to version 2.");
    assert(
      (["accountAttempts", "accountActive", "envelopes", "guestConsent"] as const).every((name) =>
        db.objectStoreNames.contains(name),
      ),
      "An account store is missing.",
    );
    db.close();
  },
  async saveAbort() {
    const progress = initial();
    const [first, second] = makeEnvelopes(scope, progress, 100);
    assert(first && second, "The two storage requests are missing.");
    await rejected(() =>
      store.save(scope, progress, fence(null), [first, { ...second, ownerId: "other" }]),
    );
    const db = await openChallengeDB();
    assert((await db.count("envelopes")) === 0, "A partial request survived the abort.");
    assert((await db.count("accountAttempts")) === 0, "A partial attempt survived the abort.");
    db.close();
    assert((await store.view(scope)) === null, "A partial active pointer survived the abort.");
  },
  async immutableRequest() {
    const { progress, first, second, current } = await savedPair();
    const changed = { ...first, id: crypto.randomUUID(), body: { ...first.body, durationMs: 999 } };
    const next = await store.save(scope, progress, fence(current), [changed, second]);
    const rows = await store.pending(scope, next.attempt);
    assert(JSON.stringify(rows[0]) === JSON.stringify(first), "A saved request changed.");
    assert(next.attempt.guestAttemptId === progress.attemptId, "The guest origin was lost.");
  },
  async fenceAndOwner() {
    const { progress, current } = await savedPair();
    assert(
      (await store.view({ ...scope, ownerId: "storage-owner-b" })) === null,
      "Another owner could read the attempt.",
    );
    await rejected(() => store.save(scope, initial(), fence(null), []));
    const saved = await store.view(scope);
    assert(saved?.active.attemptId === progress.attemptId, "A stale write changed the attempt.");
    assert(
      saved.active.generation === current.active.generation,
      "A stale write changed the generation.",
    );
  },
  async acceptAbort() {
    const { first, current } = await savedPair();
    const originalDelete = IDBObjectStore.prototype.delete;
    IDBObjectStore.prototype.delete = function (...args) {
      if (this.name === "envelopes") throw Error("Injected request delete failure.");
      return originalDelete.apply(this, args);
    };
    try {
      await rejected(() => store.accept(first, receipt(1, first.inputHash)));
    } finally {
      IDBObjectStore.prototype.delete = originalDelete;
    }
    assert(
      (await store.view(scope))?.attempt.receipts.length === 0,
      "A receipt survived a failed request delete.",
    );
    assert(
      (await store.pending(scope, current.attempt)).length === 2,
      "A request changed after a failed receipt write.",
    );
  },
  async rejectAbort() {
    const { first, current } = await savedPair();
    const originalPut = IDBObjectStore.prototype.put;
    let writes = 0;
    IDBObjectStore.prototype.put = function (...args) {
      if (this.name === "envelopes" && ++writes === 2)
        throw Error("Injected second status write failure.");
      return originalPut.apply(this, args);
    };
    try {
      await rejected(() => store.reject(first, "rejected"));
    } finally {
      IDBObjectStore.prototype.put = originalPut;
    }
    const rows = await store.pending(scope, current.attempt);
    assert(
      rows.length === 2 && rows.every((row) => row.status === "waiting"),
      "A partial rejection survived the abort.",
    );
  },
  async receiptSuffix() {
    const { progress, first, second } = await savedPair();
    await store.accept(first, receipt(1, first.inputHash));
    await store.accept(second, receipt(2, second.inputHash));
    const current = await store.view(scope);
    const next = await store.save(
      scope,
      progress,
      fence(current),
      [],
      [receipt(1, first.inputHash)],
    );
    assert(next.attempt.receipts.length === 2, "An older restore removed an accepted receipt.");
    assert(
      (await store.pending(scope, next.attempt)).length === 0,
      "An accepted request returned.",
    );
    assert(next.attempt.guestAttemptId === progress.attemptId, "Restore removed the guest origin.");
  },
  async oldReceipt() {
    const { first, current } = await savedPair();
    const next = await store.save(scope, initial(), fence(current), []);
    await store.accept(first, receipt(1, first.inputHash));
    const saved = await store.view(scope);
    assert(
      saved?.active.attemptId === next.active.attemptId,
      "An old receipt changed the active attempt.",
    );
    assert(
      saved.active.generation === next.active.generation,
      "An old receipt changed the active generation.",
    );
    assert(saved.attempt.receipts.length === 0, "An old receipt was attached to the new attempt.");
  },
  async legacyHistory() {
    const { first } = await savedPair();
    const db = await openChallengeDB();
    const old = await db.get("accountAttempts", first.attemptKey);
    assert(old, "The old v2 attempt is missing.");
    Reflect.deleteProperty(old, "historical");
    await db.put("accountAttempts", old, first.attemptKey);
    db.close();
    assert(
      (await store.view(scope))?.attempt.historical === false,
      "The missing v2 marker did not normalize to false.",
    );
    await store.accept(first, receipt(1, first.inputHash));
    const reopened = await openChallengeDB();
    const saved = await reopened.get("accountAttempts", first.attemptKey);
    reopened.close();
    assert(
      saved?.historical === false,
      "Receipt acceptance did not store an explicit false marker.",
    );
    assert(saved.receipts.length === 1, "The old v2 receipt was not saved.");
  },
  async persistentHistory() {
    const { progress, first, second, current } = await savedPair();
    await store.markHistorical(scope, fence(current));
    const marked = await store.view(scope);
    assert(marked?.attempt.historical === true, "History did not survive a database reopen.");
    const rows = await store.pending(scope, marked.attempt);
    assert(
      rows.length === 2 && rows.every((row) => row.status === "historical"),
      "The history transaction did not mark every request.",
    );
    const accepted = rows[0];
    assert(accepted?.id === first.id, "The first history request is missing.");
    await store.accept(accepted, receipt(1, first.inputHash));
    const withReceipt = await store.view(scope);
    assert(withReceipt?.attempt.historical === true, "Receipt acceptance cleared history.");
    const merged = await store.save(
      scope,
      progress,
      fence(withReceipt),
      [],
      [receipt(1, first.inputHash), receipt(2, second.inputHash)],
    );
    assert(merged.attempt.historical === true, "Receipt merge cleared history.");
    assert(merged.attempt.receipts.length === 2, "Receipt merge lost the history receipts.");
    assert(
      (await store.pending(scope, merged.attempt)).length === 0,
      "An accepted request remains.",
    );
    await store.markHistorical(scope, fence(merged));
    const db = await openChallengeDB();
    const saved = await db.get("accountAttempts", first.attemptKey);
    db.close();
    assert(saved?.historical === true, "History was lost with no pending requests.");
    assert(saved.receipts.length === 2, "Reopening history lost the accepted receipts.");
  },
  async historyAbort() {
    const { current, first } = await savedPair();
    const before = JSON.stringify({
      view: current,
      rows: await store.pending(scope, current.attempt),
    });
    await rejected(() =>
      store.markHistorical(scope, {
        ...fence(current),
        revision: current.attempt.progress.revision - 1,
      }),
    );
    await rejected(() =>
      store.markHistorical(scope, {
        ...fence(current),
        active: { ...current.active, generation: crypto.randomUUID() },
      }),
    );
    await rejected(() =>
      store.markHistorical({ ...scope, ownerId: "storage-owner-b" }, fence(current)),
    );
    assert(
      JSON.stringify({
        view: await store.view(scope),
        rows: await store.pending(scope, current.attempt),
      }) === before,
      "A stale fence or another owner changed history.",
    );
    const originalPut = IDBObjectStore.prototype.put;
    let markerWrites = 0;
    let statusWrites = 0;
    IDBObjectStore.prototype.put = function (...args) {
      if (this.name === "accountAttempts") markerWrites++;
      if (this.name === "envelopes") {
        statusWrites++;
        throw Error("Injected history status write failure.");
      }
      return originalPut.apply(this, args);
    };
    try {
      await rejected(() => store.markHistorical(scope, fence(current)));
    } finally {
      IDBObjectStore.prototype.put = originalPut;
    }
    assert(markerWrites === 1 && statusWrites === 1, "The fault did not follow the marker write.");
    assert(
      JSON.stringify({
        view: await store.view(scope),
        rows: await store.pending(scope, current.attempt),
      }) === before,
      "A partial history transaction survived its abort.",
    );
    const db = await openChallengeDB();
    const saved = await db.get("accountAttempts", first.attemptKey);
    db.close();
    assert(saved?.historical === false, "The failed transaction left a stored history marker.");
  },
  async historyNewAttempt() {
    const { current, first } = await savedPair();
    await store.markHistorical(scope, fence(current));
    const marked = await store.view(scope);
    const next = await store.save(scope, initial(), fence(marked), []);
    assert(next.attempt.historical === false, "The new attempt inherited the history marker.");
    assert(next.active.attemptId !== current.active.attemptId, "The old attempt stayed active.");
    assert(
      next.active.generation !== current.active.generation,
      "The active generation did not change.",
    );
    const db = await openChallengeDB();
    const old = await db.get("accountAttempts", first.attemptKey);
    const saved = await db.get("accountAttempts", attemptKey(scope.ownerId, next.attempt.progress));
    db.close();
    assert(old?.historical === true, "The new attempt cleared the saved history marker.");
    assert(saved?.historical === false, "The new attempt did not store an explicit false marker.");
    const oldRows = await store.pending(scope, old);
    assert(
      oldRows.length === 2 && oldRows.every((row) => row.status === "historical"),
      "The new attempt changed an old request status.",
    );
    assert(
      (await store.view(scope))?.active.attemptId === next.active.attemptId,
      "Reopen restored the old active attempt.",
    );
  },
  async draftStageCapture() {
    const { progress, first, current } = await savedPair();
    assert(
      current.attempt.guestDraftStage === 2,
      "Adoption did not capture its one current stage.",
    );
    const next = passStage(progress, challenge, {
      stageId: "s3",
      board,
      report,
      inputHash: "3".repeat(64),
      hintTier: 0,
    });
    const advanced = await store.save(scope, next, fence(current), makeEnvelopes(scope, next, 100));
    assert(advanced.attempt.guestDraftStage === 2, "Advancement changed the guest draft stage.");
    await store.accept(first, receipt(1, first.inputHash));
    const reopened = await store.view(scope);
    assert(
      reopened?.attempt.guestDraftStage === 2,
      "Receipt or reopen changed the guest draft stage.",
    );
    const merged = await store.save(
      scope,
      next,
      fence(reopened),
      [],
      [receipt(1, first.inputHash)],
    );
    assert(merged.attempt.guestDraftStage === 2, "Hydration inferred a later guest draft stage.");
  },
  async legacyDraftStage() {
    const { progress, first } = await savedPair();
    const db = await openChallengeDB(),
      legacy = await db.get("accountAttempts", first.attemptKey);
    assert(legacy, "The legacy attempt is missing.");
    delete legacy.guestDraftStage;
    await db.put("accountAttempts", legacy, first.attemptKey);
    db.close();
    const current = await store.view(scope);
    assert(
      current && !Object.hasOwn(current.attempt, "guestDraftStage"),
      "Read inferred a legacy guest draft stage.",
    );
    const saved = await store.save(scope, progress, fence(current), []);
    assert(
      !Object.hasOwn(saved.attempt, "guestDraftStage"),
      "Save inferred a legacy guest draft stage.",
    );
    await store.accept(first, receipt(1, first.inputHash));
    const reopened = await store.view(scope);
    assert(
      reopened && !Object.hasOwn(reopened.attempt, "guestDraftStage"),
      "Receipt inferred a legacy guest draft stage.",
    );
  },
  async invalidDraftStage() {
    const { first, current, progress } = await savedPair();
    for (const guestDraftStage of [undefined, -1, 6, 0.5, "2", true, NaN]) {
      const db = await openChallengeDB();
      const invalid = { ...current.attempt, guestDraftStage } as unknown as typeof current.attempt;
      await db.put("accountAttempts", invalid, first.attemptKey);
      db.close();
      await rejected(() => store.view(scope));
      await rejected(() => store.save(scope, progress, fence(current), []));
      await rejected(() => store.accept(first, receipt(1, first.inputHash)));
      assert(
        (await store.pending(scope, current.attempt)).length === 2,
        "Invalid draft metadata changed requests.",
      );
    }
    const db = await openChallengeDB();
    await db.put(
      "accountAttempts",
      { ...current.attempt, guestAttemptId: null, guestDraftStage: 0 },
      first.attemptKey,
    );
    db.close();
    await rejected(() => store.view(scope));
    await rejected(() => store.accept(first, receipt(1, first.inputHash)));
  },
  async noGuestDraftStage() {
    const native = await store.save(scope, newProgress(scope.identity), fence(null), []);
    assert(
      native.attempt.guestDraftStage === null,
      "A native account attempt acquired a guest draft stage.",
    );
    let complete = initial();
    for (const [index, stage] of spec.stages.slice(2).entries())
      complete = passStage(complete, challenge, {
        stageId: stage.id,
        board,
        report,
        inputHash: String(index + 3).repeat(64),
        hintTier: 0,
      });
    const adopted = await store.save(
      scope,
      complete,
      fence(native),
      [],
      undefined,
      complete.attemptId,
    );
    assert(
      adopted.attempt.guestDraftStage === null,
      "A completed guest attempt acquired a draft stage.",
    );
    const next = await store.save(scope, complete, fence(adopted), []);
    assert(next.attempt.guestDraftStage === null, "Save changed an explicit null draft stage.");
  },
};

export type StorageCase = keyof typeof cases;
window.challengeStorageFixture = {
  async run(name: StorageCase) {
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.deleteDatabase("cogore-challenges");
      request.onsuccess = () => resolve();
      request.onerror = () => reject(request.error);
      request.onblocked = () => reject(Error("A prior database connection is still open."));
    });
    await cases[name]();
    return name;
  },
};
