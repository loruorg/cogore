import { type DBSchema, openDB } from "idb";
import { completionKey, withSignInLock } from "../../../state/signin-completion";
import type { ChallengeDatabase } from "../account/db";
import { HistoryError, type HistoryPage, type SavedHistory } from "./types";

type Owner = string | null;
const uuid = (value: unknown): value is string =>
  typeof value === "string" &&
  /^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(value);
const label = (value: unknown): value is string =>
  typeof value === "string" && value.length > 0 && value.length <= 128;
const object = (value: unknown): value is Record<string, unknown> =>
  !!value && typeof value === "object" && !Array.isArray(value);
const integer = (value: unknown, lo: number, hi: number): value is number =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= lo && value <= hi;
const hash = (value: unknown): value is string =>
  typeof value === "string" && /^[a-f0-9]{64}$/.test(value);

/** This reads display evidence. Only the frozen worker can approve an executable replay. */
export function describeHistory(key: string, ownerId: Owner, raw: unknown): SavedHistory | null {
  if (!object(raw)) return null;
  const progress = ownerId ? raw.progress : raw;
  if (
    !object(progress) ||
    progress.schema !== 1 ||
    progress.challengeId !== "work-queue" ||
    !uuid(progress.attemptId) ||
    !label(progress.contentVersion) ||
    !label(progress.simVersion) ||
    !Array.isArray(progress.stages) ||
    progress.stages.length > 6 ||
    !integer(progress.revision, 0, 8) ||
    (ownerId &&
      (raw.ownerId !== ownerId ||
        (raw.historical !== undefined && typeof raw.historical !== "boolean")))
  )
    return null;
  const stages: SavedHistory["stages"] = [];
  for (const [index, row] of progress.stages.entries()) {
    if (
      !object(row) ||
      !label(row.stageId) ||
      !object(row.report) ||
      !integer(row.report.stars, 0, 3) ||
      !hash(row.inputHash)
    )
      return null;
    stages.push({
      ordinal: index + 1,
      stageId: row.stageId,
      stars: row.report.stars,
      inputHash: row.inputHash,
    });
  }
  let final: SavedHistory["final"] = null;
  if (progress.burnIn !== null) {
    if (!object(progress.burnIn)) return null;
    if (progress.burnIn.result === null) final = { pending: true };
    else {
      const result = progress.burnIn.result;
      if (
        !object(result) ||
        !object(result.report) ||
        typeof result.report.pass !== "boolean" ||
        !integer(result.report.stars, 0, 3) ||
        !hash(result.inputHash)
      )
        return null;
      final = {
        pending: false,
        passed: result.report.pass,
        stars: result.report.stars,
        inputHash: result.inputHash,
      };
    }
  }
  return {
    key,
    ownerId,
    attemptId: progress.attemptId,
    contentVersion: progress.contentVersion,
    simVersion: progress.simVersion,
    historical: ownerId ? raw.historical === true : false,
    progress,
    stages,
    final,
  };
}
export async function checkHistoryOwner(ownerId: Owner): Promise<void> {
  interface OwnerData extends DBSchema {
    boardState: { key: string; value: unknown };
  }
  const db = await openExistingDatabase<OwnerData>("cogore-local");
  if (!db) {
    if (ownerId) throw new HistoryError("changed");
    return;
  }
  try {
    if (!db.objectStoreNames.contains("boardState")) {
      if (ownerId) throw new HistoryError("changed");
      return;
    }
    const tx = db.transaction("boardState", "readonly");
    const [held, saved] = await Promise.all([tx.store.get(completionKey), tx.store.get("account")]);
    await tx.done;
    if (held || (ownerId ? saved !== ownerId : typeof saved === "string"))
      throw new HistoryError("changed");
  } finally {
    db.close();
  }
}
export function historyOwnerLock<T>(ownerId: Owner, action: () => Promise<T>): Promise<T> {
  if (ownerId && !navigator.locks) return Promise.reject(new HistoryError("unavailable"));
  const checked = async () => {
    await checkHistoryOwner(ownerId);
    const value = await action();
    await checkHistoryOwner(ownerId);
    return value;
  };
  return navigator.locks ? withSignInLock(checked) : checked();
}
const prefixFor = (ownerId: Owner) =>
  ownerId ? `${JSON.stringify([ownerId, "work-queue"]).slice(0, -1)},` : '["work-queue",';

/** No version is requested. Abort creation; never upgrade a guest's older store. */
async function openExistingDatabase<T extends DBSchema>(
  name: "cogore-challenges" | "cogore-local",
) {
  let missing = false;
  try {
    return await openDB<T>(name, undefined, {
      upgrade(_db, oldVersion, _newVersion, transaction) {
        missing = oldVersion === 0;
        void transaction.done.catch(() => {});
        transaction.abort();
      },
      blocking(_old, _new, event) {
        (event.target as IDBDatabase | null)?.close();
      },
    });
  } catch (error) {
    if (missing) return null;
    throw error;
  }
}
export const openExistingHistoryDB = () =>
  openExistingDatabase<ChallengeDatabase>("cogore-challenges");

/** The page reads at most21 keys. It cannot scan another owner's prefix. */
export async function readHistoryPage(
  ownerId: Owner,
  after: string | null = null,
): Promise<HistoryPage> {
  if (ownerId !== null && !uuid(ownerId)) throw new HistoryError("invalid");
  const prefix = prefixFor(ownerId);
  if (after !== null && (after.length > 1024 || !after.startsWith(prefix)))
    throw new HistoryError("invalid");
  return historyOwnerLock(ownerId, async () => {
    const db = await openExistingHistoryDB();
    if (!db) return { rows: [], next: null };
    try {
      if (!db.objectStoreNames.contains(ownerId ? "accountAttempts" : "progress"))
        return { rows: [], next: null };
      const tx = db.transaction(ownerId ? "accountAttempts" : "progress", "readonly");
      let cursor = await tx.store.openCursor(
        IDBKeyRange.bound(after ?? prefix, `${prefix}\uffff`, after !== null, false),
      );
      const rows: SavedHistory[] = [];
      let last: string | null = null,
        scanned = 0;
      while (cursor && scanned < 20) {
        if (typeof cursor.key !== "string" || !cursor.key.startsWith(prefix))
          throw new HistoryError("invalid");
        last = cursor.key;
        scanned++;
        const row = describeHistory(cursor.key, ownerId, cursor.value);
        if (row) rows.push(row);
        cursor = await cursor.continue();
      }
      const next = cursor ? last : null;
      await tx.done;
      return { rows, next };
    } finally {
      db.close();
    }
  });
}

export async function readHistoryRecord(ownerId: Owner, key: string): Promise<SavedHistory> {
  if (ownerId !== null && !uuid(ownerId)) throw new HistoryError("invalid");
  if (key.length > 1024 || !key.startsWith(prefixFor(ownerId))) throw new HistoryError("invalid");
  return historyOwnerLock(ownerId, async () => {
    const db = await openExistingHistoryDB();
    if (!db) throw new HistoryError("changed");
    try {
      if (!db.objectStoreNames.contains(ownerId ? "accountAttempts" : "progress"))
        throw new HistoryError("changed");
      const raw = await db.get(ownerId ? "accountAttempts" : "progress", key);
      const row = describeHistory(key, ownerId, raw);
      if (!row) throw new HistoryError("changed");
      return row;
    } finally {
      db.close();
    }
  });
}
