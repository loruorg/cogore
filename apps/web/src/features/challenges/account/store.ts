import type { ChallengeIdentity, ChallengeProgress } from "../progress";
import { openChallengeDB } from "./db";
import {
  type AccountAttempt,
  AccountError,
  type AccountView,
  activeKey,
  attemptKey,
  consentKey,
  type Envelope,
  equal,
  type Fence,
  type GuestConsent,
  identityKey,
  type Receipt,
  type Scope,
} from "./types";

export interface AccountStore {
  view(scope: Scope): Promise<AccountView | null>;
  guest(identity: ChallengeIdentity): Promise<ChallengeProgress | null>;
  consent(owner: string, attempt: string): Promise<GuestConsent | null>;
  setConsent(value: GuestConsent): Promise<void>;
  save(
    scope: Scope,
    progress: ChallengeProgress,
    expected: Fence,
    envelopes: Envelope[],
    receipts?: Receipt[],
    guestAttemptId?: string,
  ): Promise<AccountView>;
  markHistorical(scope: Scope, expected: Fence): Promise<void>;
  pending(scope: Scope, attempt: AccountAttempt): Promise<Envelope[]>;
  accept(envelope: Envelope, receipt: Receipt): Promise<void>;
  reject(envelope: Envelope, kind: "rejected" | "historical"): Promise<void>;
}
export const fence = (view: AccountView | null): Fence => ({
  active: view?.active ?? null,
  revision: view?.attempt.progress.revision ?? null,
});
function checkFence(view: AccountView | null, expected: Fence) {
  if (
    !equal(view?.active ?? null, expected.active) ||
    (view?.attempt.progress.revision ?? null) !== expected.revision
  )
    throw new AccountError("changed");
}
/** Concurrent hydration can add a prefix; it cannot remove an accepted suffix. */
export function mergeReceipts(previous: Receipt[], received: Receipt[]): Receipt[] {
  if (previous.length > 7 || received.length > 7) throw new AccountError("invalid");
  const rows = new Map<number, Receipt>();
  for (const group of [previous, received]) {
    const seen = new Set<number>();
    for (const row of group) {
      if (
        !Number.isSafeInteger(row.ordinal) ||
        row.ordinal < 1 ||
        row.ordinal > 7 ||
        seen.has(row.ordinal)
      )
        throw new AccountError("invalid");
      seen.add(row.ordinal);
      const saved = rows.get(row.ordinal);
      if (saved && !equal(saved, row)) throw new AccountError("changed");
      rows.set(row.ordinal, row);
    }
  }
  return [...rows.values()].sort((a, b) => a.ordinal - b.ordinal);
}
async function abort(tx: { abort(): void; done: Promise<unknown> }) {
  try {
    tx.abort();
  } catch {
    /* A failed request can abort before this handler. */
  }
  await tx.done.catch(() => {});
}
function checkAttempt(scope: Pick<Scope, "ownerId" | "identity">, attempt: AccountAttempt): void {
  // Old v2 records had no history marker. Normalize only the absent field.
  if (attempt.historical === undefined) attempt.historical = false;
  if (typeof attempt.historical !== "boolean") throw new AccountError("invalid");
  if (
    Object.hasOwn(attempt, "guestDraftStage") &&
    attempt.guestDraftStage !== null &&
    (!Number.isInteger(attempt.guestDraftStage) ||
      (attempt.guestDraftStage as number) < 0 ||
      (attempt.guestDraftStage as number) > 5 ||
      attempt.guestAttemptId === null)
  )
    throw new AccountError("invalid");
  if (
    attempt.ownerId !== scope.ownerId ||
    (attempt.guestAttemptId !== null && attempt.guestAttemptId !== attempt.progress.attemptId) ||
    attempt.progress.challengeId !== scope.identity.challengeId ||
    attempt.progress.contentVersion !== scope.identity.contentVersion ||
    attempt.progress.simVersion !== scope.identity.simVersion ||
    !Array.isArray(attempt.receipts) ||
    attempt.receipts.length > 7
  )
    throw new AccountError("invalid");
  for (const [index, receipt] of attempt.receipts.entries()) {
    const inputHash =
      index < 6
        ? attempt.progress.stages[index]?.inputHash
        : attempt.progress.burnIn?.result?.inputHash;
    if (
      receipt.ordinal !== index + 1 ||
      typeof receipt.runId !== "string" ||
      !receipt.runId ||
      receipt.inputHash !== inputHash
    )
      throw new AccountError("invalid");
  }
}
export const accountStore: AccountStore = {
  async view(scope) {
    const db = await openChallengeDB();
    try {
      const tx = db.transaction(["accountActive", "accountAttempts"]);
      const active = await tx
        .objectStore("accountActive")
        .get(activeKey(scope.ownerId, scope.identity));
      if (!active) {
        await tx.done;
        return null;
      }
      const attempt = await tx
        .objectStore("accountAttempts")
        .get(attemptKey(scope.ownerId, { ...scope.identity, attemptId: active.attemptId }));
      await tx.done;
      if (
        !attempt ||
        active.ownerId !== scope.ownerId ||
        active.attemptId !== attempt.progress.attemptId
      )
        throw new AccountError("invalid");
      checkAttempt(scope, attempt);
      return { active, attempt };
    } finally {
      db.close();
    }
  },
  async guest(identity) {
    const db = await openChallengeDB();
    try {
      return (await db.get("progress", identityKey(identity))) ?? null;
    } finally {
      db.close();
    }
  },
  async consent(owner, attempt) {
    const db = await openChallengeDB();
    try {
      return (await db.get("guestConsent", consentKey(owner, attempt))) ?? null;
    } finally {
      db.close();
    }
  },
  async setConsent(value) {
    const db = await openChallengeDB();
    try {
      await db.put("guestConsent", value, consentKey(value.ownerId, value.attemptId));
    } finally {
      db.close();
    }
  },
  async save(scope, progress, expected, envelopes, receipts, guestAttemptId) {
    if (envelopes.length > 7 || (receipts?.length ?? 0) > 7) throw new AccountError("invalid");
    const db = await openChallengeDB();
    try {
      const tx = db.transaction(["accountActive", "accountAttempts", "envelopes"], "readwrite");
      try {
        const activeStore = tx.objectStore("accountActive"),
          attempts = tx.objectStore("accountAttempts"),
          queue = tx.objectStore("envelopes");
        const key = activeKey(scope.ownerId, scope.identity),
          active = await activeStore.get(key);
        const previous =
          active &&
          (await attempts.get(
            attemptKey(scope.ownerId, { ...scope.identity, attemptId: active.attemptId }),
          ));
        if (
          active &&
          (!previous ||
            active.ownerId !== scope.ownerId ||
            active.attemptId !== previous.progress.attemptId)
        )
          throw new AccountError("invalid");
        if (previous) checkAttempt(scope, previous);
        checkFence(active && previous ? { active, attempt: previous } : null, expected);
        const nextActive =
          active?.attemptId === progress.attemptId
            ? active
            : {
                ownerId: scope.ownerId,
                attemptId: progress.attemptId,
                generation: crypto.randomUUID(),
              };
        const recordKey = attemptKey(scope.ownerId, progress);
        const existing = await attempts.get(recordKey);
        if (existing) checkAttempt(scope, existing);
        const attempt: AccountAttempt = {
          ownerId: scope.ownerId,
          guestAttemptId: existing ? existing.guestAttemptId : (guestAttemptId ?? null),
          ...(existing
            ? Object.hasOwn(existing, "guestDraftStage")
              ? { guestDraftStage: existing.guestDraftStage }
              : {}
            : {
                guestDraftStage:
                  guestAttemptId && progress.stages.length < scope.challenge.spec.stages.length
                    ? progress.stages.length
                    : null,
              }),
          historical: existing?.historical === true,
          progress: structuredClone(progress),
          receipts: mergeReceipts(existing?.receipts ?? [], receipts ?? []),
        };
        checkAttempt(scope, attempt);
        for (const envelope of envelopes) {
          if (envelope.ownerId !== scope.ownerId || envelope.attemptKey !== recordKey)
            throw new AccountError("invalid");
          const receipt = attempt.receipts.find((receipt) => receipt.ordinal === envelope.ordinal);
          if (receipt) {
            if (receipt.inputHash !== envelope.inputHash) throw new AccountError("changed");
            continue;
          }
          const old = await queue
            .index("attempt")
            .get([scope.ownerId, recordKey, envelope.ordinal]);
          if (old) {
            // Earlier requests retain their exact key, body and captured duration.
            if (old.inputHash !== envelope.inputHash) throw new AccountError("changed");
          } else await queue.add(envelope);
        }
        for (const receipt of attempt.receipts) {
          const queued = await queue
            .index("attempt")
            .get([scope.ownerId, recordKey, receipt.ordinal]);
          if (queued) {
            if (queued.inputHash !== receipt.inputHash) throw new AccountError("changed");
            await queue.delete(queued.id);
          }
        }
        await attempts.put(attempt, recordKey);
        await activeStore.put(nextActive, key);
        await tx.done;
        return { active: nextActive, attempt };
      } catch (error) {
        await abort(tx);
        throw error;
      }
    } finally {
      db.close();
    }
  },
  async markHistorical(scope, expected) {
    const db = await openChallengeDB();
    try {
      const tx = db.transaction(["accountActive", "accountAttempts", "envelopes"], "readwrite");
      try {
        const active = await tx
          .objectStore("accountActive")
          .get(activeKey(scope.ownerId, scope.identity));
        if (!active) throw new AccountError("changed");
        const key = attemptKey(scope.ownerId, { ...scope.identity, attemptId: active.attemptId });
        const attempt = await tx.objectStore("accountAttempts").get(key);
        if (
          !attempt ||
          active.ownerId !== scope.ownerId ||
          active.attemptId !== attempt.progress.attemptId
        )
          throw new AccountError("invalid");
        checkAttempt(scope, attempt);
        checkFence({ active, attempt }, expected);
        const rows = await tx
          .objectStore("envelopes")
          .index("attempt")
          .getAll(IDBKeyRange.bound([scope.ownerId, key, 1], [scope.ownerId, key, 7]), 8);
        if (rows.length > 7) throw new AccountError("invalid");
        attempt.historical = true;
        await tx.objectStore("accountAttempts").put(attempt, key);
        for (const row of rows)
          await tx.objectStore("envelopes").put({ ...row, status: "historical" });
        await tx.done;
      } catch (error) {
        await abort(tx);
        throw error;
      }
    } finally {
      db.close();
    }
  },
  async pending(scope, attempt) {
    const db = await openChallengeDB();
    try {
      const key = attemptKey(scope.ownerId, attempt.progress);
      const range = IDBKeyRange.bound([scope.ownerId, key, 1], [scope.ownerId, key, 7]);
      const rows = await db.getAllFromIndex("envelopes", "attempt", range, 8);
      if (rows.length > 7) throw new AccountError("invalid");
      return rows;
    } finally {
      db.close();
    }
  },
  async accept(envelope, receipt) {
    const db = await openChallengeDB();
    try {
      const tx = db.transaction(["accountAttempts", "envelopes"], "readwrite"),
        queue = tx.objectStore("envelopes"),
        attempts = tx.objectStore("accountAttempts");
      try {
        const current = await queue.get(envelope.id),
          attempt = await attempts.get(envelope.attemptKey);
        if (
          !current ||
          !attempt ||
          !equal(current, envelope) ||
          attempt.ownerId !== envelope.ownerId ||
          receipt.ordinal !== envelope.ordinal ||
          receipt.inputHash !== envelope.inputHash
        )
          throw new AccountError("changed");
        checkAttempt({ ownerId: envelope.ownerId, identity: attempt.progress }, attempt);
        attempt.receipts = mergeReceipts(attempt.receipts, [receipt]);
        for (const [index, row] of attempt.receipts.entries()) {
          const hash =
            index < 6
              ? attempt.progress.stages[index]?.inputHash
              : attempt.progress.burnIn?.result?.inputHash;
          if (row.ordinal !== index + 1 || row.inputHash !== hash)
            throw new AccountError("invalid");
        }
        await attempts.put(attempt, envelope.attemptKey);
        await queue.delete(envelope.id);
        await tx.done;
        // An old request receipt never changes the active-attempt pointer.
      } catch (error) {
        await abort(tx);
        throw error;
      }
    } finally {
      db.close();
    }
  },
  async reject(envelope, kind) {
    const db = await openChallengeDB();
    try {
      const tx = db.transaction("envelopes", "readwrite");
      try {
        const rows = await tx.store
          .index("attempt")
          .getAll(
            IDBKeyRange.bound(
              [envelope.ownerId, envelope.attemptKey, 1],
              [envelope.ownerId, envelope.attemptKey, 7],
            ),
            8,
          );
        if (rows.length > 7) throw new AccountError("invalid");
        if (!rows.some((row) => equal(row, envelope))) throw new AccountError("changed");
        for (const row of rows)
          if (row.ordinal >= envelope.ordinal)
            await tx.store.put({ ...row, status: row.id === envelope.id ? kind : "blocked" });
        await tx.done;
      } catch (error) {
        await abort(tx);
        throw error;
      }
    } finally {
      db.close();
    }
  },
};
