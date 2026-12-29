import type { Imported } from "@cogore/study/exchange";
import {
  cardsLeft,
  type Grade,
  newPerDayStandard,
  type OwnCard,
  type ReviewItem,
  type ReviewLog,
  retentionRange,
  type Schedule,
  seedSchedules,
} from "@cogore/study/review";
import { type Change, lessonState, logKey, saveRows, studyOwner } from "./study";
import { type Row, studyDb } from "./study-db";

/**
 * Review cards of this device or account. A card of a finished or skipped lesson needs no
 * row before its first rating. Keys:
 *
 * - `lesson:<lesson>/<card>`: a card of a lesson
 * - `question:<lesson>/<question>`: a question that the learner missed in a lesson
 * - `drill:<drill>`: a numeric drill, with new numbers each time
 * - `own:<id>`: a card that the learner wrote. Its row holds the text.
 */
export interface CardRow {
  /** When the card came into review. */
  added: string;
  schedule?: Schedule;
  /** The learner took it out of review. */
  paused?: boolean;
  own?: OwnCard;
  imported?: Pick<Imported, "tags" | "images" | "guid">;
}
export type CardKind = "lesson" | "question" | "drill" | "own";
export function cardParts(key: string): { kind: CardKind; id: string; lesson?: string } {
  const at = key.indexOf(":");
  const kind = key.slice(0, at) as CardKind;
  const id = key.slice(at + 1);
  return kind === "lesson" || kind === "question"
    ? { kind, id, lesson: id.slice(0, id.indexOf("/")) }
    : { kind, id };
}

// Imported content stays on this device through edits, ratings and undo.
const storage = (key: string) => (key.startsWith("own:import:") ? "local" : "card");
export async function readCards(): Promise<Map<string, CardRow>> {
  const db = await studyDb();
  const owner = studyOwner();
  const [rows, local] = await Promise.all([db.list(owner, "card"), db.list(owner, "local")]);
  for (const row of local) if (storage(row.key) === "local") rows.push(row);
  return new Map(rows.map((row) => [row.key, row.value as CardRow]));
}

/** What the review needs to know about a lesson. */
export interface LessonCards {
  id: string;
  /** The cards of the lesson in order. */
  cards: readonly { key: string; note: string }[];
}
/**
 * Every card in review. `lessons` has the finished, skipped and reopened lessons in course
 * order. A lesson that a failed card opened again keeps the cards that the learner has
 * rated. The others wait until the lesson is done.
 */
export function reviewItems(
  lessons: readonly LessonCards[],
  rows: ReadonlyMap<string, CardRow>,
  stateOf: typeof lessonState = lessonState,
): ReviewItem[] {
  const items: ReviewItem[] = [];
  const add = (key: string, rest: Omit<ReviewItem, "key" | "paused">) => {
    const row = rows.get(key);
    items.push({
      key,
      ...rest,
      schedule: row?.schedule ?? rest.schedule,
      ...(row?.paused ? { paused: true } : {}),
    });
  };
  const place = new Map(lessons.map((lesson, index) => [lesson.id, index]));
  for (const [index, lesson] of lessons.entries()) {
    const state = stateOf(lesson.id);
    const seeds =
      state?.status === "skipped"
        ? seedSchedules(
            lesson.cards.map((card) => card.key),
            state.at,
          )
        : undefined;
    for (const [at, { key, note }] of lesson.cards.entries()) {
      const waits = state?.status !== "done" && state?.status !== "skipped";
      if (waits && !rows.get(key)?.schedule) continue;
      add(key, {
        note,
        lesson: lesson.id,
        order: index + at / 100,
        schedule: seeds?.get(key) ?? null,
      });
    }
  }
  for (const key of rows.keys()) {
    const { kind, id, lesson } = cardParts(key);
    if (kind === "lesson") continue;
    // A missed question of a lesson that is not finished yet comes with the lesson.
    if (lesson !== undefined && !place.has(lesson)) continue;
    add(key, {
      note: kind === "question" ? key : id,
      ...(lesson === undefined ? {} : { lesson }),
      // Own cards and drills come first among the new cards: the learner asked for them.
      order: lesson === undefined ? -1 : (place.get(lesson) ?? 0) + 0.5,
      schedule: null,
    });
  }
  return items;
}

/** What a rating changed. `undoRating` puts it back. */
export interface Undo {
  key: string;
  before: CardRow | undefined;
  log: string;
  /** The lesson that this rating opened again, as it was before. */
  lesson?: { id: string; state: NonNullable<ReturnType<typeof lessonState>> };
}
/** The rows of a rating: the card with its new schedule, the log, and a lesson that opens again. */
export async function ratingChanges(
  item: ReviewItem,
  grade: Grade,
  schedule: Schedule,
  now: number,
  track?: string,
): Promise<{ changes: Change[]; undo: Undo }> {
  const before = (await (await studyDb()).get(studyOwner(), storage(item.key), item.key)) as
    | Row
    | undefined;
  const row = before && !before.deleted ? (before.value as CardRow) : undefined;
  const at = new Date(now).toISOString();
  const log: ReviewLog = {
    card: item.key,
    grade,
    phase: item.schedule?.phase ?? "new",
    at,
    ...(track ? { track } : {}),
  };
  const undo: Undo = { key: item.key, before: row, log: `review:${logKey(now)}` };
  const changes: Change[] = [
    { kind: storage(item.key), key: item.key, value: { ...(row ?? { added: at }), schedule } },
    { kind: "answer", key: undo.log, value: log },
  ];
  // A failed card shows that a skipped lesson is not known after all.
  const state = item.lesson ? lessonState(item.lesson) : undefined;
  if (grade === 1 && item.lesson && state?.status === "skipped") {
    undo.lesson = { id: item.lesson, state };
    changes.push({
      kind: "lesson",
      key: item.lesson,
      value: { status: "reopened", at, card: item.key },
    });
  }
  return { changes, undo };
}
/** Saves a rating. A failed card of a skipped lesson opens the lesson again. */
export async function saveRating(
  ...[item, grade, schedule, now, track]: Parameters<typeof ratingChanges>
): Promise<Undo> {
  const { changes, undo } = await ratingChanges(item, grade, schedule, now, track);
  await (await import("./game")).reward({ act: "review", remembered: grade > 1 }, changes);
  return undo;
}
export function undoRating({ key, before, log, lesson }: Undo) {
  const changes: Change[] = [
    { kind: storage(key), key, value: before ?? {}, deleted: !before },
    { kind: "answer", key: log, value: {}, deleted: true },
  ];
  if (lesson) changes.push({ kind: "lesson", key: lesson.id, value: lesson.state });
  return saveRows(changes);
}

/** The ratings of the last 60 days (study-compact.ts removes the older ones). */
export async function readReviewLog(): Promise<ReviewLog[]> {
  return (await (await studyDb()).list(studyOwner(), "answer"))
    .filter((row) => row.key.startsWith("review:"))
    .map((row) => row.value as ReviewLog);
}

// Cards that the learner adds

const change = async (key: string, next: (row: CardRow | undefined) => CardRow) => {
  const row = await (await studyDb()).get(studyOwner(), storage(key), key);
  await saveRows([
    { kind: storage(key), key, value: next(row?.deleted ? undefined : (row?.value as CardRow)) },
  ]);
};
/** Puts a drill (or a missed question) into review. It keeps the schedule that it has. */
export const addCard = (key: `drill:${string}` | `question:${string}`) =>
  change(key, (row) => {
    const { paused: _paused, ...rest } = row ?? { added: new Date().toISOString() };
    return rest;
  });
export const removeCard = (key: string) =>
  saveRows([{ kind: storage(key), key, value: {}, deleted: true }]);
export const pauseCard = (key: string, paused: boolean) =>
  change(key, (row) => {
    const { paused: _paused, ...rest } = row ?? { added: new Date().toISOString() };
    return paused ? { ...rest, paused } : rest;
  });

/** Saves one own card. A changed card keeps its schedule. */
export const saveOwnCard = (card: OwnCard, key = `own:${crypto.randomUUID()}`) =>
  change(key, (row) => ({ added: new Date().toISOString(), ...row, own: card }));
/** Adds cards from a file. A card with the same front takes the new back. */
export async function importOwnCards(cards: readonly OwnCard[]) {
  const rows = await readCards();
  const byFront = new Map(
    [...rows].flatMap(([key, row]) => (row.own ? [[row.own.front, key] as const] : [])),
  );
  const changes = new Map<string, Change>();
  let added = 0;
  for (const own of cards) {
    let key = byFront.get(own.front);
    if (!key) {
      key = `own:${crypto.randomUUID()}`;
      byFront.set(own.front, key);
      added++;
    }
    const value: CardRow = { added: new Date().toISOString(), ...rows.get(key), own };
    changes.set(key, { kind: storage(key), key, value });
  }
  await saveRows([...changes.values()]);
  return { added, updated: changes.size - added };
}

// Settings

export interface ReviewSettings {
  newPerDay: number;
  retention: number;
}
export const newPerDayRange = { min: 0, max: 200 } as const;
const between = (value: unknown, min: number, max: number, standard: number) =>
  typeof value === "number" && Number.isFinite(value)
    ? Math.min(max, Math.max(min, value))
    : standard;
const settingsFrom = (value: Partial<ReviewSettings> = {}): ReviewSettings => ({
  newPerDay: Math.round(
    between(value.newPerDay, newPerDayRange.min, newPerDayRange.max, newPerDayStandard),
  ),
  retention: between(
    value.retention,
    retentionRange.min,
    retentionRange.max,
    retentionRange.standard,
  ),
});
export async function readReviewSettings(): Promise<ReviewSettings> {
  const row = await (await studyDb()).get(studyOwner(), "setting", "review");
  return settingsFrom(row?.deleted ? {} : (row?.value as Partial<ReviewSettings>));
}
export const writeReviewSettings = (value: ReviewSettings) =>
  saveRows([{ kind: "setting", key: "review", value: settingsFrom(value) }]);

/** The number of cards that /review shows now: due cards, and new cards within the limit. */
export async function reviewsToday(): Promise<number> {
  const { loadReview, sessionOf } = await import("../features/review/load");
  return cardsLeft(sessionOf(await loadReview()));
}
