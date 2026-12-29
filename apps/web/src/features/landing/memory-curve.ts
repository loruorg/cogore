import { createScheduler, day } from "@cogore/study/review";

/**
 * Build only. How likely a learner remembers one card over 120 days, from the scheduler that
 * review uses: once with each review on its day, and once with no review after the first.
 */
const days = 120;
const width = 640;
const height = 280;
const start = Date.UTC(2026, 0, 1, 9);

export interface MemoryCurve {
  svg: string;
  /** Days on which the card came back. */
  reviews: number[];
  /** The chance to remember it on day 120 without a review, 0 to 1. */
  forgotten: number;
}

export async function memoryCurve(): Promise<MemoryCurve> {
  const scheduler = await createScheduler();
  // The first study day: the card is seen until its first interval is in days.
  let schedule = scheduler.rate("home", null, 3, start);
  while (Date.parse(schedule.due) - start < day / 2)
    schedule = scheduler.rate("home", schedule, 3, Date.parse(schedule.due));
  const alone = schedule;
  const x = (at: number) => ((at - start) / day / days) * width;
  // The scale starts at 65 percent, so the drop between two reviews shows.
  const y = (recall: number) => height - Math.max(0, (recall - 0.65) / 0.35) * height;
  const point = (at: number, recall: number) => `${x(at).toFixed(1)} ${y(recall).toFixed(1)}`;
  const end = start + days * day;
  const line = (from: number, to: number, recall: (at: number) => number) => {
    const count = Math.max(8, Math.round((to - from) / day));
    return Array.from({ length: count + 1 }, (_, index) => {
      const at = from + ((to - from) * index) / count;
      return point(at, recall(at));
    }).join("L");
  };
  const reviews: number[] = [];
  const parts: string[] = [];
  let from = Date.parse(schedule.last);
  while (from < end) {
    const now = schedule;
    const due = Math.min(end, Date.parse(now.due));
    parts.push(line(from, due, (at) => scheduler.recall(now, at)));
    if (due >= end) break;
    reviews.push(Math.round((due - start) / day));
    schedule = scheduler.rate("home", now, 3, due);
    from = due;
  }
  const lone = line(Date.parse(alone.last), end, (at) => scheduler.recall(alone, at));
  const dots = reviews.map(
    (at) => `<circle cx="${x(start + at * day).toFixed(1)}" cy="0" r="7" class="memory-dot"/>`,
  );
  return {
    svg:
      `<svg class="memory" viewBox="-10 -12 ${width + 20} ${height + 16}" aria-hidden="true" focusable="false">` +
      `<path class="memory-alone" d="M${lone}"/>` +
      `<path class="memory-kept" d="M${parts.join("L")}"/>${dots.join("")}</svg>`,
    reviews,
    forgotten: scheduler.recall(alone, end),
  };
}
