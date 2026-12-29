import { api, mutation, result } from "../lib/api";
import { completionIsHeld, withSignInLock } from "./signin-completion";
import { refreshStudy, studyOwner } from "./study";
import { dropTombstones } from "./study-compact";
import { type Row, type RowKind, type StudyDb, studyDb } from "./study-db";

/**
 * Moves the study rows of an account between its devices: POST /v1/me/study. The later
 * `updatedAt` wins for each row. Rows wait in IndexedDB until the account has them.
 */
export interface Item {
  kind: Exclude<RowKind, "local">;
  key: string;
  value: Record<string, unknown> | null;
  updatedAt: string;
  deleted: boolean;
}
export interface Changes {
  cursor: string;
  items: Item[];
  more: boolean;
}
/** The two refusals (409) that the device can act on. */
export class StudyRefused extends Error {
  constructor(readonly reason: "expired" | "full") {
    super(`study.${reason}`);
  }
}
export type Send = (cursor: string | null, items: Item[]) => Promise<Changes>;

/** The server takes 500 rows and 256 KB. */
const batch = 200;
const batchBytes = 200_000;
const cursorKey = "sync";

const itemOf = ({ kind, key, value, updatedAt, deleted }: Row): Item => ({
  kind: kind as Item["kind"],
  key,
  value: deleted ? null : (value as Record<string, unknown>),
  updatedAt,
  deleted,
});
const nameOf = (row: { kind: string; key: string }) => `${row.kind}\n${row.key}`;

const day = 86_400_000;

interface Place {
  cursor?: string | null;
  /** Since when the account has no room (ISO time). */
  full?: string | undefined;
}
export async function studyIsFull(): Promise<boolean> {
  const row = await (await studyDb()).get(studyOwner(), "local", cursorKey);
  return Boolean((row?.value as Place | undefined)?.full);
}

/**
 * Sends what waits and takes what changed. Deletions go first, because they make room.
 * `changed`: a row on this device changed. `full`: the account refused new rows, so they
 * stay on this device. Rows from other devices still arrive.
 */
export async function exchange(
  db: StudyDb,
  owner: string,
  send: Send,
  now = Date.now(),
): Promise<{ changed: boolean; full: boolean }> {
  const place = ((await db.get(owner, "local", cursorKey))?.value ?? {}) as Place;
  let cursor = place.cursor ?? null;
  /** After an expired cursor: every row that the account has. */
  let account: Set<string> | null = null;
  let changed = false;
  // A full account gets a new try once a day, and at once after a deletion.
  let full = place.full;
  let resting = full !== undefined && now - Date.parse(full) < day;
  let refused = false;
  /** What the last read of the database found and no request has sent yet. */
  let queue: Row[] = [];
  const next = async (): Promise<Row[]> => {
    if (refused) return [];
    if (!queue.length) {
      const all = await db.pending(owner, Number.POSITIVE_INFINITY);
      const deleted = all.filter((row) => row.deleted);
      queue = deleted.length ? deleted : resting ? [] : all;
    }
    let bytes = 0;
    let count = 0;
    for (; count < Math.min(batch, queue.length); count++) {
      // Up to 3 bytes for each character: a safe upper limit without an encoder.
      bytes += JSON.stringify(queue[count]).length * 3;
      if (count && bytes > batchBytes) break;
    }
    return queue.splice(0, count);
  };
  let waiting = await next();
  for (;;) {
    let reply: Changes;
    try {
      reply = await send(cursor, waiting.map(itemOf));
    } catch (error) {
      if (!(error instanceof StudyRefused)) throw error;
      if (error.reason === "expired" && cursor) {
        cursor = null;
        account = new Set();
        continue;
      }
      if (error.reason === "full" && waiting.length) {
        full = new Date(now).toISOString();
        refused = true;
        waiting = [];
        continue;
      }
      throw error;
    }
    const sent = new Map(waiting.map((row) => [nameOf(row), row.updatedAt]));
    // Only a row that did not change since the request is stored now.
    await db.merge(waiting, (stored, row) =>
      stored?.updatedAt === row.updatedAt ? { ...stored, pending: 0 } : null,
    );
    await db.merge(
      reply.items.map((item): Row => ({ owner, ...item, pending: 0 })),
      (stored, row) => {
        account?.add(nameOf(row));
        if (stored?.pending && stored.updatedAt !== sent.get(nameOf(row))) return null;
        if (stored?.updatedAt === row.updatedAt && stored.deleted === row.deleted)
          if (row.deleted || JSON.stringify(stored.value) === JSON.stringify(row.value))
            return stored.pending ? row : null;
        changed = true;
        return row;
      },
    );
    cursor = reply.cursor;
    if (waiting.some((row) => !row.deleted)) full = undefined;
    if (waiting.some((row) => row.deleted) || reply.items.some((item) => item.deleted)) {
      resting = false;
      // Another device made room after the refusal: the next sync tries at once.
      if (refused) full = new Date(0).toISOString();
    }
    waiting = await next();
    if (reply.more || waiting.length) continue;
    if (account) {
      const known = account;
      const gone = (await db.all(owner)).filter(
        (row) => row.kind !== "local" && !row.pending && !known.has(nameOf(row)),
      );
      await db.drop(gone);
      changed ||= gone.length > 0;
    }
    // Nothing waits: the account has room, or it never needed any.
    if (!(await db.pending(owner, 1)).length) full = undefined;
    await db.put([
      {
        owner,
        kind: "local",
        key: cursorKey,
        value: { cursor, ...(full ? { full } : {}) } satisfies Place,
        updatedAt: new Date(now).toISOString(),
        deleted: false,
        pending: 0,
      },
    ]);
    await dropTombstones(db, owner);
    return { changed, full: full !== undefined };
  }
}

const refusals: Record<string, "expired" | "full"> = {
  "study.cursor_expired": "expired",
  "study.full": "full",
};
const send: Send = async (cursor, items) => {
  const response = await api.POST("/v1/me/study", {
    ...mutation,
    signal: AbortSignal.timeout(30_000),
    body: { cursor, items },
  });
  const refused = refusals[response.error?.code ?? ""];
  if (refused) throw new StudyRefused(refused);
  return result(response) as Changes;
};

/** `full`: received everything, but new rows stay here. `failed`: tries again later. */
export type SyncResult = "synced" | "full" | "failed";
let running: Promise<SyncResult> | undefined;
export function syncStudy(): Promise<SyncResult> {
  running ??= (async (): Promise<SyncResult> => {
    const owner = studyOwner();
    if (!owner || !navigator.onLine) return "failed";
    try {
      return await withSignInLock(async () => {
        if (await completionIsHeld()) return "failed";
        // The session decides who gets the rows, so it must be the owner of the rows.
        const me = result(await api.GET("/v1/me", { signal: AbortSignal.timeout(5_000) }));
        if (me.id !== owner) return "failed";
        const before = await studyIsFull();
        const { changed, full } = await exchange(await studyDb(), owner, send);
        if (changed) await refreshStudy();
        if (before !== full) document.dispatchEvent(new CustomEvent("cogore:study-full"));
        return full ? "full" : "synced";
      });
    } catch {
      // The rows stay marked. The next change or connection tries again.
      return "failed";
    }
  })().finally(() => {
    running = undefined;
  });
  return running;
}
let timer: ReturnType<typeof setTimeout> | undefined;
/** Syncs when the learner has paused for a moment. */
export function requestStudySync() {
  clearTimeout(timer);
  timer = setTimeout(() => void syncStudy(), 2_500);
}

/** Deletes all study data of the account on the server. */
export async function deleteAccountStudy() {
  result(await api.DELETE("/v1/me/study", mutation));
}
