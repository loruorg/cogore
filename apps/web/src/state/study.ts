import {
  type LessonState,
  type LessonStatus,
  type PathProgress,
  type PathShape,
  pathProgress,
  type SkipReason,
  type Step,
  type StepKind,
  stepParts,
} from "@cogore/study";
import type { Act } from "@cogore/study/game";
import { accountsEnabled } from "../lib/features";
import { type Row, type RowKind, studyDb } from "./study-db";

/**
 * Study progress of this device or account: which lessons are done, skipped or open again,
 * and every answer. It works offline and for guests.
 *
 * Read: `await loadStudy()`, then `studySnapshot()`, and `subscribeStudy(listener)` for
 * changes in this tab or another tab. React islands use `useStudy()` from study-hooks.ts.
 * Write: the async functions below. Each one saves first and then tells the subscribers.
 */
export type { LessonState, LessonStatus, PathProgress, PathShape, SkipReason, Step, StepKind };

export interface StudySnapshot {
  /** False until the first read of the database ends. Show the page as open until then. */
  ready: boolean;
  /** Lessons with a status other than open. */
  lessons: ReadonlyMap<string, LessonState>;
  /** Finished steps that are not lessons, as `<kind>:<id>`. Board levels are here too. */
  steps: ReadonlySet<string>;
}
export type AnswerSource = "lesson" | "placement" | "review" | "drill" | "interview";
export interface Answer {
  lesson: string;
  question: string;
  correct: boolean;
  source: AnswerSource;
  /** Time to answer in milliseconds, when the page measured it. */
  ms?: number;
}
/** XP of an act (game.ts), saved together with the rows of the act. */
const reward = async (act: Act, changes: readonly Change[]) =>
  (await import("./game")).reward(act, changes);

const markerKey = "cogore:signed-in";
/** The account id that player-store.ts keeps, or an empty string for a guest. */
export function studyOwner(): string {
  try {
    return localStorage.getItem(markerKey) ?? "";
  } catch {
    return "";
  }
}

let snapshot: StudySnapshot = { ready: false, lessons: new Map(), steps: new Set() };
let loadedFor: string | undefined;
let loading: Promise<StudySnapshot> | undefined;
const listeners = new Set<() => void>();
const channel =
  typeof window === "undefined" || typeof BroadcastChannel === "undefined"
    ? undefined
    : new BroadcastChannel("cogore-study");

export const studySnapshot = () => snapshot;
export function subscribeStudy(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

async function read(): Promise<StudySnapshot> {
  const owner = studyOwner();
  const db = await studyDb();
  const [rows, passed] = await Promise.all([db.list(owner, "lesson"), passedLevels()]);
  const levels = passed.map(({ id }) => id);
  void rewardLevels(passed, new Set(rows.map((row) => row.key))).catch(() => {});
  const steps = rows.filter((row) => row.key.includes(":"));
  const lessons = rows.filter((row) => !row.key.includes(":"));
  loadedFor = owner;
  snapshot = {
    ready: true,
    lessons: new Map(
      lessons
        .map((row) => [row.key, row.value as LessonState] as const)
        .filter(([, state]) => state.status !== "open"),
    ),
    steps: new Set([...steps.map((row) => row.key), ...levels.map((id) => `level:${id}`)]),
  };
  for (const listener of [...listeners]) listener();
  return snapshot;
}
async function passedLevels(): Promise<{ id: string; at: string }[]> {
  if (typeof indexedDB === "undefined") return [];
  try {
    const { localDB } = await import("./local");
    return (await (await localDB()).getAll("progress")).flatMap((entry) =>
      entry.firstPassAt
        ? [
            {
              id: entry.levelRef.replace(/^level:/u, "").split("@")[0] as string,
              at: entry.firstPassAt,
            },
          ]
        : [],
    );
  } catch {
    return [];
  }
}
/**
 * The board saves its own progress. A level that was just passed here gives XP once. A pass
 * that the account brings from another device is older, and that device gave the XP.
 */
async function rewardLevels(
  passed: readonly { id: string; at: string }[],
  known: ReadonlySet<string>,
) {
  for (const { id, at } of passed) {
    const key = `level:${id}`;
    if (known.has(key) || levelsPaid.has(key) || Date.now() - Date.parse(at) > 600_000) continue;
    levelsPaid.add(key);
    await reward({ act: "step", kind: "level" }, [{ kind: "lesson", key, value: { at } }]);
  }
}
const levelsPaid = new Set<string>();
/** Reads the database once. Later calls give the same data. */
export function loadStudy(): Promise<StudySnapshot> {
  if (snapshot.ready && loadedFor === studyOwner()) return Promise.resolve(snapshot);
  return refreshStudy();
}
/** Reads the database again and tells the subscribers. */
export function refreshStudy(): Promise<StudySnapshot> {
  const next = (loading ?? Promise.resolve()).catch(() => {}).then(read);
  loading = next;
  return next;
}
if (typeof document !== "undefined") {
  channel?.addEventListener("message", () => void refreshStudy());
  for (const event of ["cogore:player", "cogore:progress"])
    document.addEventListener(event, () => void refreshStudy());
  // Only an account syncs. A guest never loads this code and sends nothing.
  const sync = () => {
    if (accountsEnabled && studyOwner())
      void import("./study-sync").then((module) => module.requestStudySync()).catch(() => {});
  };
  for (const event of ["cogore:player", "cogore:study"]) document.addEventListener(event, sync);
  window.addEventListener("online", sync);
}

/** Tells this tab, the other tabs and the account sync that rows changed. */
export async function studyChanged() {
  await refreshStudy();
  channel?.postMessage("changed");
  if (typeof document !== "undefined") document.dispatchEvent(new CustomEvent("cogore:study"));
}

export interface Change {
  kind: RowKind;
  key: string;
  /** A JSON object of at most 1024 bytes, 4096 for a card or a note. */
  value: object;
  deleted?: boolean;
}
/** Saves rows with a time that is always later than the stored one. */
export async function saveRows(changes: readonly Change[], now = Date.now()) {
  if (!changes.length) return;
  const owner = studyOwner();
  await (await studyDb()).merge(
    changes.map(
      ({ kind, key, value, deleted = false }): Row => ({
        owner,
        kind,
        key,
        value,
        deleted,
        updatedAt: new Date(now).toISOString(),
        pending: kind === "local" ? 0 : 1,
      }),
    ),
    (stored, row) =>
      stored && stored.updatedAt >= row.updatedAt
        ? { ...row, updatedAt: new Date(Date.parse(stored.updatedAt) + 1).toISOString() }
        : row,
  );
  if (changes.some((change) => change.kind === "answer"))
    // The log is saved. A failure here only leaves it longer for a day.
    await import("./study-compact").then((module) => module.compactDaily(owner)).catch(() => {});
  await studyChanged();
}

let count = 0;
/** A key that sorts by time and is unique across tabs and devices. */
export const logKey = (now = Date.now()) =>
  `${now.toString(36).padStart(9, "0")}-${(count++ % 1296).toString(36).padStart(2, "0")}-${crypto.randomUUID().slice(0, 8)}`;

// Lessons

export const lessonState = (id: string): LessonState | undefined => snapshot.lessons.get(id);
export const lessonStatus = (id: string): LessonStatus => lessonState(id)?.status ?? "open";

const setLessons = (entries: readonly [string, LessonState][]) =>
  saveRows(entries.map(([key, value]) => ({ kind: "lesson", key, value })));
const at = () => new Date().toISOString();

/** The learner finished the lesson. Its cards enter review as new cards. */
export async function finishLesson(id: string) {
  void globalThis.navigator?.storage?.persist?.().catch(() => false);
  await loadStudy();
  const first = lessonStatus(id) !== "done";
  const change: Change = { kind: "lesson", key: id, value: { status: "done", at: at() } };
  if (first) await reward({ act: "lesson" }, [change]);
  else await saveRows([change]);
}
/** Skips lessons. A lesson that is done stays done. Its cards enter review with a long first interval. */
export async function skipLessons(entries: readonly { id: string; reason: SkipReason }[]) {
  await loadStudy();
  const open = entries.filter(({ id }) => lessonStatus(id) !== "done");
  const changes = open.map(
    ({ id, reason }): Change => ({
      kind: "lesson",
      key: id,
      value: { status: "skipped", at: at(), reason },
    }),
  );
  // A skip that the learner only asked for proves nothing, so it gives no XP.
  const lessons = open.filter(
    ({ id, reason }) => reason.kind === "answers" && lessonStatus(id) !== "skipped",
  ).length;
  if (lessons) await reward({ act: "proved", lessons }, changes);
  else await saveRows(changes);
}
export const skipLesson = (id: string, reason: SkipReason = { kind: "self" }) =>
  skipLessons([{ id, reason }]);
/** Takes a skip (or a done mark) back: the lesson is open. */
export const openLesson = (id: string) => setLessons([[id, { status: "open", at: at() }]]);

// Answers

/**
 * Adds one answer to the log. A wrong answer in a lesson also puts the question into review,
 * so that it comes back. `combo` is the count of right answers in a row, with this one.
 */
export function recordAnswer(
  answer: Answer,
  combo = answer.correct ? 1 : 0,
  /** More rows for the same write, for example the place in a session. */
  rows: readonly Change[] = [],
) {
  const changes: Change[] = [
    ...rows,
    { kind: "answer", key: logKey(), value: { ...answer, at: at() } },
  ];
  if (!answer.correct && answer.source === "lesson")
    changes.push({
      kind: "card",
      key: `question:${answer.lesson}/${answer.question}`,
      value: { added: at() },
    });
  return reward({ act: "answer", right: answer.correct, combo }, changes);
}
export async function readAnswers(): Promise<(Answer & { at: string })[]> {
  return (await (await studyDb()).list(studyOwner(), "answer"))
    .filter((row) => !row.key.startsWith("review:"))
    .map((row) => row.value as Answer & { at: string });
}

// Paths

/** Marks a workshop, case, drill or code problem as done. Board levels count by themselves. */
export async function finishStep(kind: Exclude<StepKind, "lesson" | "level">, id: string) {
  await loadStudy();
  const key = `${kind}:${id}`;
  const change: Change = { kind: "lesson", key, value: { at: at() } };
  if (snapshot.steps.has(key)) await saveRows([change]);
  else await reward({ act: "step", kind }, [change]);
}

export function stepStatus(step: Step, from = snapshot): LessonStatus {
  const [kind, id] = stepParts(step);
  if (kind === "lesson") return from.lessons.get(id)?.status ?? "open";
  return from.steps.has(`${kind}:${id}`) ? "done" : "open";
}
/** Counts and the next step of a path. `minutes` gives the length of a step. */
export const progressOf = (
  path: PathShape,
  minutes?: (step: Step) => number,
  from = snapshot,
): PathProgress => pathProgress(path, (step) => stepStatus(step, from), minutes);
