import { day, type Grade, type Schedule } from "./schedule.ts";

/** One card in review. */
export interface ReviewItem {
  key: string;
  /** Cards that give each other away have the same note: the gaps of one sentence. */
  note: string;
  /** The lesson of the card. Own cards have none. */
  lesson?: string;
  /** The position in the course, for the order of new cards. */
  order: number;
  schedule: Schedule | null;
  /** The learner took the card out of review. */
  paused?: boolean;
}

/** The study day starts at 4 in the morning, so a late session is still today. */
export function dayStart(now: number): number {
  const date = new Date(now);
  if (date.getHours() < 4) date.setDate(date.getDate() - 1);
  date.setHours(4, 0, 0, 0);
  return date.getTime();
}
/** The start of the study day `offset` days later. Summer time does not shift it. */
export function dayAfter(start: number, offset: number): number {
  const date = new Date(start);
  date.setDate(date.getDate() + offset);
  return date.getTime();
}

const learning = (schedule: Schedule | null) =>
  schedule?.phase === "learning" || schedule?.phase === "relearning";
/** With nothing else to do, a learning card comes this much early. */
const ahead = 20 * 60_000;

export interface Session {
  /** Keys in the order in which they come. */
  queue: readonly string[];
  /** Cards that come back in this session, by due time. */
  learning: readonly { key: string; due: number }[];
}
export interface QueueOptions {
  now: number;
  newPerDay: number;
  /** The chance that a card is remembered now. The weakest memory comes first. */
  recall(schedule: Schedule): number;
}

/** New cards that the learner may still start today. */
export function newLeft(items: readonly ReviewItem[], newPerDay: number, now: number): number {
  const start = dayStart(now);
  const started = items.filter(
    ({ schedule }) => schedule?.first && Date.parse(schedule.first) >= start,
  ).length;
  return Math.max(0, newPerDay - started);
}

/**
 * The cards of today: due reviews with the weakest memory first, and new cards spread
 * between them in course order. Only one card of a note comes on one day, and two cards of
 * one lesson do not follow each other when another lesson can go between.
 */
export function buildSession(items: readonly ReviewItem[], options: QueueOptions): Session {
  const { now } = options;
  const start = dayStart(now);
  const end = dayAfter(start, 1);
  const active = items.filter((item) => !item.paused);
  /** Notes that the learner saw today or will see in this session. */
  const notes = new Set(
    active
      .filter(({ schedule }) => schedule?.first && Date.parse(schedule.last) >= start)
      .map((item) => item.note),
  );
  const waiting = active
    .filter((item) => learning(item.schedule))
    .map((item) => ({ key: item.key, due: Date.parse((item.schedule as Schedule).due) }))
    .filter((entry) => entry.due < end)
    .sort((a, b) => a.due - b.due);
  const once = (item: ReviewItem) => !notes.has(item.note) && Boolean(notes.add(item.note));

  const due = active
    .filter(({ schedule }) => schedule?.phase === "review" && Date.parse(schedule.due) < end)
    .map((item) => ({ item, recall: options.recall(item.schedule as Schedule) }))
    .sort((a, b) => a.recall - b.recall)
    .map(({ item }) => item)
    .filter(once);
  const fresh = active
    .filter((item) => !item.schedule)
    .sort((a, b) => a.order - b.order || (a.key < b.key ? -1 : 1))
    .filter(once)
    .slice(0, newLeft(items, options.newPerDay, now));

  const mixed: ReviewItem[] = [];
  const total = due.length + fresh.length;
  let reviews = 0;
  for (let i = 0; i < total; i++) {
    // Rounded up, so a review comes before the first new card.
    const wanted = Math.ceil(((i + 1) * due.length) / total);
    const takeReview = reviews < wanted || i - reviews >= fresh.length;
    mixed.push((takeReview ? due[reviews++] : fresh[i - reviews]) as ReviewItem);
  }
  return { queue: apart(mixed).map((item) => item.key), learning: waiting };
}

/** Moves a card a little later when the one before it is of the same lesson. */
function apart(items: readonly ReviewItem[]): ReviewItem[] {
  const rest = [...items];
  const out: ReviewItem[] = [];
  while (rest.length) {
    const last = out.at(-1)?.lesson;
    const at = last ? rest.slice(0, 12).findIndex((item) => item.lesson !== last) : 0;
    out.push(rest.splice(Math.max(0, at), 1)[0] as ReviewItem);
  }
  return out;
}

/** The card to show now, or null at the end of the session. */
export function nextCard(session: Session, now: number): string | null {
  const first = session.learning[0];
  if (first && first.due <= now) return first.key;
  return session.queue[0] ?? (first && first.due <= now + ahead ? first.key : null);
}
/** The session after a rating. To undo, go back to the session from before. */
export function advance(session: Session, key: string, schedule: Schedule): Session {
  const queue = session.queue.filter((item) => item !== key);
  const rest = session.learning.filter((item) => item.key !== key);
  if (!learning(schedule)) return { queue, learning: rest };
  const entry = { key, due: Date.parse(schedule.due) };
  return { queue, learning: [...rest, entry].sort((a, b) => a.due - b.due) };
}
/** Takes cards out: the lesson opened again, so its other cards wait for it. */
export const without = (session: Session, keys: ReadonlySet<string>): Session => ({
  queue: session.queue.filter((key) => !keys.has(key)),
  learning: session.learning.filter(({ key }) => !keys.has(key)),
});
export const cardsLeft = (session: Session) => session.queue.length + session.learning.length;

/** Cards per day from today on. Late cards count today. New cards are not in it. */
export function forecast(items: readonly ReviewItem[], now: number, days = 14): number[] {
  const start = dayStart(now);
  const ends = Array.from({ length: days }, (_, index) => dayAfter(start, index + 1));
  const counts = ends.map(() => 0);
  for (const { schedule, paused } of items) {
    if (!schedule || paused) continue;
    const at = ends.findIndex((end) => Date.parse(schedule.due) < end);
    if (at >= 0) counts[at] = (counts[at] as number) + 1;
  }
  return counts;
}

/** One line of the review log. */
export interface ReviewLog {
  card: string;
  grade: Grade;
  /** The phase before the rating. */
  phase: Schedule["phase"];
  at: string;
  track?: string;
}
export interface Retention {
  reviews: number;
  /** The share that was remembered, or null with no reviews. */
  kept: number | null;
}
/** How much was remembered. Only cards in long-term review count, as in the target. */
export function retention(log: readonly ReviewLog[], now: number, days = 30): Retention {
  const from = now - days * day;
  const counted = log.filter((entry) => entry.phase === "review" && Date.parse(entry.at) >= from);
  const kept = counted.filter((entry) => entry.grade > 1).length;
  return { reviews: counted.length, kept: counted.length ? kept / counted.length : null };
}
