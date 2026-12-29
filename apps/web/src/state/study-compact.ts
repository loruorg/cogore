import type { Answer } from "./study";
import { type Row, type StudyDb, studyDb } from "./study-db";

/**
 * Keeps the log small. A row leaves it after 60 days when nothing reads it any more:
 *
 * - A rating: the statistics look back 30 days, undo works in the open session, and the
 *   card itself holds its schedule, its reviews and its failures.
 * - An answer that newer answers to the same question replace. The skip test needs to know
 *   which questions were seen: one answer. The drills weigh each older answer half as much:
 *   eight are enough.
 *
 * Devices agree with no plan between them. A device deletes a row only because newer rows
 * exist, and it never has a row that the account will not have. So the newest answers stay
 * on each device, whatever the order of the syncs. No totals are stored, because two
 * devices could count the same row twice.
 */
export const keepDays = 60;
const drillAnswers = 8;
const day = 86_400_000;

/** The rows of the log that can go. */
export function oldRows(log: readonly Row[], now: number): Row[] {
  const limit = new Date(now - keepDays * day).toISOString();
  const at = (row: Row) => (row.value as { at: string }).at;
  const gone: Row[] = [];
  const newer = new Map<string, number>();
  const live = log.filter((row) => !row.deleted);
  live.sort((a, b) => (at(a) === at(b) ? (a.key < b.key ? 1 : -1) : at(a) < at(b) ? 1 : -1));
  for (const row of live) {
    const old = at(row) < limit;
    if (row.key.startsWith("review:")) {
      if (old) gone.push(row);
      continue;
    }
    const { lesson, question, source } = row.value as Answer;
    const drill = source === "drill";
    const name = JSON.stringify([drill, lesson, question]);
    const count = newer.get(name) ?? 0;
    newer.set(name, count + 1);
    if (old && count >= (drill ? drillAnswers : 1)) gone.push(row);
  }
  return gone;
}

/**
 * A deletion of the log is one millisecond later than its row, so two devices that delete
 * the same row make the same version of it and send it once.
 */
const tombstone = (row: Row): Row => ({
  ...row,
  value: {},
  deleted: true,
  pending: 1,
  updatedAt: new Date(Date.parse(row.updatedAt) + 1).toISOString(),
});

export async function compact(db: StudyDb, owner: string, now: number): Promise<number> {
  const gone = oldRows(await db.list(owner, "answer"), now);
  // A guest has no other device to tell.
  if (!owner) await db.drop(gone);
  else
    await db.merge(gone.map(tombstone), (stored, row) => (stored && !stored.deleted ? row : null));
  await dropTombstones(db, owner);
  return gone.length;
}

/**
 * Forgets deleted rows that the account knows, or that never had an account. The account
 * keeps its own copy of a deletion for 90 days and refuses an older version of the row.
 */
export async function dropTombstones(db: StudyDb, owner: string) {
  const rows = await db.all(owner);
  await db.drop(rows.filter((row) => row.deleted && (!owner || !row.pending)));
}

const markerKey = "compact";
let last = "";
/** Runs once a day for each owner, after a new entry in the log. */
export async function compactDaily(owner: string, now = Date.now()) {
  const today = `${owner}/${Math.floor(now / day)}`;
  if (last === today) return;
  last = today;
  const db = await studyDb();
  const marker = await db.get(owner, "local", markerKey);
  if ((marker?.value as { day?: string } | undefined)?.day === today) return;
  await compact(db, owner, now);
  await db.put([
    {
      owner,
      kind: "local",
      key: markerKey,
      value: { day: today },
      updatedAt: new Date(now).toISOString(),
      deleted: false,
      pending: 0,
    },
  ]);
}
