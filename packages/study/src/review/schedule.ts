import { DefaultScheduler, Rating } from "ts-fsrs";

/** 1 again, 2 hard, 3 good, 4 easy: the keys of the review page. */
export type Grade = 1 | 2 | 3 | 4;
export const grades: readonly Grade[] = [1, 2, 3, 4];
export type Phase = "new" | "learning" | "review" | "relearning";

/** The memory of one card as plain JSON. A card with no schedule is new. */
export interface Schedule {
  phase: Phase;
  stability: number;
  /** The short-term part of the memory model. */
  fast: number;
  difficulty: number;
  /** ISO times. */
  due: string;
  last: string;
  /** When the learner saw the card for the first time. Empty for a seeded card. */
  first: string;
  reps: number;
  lapses: number;
  /** The interval of the last review in days. */
  days: number;
  step: number;
}

export const day = 86_400_000;
export const retentionRange = { min: 0.8, max: 0.97, standard: 0.9 } as const;
export const newPerDayStandard = 20;
/** From this number of lapses on, more repetition does not help. */
export const leechAt = 6;
export const isLeech = (schedule: Schedule | null) => (schedule?.lapses ?? 0) >= leechAt;

const phases = ["new", "learning", "review", "relearning"] as const;

export interface Scheduler {
  /** The card after a rating. `key` makes the small random shift of long intervals stable. */
  rate(key: string, schedule: Schedule | null, grade: Grade, now: number): Schedule;
  /** The next interval in milliseconds under each rating. The same values that `rate` gives. */
  preview(key: string, schedule: Schedule | null, now: number): Record<Grade, number>;
  /** The chance that the learner remembers the card now. */
  recall(schedule: Schedule, now: number): number;
}

export async function createScheduler(
  retention: number = retentionRange.standard,
): Promise<Scheduler> {
  const scheduler = await DefaultScheduler({
    desiredRetention: Math.min(retentionRange.max, Math.max(retentionRange.min, retention)),
    enableFuzz: true,
    // Ten years: a card that a career needs must not vanish.
    maximumInterval: 3650,
  });
  type Card = ReturnType<typeof scheduler.newCard>;
  const card = (key: string, schedule: Schedule | null, now: number): Card => {
    const fresh = scheduler.newCard({ now: new Date(now) });
    if (!schedule) return { ...fresh, cardId: key };
    return {
      ...fresh,
      cardId: key,
      stability: schedule.stability,
      stabilityFast: schedule.fast,
      difficulty: schedule.difficulty,
      state: phases.indexOf(schedule.phase),
      scheduleStatus: schedule.phase === "relearning" ? "learning" : schedule.phase,
      dueAt: new Date(schedule.due),
      lastReviewAt: new Date(schedule.last),
      reps: schedule.reps,
      lapses: schedule.lapses,
      scheduledDays: schedule.days,
      learningStep: schedule.step,
    } as Card;
  };
  const rate: Scheduler["rate"] = (key, schedule, grade, now) => {
    const { card: next } = scheduler.review({
      card: card(key, schedule, now),
      grade: [Rating.Again, Rating.Hard, Rating.Good, Rating.Easy][grade - 1] as typeof Rating.Good,
      now: new Date(now),
    });
    return {
      phase: phases[next.state] as Phase,
      stability: next.stability,
      fast: next.stabilityFast,
      difficulty: next.difficulty,
      due: next.dueAt.toISOString(),
      last: new Date(now).toISOString(),
      first: schedule ? schedule.first : new Date(now).toISOString(),
      reps: next.reps,
      lapses: next.lapses,
      days: next.scheduledDays,
      step: next.learningStep,
    };
  };
  return {
    rate,
    preview: (key, schedule, now) =>
      Object.fromEntries(
        grades.map((grade) => [grade, Date.parse(rate(key, schedule, grade, now).due) - now]),
      ) as Record<Grade, number>,
    recall: (schedule, now) =>
      scheduler.model.forgettingCurve(
        {
          stability: schedule.stability,
          stabilityFast: schedule.fast,
          difficulty: schedule.difficulty,
        },
        Math.max(0, now - Date.parse(schedule.last)) / day,
      ),
  };
}

/** A stable number from 0 to 1 for a key. */
export function spread(key: string): number {
  let hash = 2166136261;
  for (let i = 0; i < key.length; i++) hash = Math.imul(hash ^ key.charCodeAt(i), 16777619);
  hash ^= hash >>> 15;
  hash = Math.imul(hash, 0x2c1b3c6d);
  return ((hash ^ (hash >>> 12)) >>> 0) / 4294967296;
}

const seedFrom = 21;
const seedTo = 90;
/**
 * The schedules of the cards of a skipped lesson. A skip is a claim, and these cards check
 * it: the first one after about three weeks, the last one after about three months. So a
 * path with a hundred skipped lessons adds a few cards a day, and one failed card is enough
 * to open the lesson again.
 */
export function seedSchedules(keys: readonly string[], skippedAt: string): Map<string, Schedule> {
  const order = [...keys].sort((a, b) => spread(a) - spread(b) || (a < b ? -1 : 1));
  const start = Date.parse(skippedAt);
  return new Map(
    order.map((key, index) => {
      const share = (index + spread(`${key}:day`)) / order.length;
      const days = seedFrom + share * (seedTo - seedFrom);
      return [
        key,
        {
          phase: "review",
          stability: days,
          fast: days * 0.8,
          difficulty: 5,
          due: new Date(start + days * day).toISOString(),
          last: new Date(start).toISOString(),
          first: "",
          // One review, or the scheduler treats a failure as a first meeting.
          reps: 1,
          lapses: 0,
          days,
          step: 0,
        } satisfies Schedule,
      ];
    }),
  );
}
