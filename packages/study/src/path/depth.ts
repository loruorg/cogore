import type { Schedule } from "../review/schedule.ts";
import type { LessonState } from "./progress.ts";

interface Depth {
  read: boolean;
  practiced: boolean;
  kept: boolean;
  proved: boolean;
}

interface Card {
  paused?: boolean;
  schedule?: Pick<Schedule, "phase" | "reps" | "first">;
}

/** Reading, exercise attempts and successful reviews are independent. A skip can seed a
 * schedule before the learner has seen a card, so only a rated card counts. */
export function lessonDepths(
  lessons: ReadonlyMap<string, LessonState>,
  answers: readonly { lesson: string; source: string }[],
  cards: ReadonlyMap<string, Card>,
) {
  const result = new Map<string, Depth>();
  const depth = (id: string) => {
    let entry = result.get(id);
    if (!entry) {
      const lesson = lessons.get(id);
      entry = {
        read: lesson?.status === "done",
        practiced: false,
        kept: false,
        proved:
          lesson?.status === "skipped" &&
          (lesson.reason?.kind === "answers" || lesson.reason?.kind === "needed-by"),
      };
      result.set(id, entry);
    }
    return entry;
  };
  for (const id of lessons.keys()) depth(id);
  for (const answer of answers)
    if (answer.source === "lesson") depth(answer.lesson).practiced = true;
  for (const [key, { paused, schedule }] of cards) {
    if (paused || schedule?.phase !== "review" || (!schedule.first && schedule.reps <= 1)) continue;
    const id = /^(?:lesson|question):([^/]+)\//u.exec(key)?.[1];
    if (id && lessons.get(id)?.status !== "reopened") depth(id).kept = true;
  }
  return result;
}
