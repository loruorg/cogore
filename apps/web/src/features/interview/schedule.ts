import { studyOwner } from "../../state/study";
import type { DayCase } from "./data";

const schedule = [
  "checkpoint-storage-system",
  "farmed-grader",
  "ten-estimates",
  "surprising-result-two-weeks",
  "three-teams-one-cluster",
];
export function scheduleFor(cases: readonly DayCase[]): DayCase[] {
  return schedule.flatMap((id) => {
    const item = cases.find((c) => c.id === id);
    return item ? [{ id, kind: item.kind, title: item.title, minutes: item.minutes }] : [];
  });
}

const key = () => `cogore:${studyOwner()}:interview-day`;
function today() {
  const date = new Date();
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()].join("-");
}

export function dayScores(): number[] {
  try {
    const saved = JSON.parse(sessionStorage.getItem(key()) ?? "null");
    if (
      saved?.date === today() &&
      Array.isArray(saved.scores) &&
      saved.scores.length <= schedule.length &&
      saved.scores.every((value: unknown) => typeof value === "number" && value >= 0 && value <= 1)
    )
      return saved.scores;
  } catch {
    // A blocked tab can still run one case.
  }
  return [];
}
export function storeDay(scores: number[]): boolean {
  try {
    sessionStorage.setItem(key(), JSON.stringify({ date: today(), scores }));
    return true;
  } catch {
    return false;
  }
}
export const dayHref = (item: DayCase) => `/interview/${item.id}?day=1`;
