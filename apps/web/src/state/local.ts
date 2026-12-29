import { type DBSchema, type IDBPDatabase, openDB } from "idb";
import type { ApiTypes } from "../lib/api";

export const defaultPreferences: ApiTypes["Preferences"] = {
  theme: "oxblood",
  followOsTheme: true,
  reducedMotion: false,
  vibration: true,
  sound: false,
  boardLabelSizePx: 14,
  routing: "trace",
  keyBindings: {},
  dailyReminder: false,
  webPush: false,
  duelMatchmaking: true,
  timezone: null,
};
export interface Settings {
  prefs: ApiTypes["Preferences"];
  locale: string;
  updatedAt: string;
}
export interface Guest {
  id: string;
  createdAt: string;
}
export interface QueuedRun {
  id: string;
  userId: string;
  body: ApiTypes["RunRequest"];
  createdAt: string;
  attempts: number;
  status: "waiting" | "rejected";
  error?: string;
}
interface LocalData extends DBSchema {
  boards: { key: string; value: SavedBoard };
  boardState: { key: string; value: string };
  guest: { key: string; value: Guest };
  settings: { key: string; value: Settings };
  progress: { key: string; value: ApiTypes["ProgressEntry"] };
  outbox: { key: string; value: QueuedRun };
  histograms: { key: string; value: ApiTypes["Histograms"] };
  /** Key: `<levelRef>:<attemptId>`. A guest's newest passing run per level keeps its body
   * for upload after sign-in with "keep progress". */
  localAttempts: {
    key: string;
    value: { levelRef: string; createdAt: string; run?: ApiTypes["RunRequest"] };
  };
  /** Upload receipts. A `practice:<outbox id>` key holds the server's practice reason (RET-15). */
  uploadReceipts: { key: string; value: string };
}
/** The receipt key for the practice reason of one uploaded outbox entry. */
export const practiceNoteKey = (outboxId: string) => `practice:${outboxId}`;
let database: Promise<IDBPDatabase<LocalData>> | undefined;
export function localDB() {
  database ??= openDB<LocalData>("cogore-local", 4, {
    upgrade(db, oldVersion) {
      if (oldVersion < 1) {
        db.createObjectStore("guest");
        db.createObjectStore("settings");
        db.createObjectStore("progress", { keyPath: "levelRef" });
        db.createObjectStore("outbox", { keyPath: "id" });
        db.createObjectStore("histograms", { keyPath: "levelRef" });
      }
      if (oldVersion < 2) {
        db.createObjectStore("localAttempts");
      }
      if (oldVersion < 3) db.createObjectStore("uploadReceipts");
      if (oldVersion < 4) {
        db.createObjectStore("boards", { keyPath: "id" });
        db.createObjectStore("boardState");
      }
    },
    blocking() {
      void database?.then((db) => db.close());
      database = undefined;
    },
    terminated() {
      database = undefined;
    },
  }).catch((error) => {
    database = undefined;
    throw error;
  });
  return database;
}
export interface SavedBoard {
  id: string;
  storageId: string;
  title: string;
  ownerId: string | null;
  updatedAt: string;
  /** Missing on older records. Such account boards need one stored sync check. */
  pendingSync?: boolean;
}
export async function guest(): Promise<Guest> {
  const db = await localDB(),
    tx = db.transaction("guest", "readwrite");
  let value = await tx.store.get("current");
  if (!value) {
    value = { id: crypto.randomUUID(), createdAt: new Date().toISOString() };
    await tx.store.put(value, "current");
  }
  await tx.done;
  return value;
}
export async function readSettings(): Promise<Settings> {
  return (
    (await (await localDB()).get("settings", "current")) ?? {
      prefs: { ...defaultPreferences },
      locale: "en",
      updatedAt: new Date(0).toISOString(),
    }
  );
}
export async function writeSettings(settings: Settings) {
  await (await localDB()).put("settings", settings, "current");
  document.dispatchEvent(new CustomEvent("cogore:settings", { detail: settings }));
}
export async function setGuestClaimPolicy(userId: string, keep: boolean) {
  const db = await localDB(),
    tx = db.transaction(["localAttempts", "uploadReceipts"], "readwrite");
  const receipts = tx.objectStore("uploadReceipts");
  for (const attempt of await tx.objectStore("localAttempts").getAllKeys()) {
    const key = `${userId}:${attempt}`,
      previous = await receipts.get(key);
    if (!keep && !previous) await receipts.put("skipped", key);
    else if (keep && previous === "skipped") await receipts.delete(key);
  }
  await tx.done;
}
export async function recordProgress(
  levelRef: string,
  report: ApiTypes["TestReport"],
  attemptId: string,
) {
  const db = await localDB(),
    tx = db.transaction(["progress", "localAttempts"], "readwrite"),
    progress = tx.objectStore("progress"),
    attempts = tx.objectStore("localAttempts"),
    old = await progress.get(levelRef);
  const receipt = `${levelRef}:${attemptId}`;
  if (await attempts.get(receipt)) {
    await tx.done;
    return old;
  }
  const at = new Date().toISOString(),
    passed = old?.bestReport.pass;
  const useNew =
    !old || (!passed && report.pass) || (passed === report.pass && report.stars > old.stars);
  const entry: ApiTypes["ProgressEntry"] = {
    levelRef,
    bestReport: useNew ? report : old.bestReport,
    stars: Math.max(old?.stars ?? 0, report.stars),
    attempts: (old?.attempts ?? 0) + 1,
    bestCost: report.pass
      ? Math.min(passed ? old.bestCost : Infinity, report.costUsdMonth)
      : (old?.bestCost ?? report.costUsdMonth),
    bestP99: report.pass
      ? Math.min(passed ? old.bestP99 : Infinity, report.p99Ms)
      : (old?.bestP99 ?? report.p99Ms),
    bestParts: report.pass
      ? Math.min(passed ? old.bestParts : Infinity, report.parts)
      : (old?.bestParts ?? report.parts),
    firstPassAt: old?.firstPassAt ?? (report.pass ? at : null),
    updatedAt: at,
  };
  await progress.put(entry);
  await attempts.put({ levelRef, createdAt: at }, receipt);
  await tx.done;
  if (report.pass && !old?.firstPassAt) void navigator.storage?.persist?.().catch(() => false);
  document.dispatchEvent(new CustomEvent("cogore:progress"));
  return entry;
}

/** Keep the body of a guest's passing run. Older kept bodies of that level are dropped. */
export async function keepGuestRun(attemptId: string, run: ApiTypes["RunRequest"]) {
  const db = await localDB(),
    tx = db.transaction("localAttempts", "readwrite"),
    attempts = tx.objectStore("localAttempts");
  let cursor = await attempts.openCursor();
  while (cursor) {
    if (cursor.value.levelRef === run.levelRef && cursor.value.run) {
      const { run: _old, ...rest } = cursor.value;
      await cursor.update(rest);
    }
    cursor = await cursor.continue();
  }
  const key = `${run.levelRef}:${attemptId}`,
    entry = await attempts.get(key);
  if (entry) await attempts.put({ ...entry, run }, key);
  await tx.done;
}

/** Passing guest runs kept for upload, with their attempt ids. */
export async function keptGuestRuns() {
  const db = await localDB(),
    tx = db.transaction("localAttempts"),
    runs: { attemptId: string; run: ApiTypes["RunRequest"] }[] = [];
  let cursor = await tx.store.openCursor();
  while (cursor) {
    const { run, levelRef } = cursor.value;
    if (run) runs.push({ attemptId: String(cursor.key).slice(levelRef.length + 1), run });
    cursor = await cursor.continue();
  }
  await tx.done;
  return runs;
}
